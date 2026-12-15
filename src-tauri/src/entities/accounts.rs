use crate::db::establish_connection;
use crate::models::Account;
use crate::models::NewAccount;
use crate::models::UpdateAccount;
use crate::schema::accounts::dsl::*;
use crate::schema::{entries, feeds, filters};
use diesel::prelude::*;
use tauri::Emitter;
use tokio::time::{sleep, Duration};

pub fn index(app_handle: tauri::AppHandle) -> Vec<Account> {
    accounts
        .select(Account::as_select())
        .load(&mut establish_connection(&app_handle))
        .expect("Error loading configurations")
}

pub fn create(app_handle: tauri::AppHandle, account: NewAccount) -> Account {
    diesel::insert_into(accounts)
        .values(&account)
        .returning(Account::as_returning())
        .get_result(&mut establish_connection(&app_handle))
        .expect("Error creating new account")
}

pub fn show(account_id: i32, app_handle: tauri::AppHandle) -> Option<Account> {
    let conn = &mut establish_connection(&app_handle);

    accounts
        .find(account_id)
        .select(Account::as_select())
        .first(conn)
        .optional()
        .expect("Error finding account")
}

pub fn destroy(account_id_eq: i32, app_handle: tauri::AppHandle) -> Result<(), String> {
    let conn = &mut establish_connection(&app_handle);
    let start = std::time::Instant::now();

    conn.transaction::<_, diesel::result::Error, _>(|conn| {
        let feed_ids = || {
            feeds::table
                .select(feeds::id)
                .filter(feeds::account_id.eq(account_id_eq))
        };

        let n = diesel::delete(entries::table.filter(entries::feed_id.eq_any(feed_ids())))
            .execute(conn)?;
        log::info!(target: "chaski:accounts", "deleted {n} entries ({:?})", start.elapsed());

        let n = diesel::delete(filters::table.filter(filters::feed_id.eq_any(feed_ids())))
            .execute(conn)?;
        log::info!(target: "chaski:accounts", "deleted {n} filters ({:?})", start.elapsed());

        let n = diesel::delete(feeds::table.filter(feeds::account_id.eq(account_id_eq)))
            .execute(conn)?;
        log::info!(target: "chaski:accounts", "deleted {n} feeds ({:?})", start.elapsed());

        diesel::delete(accounts.find(account_id_eq)).execute(conn)?;
        log::info!(target: "chaski:accounts", "deleted account ({:?})", start.elapsed());

        Ok(())
    })
    .map_err(|e| {
        log::error!("Error deleting account {}: {}", account_id_eq, e);
        format!("Failed to delete account: {}", e)
    })
}

pub fn update(
    account_id: i32,
    changes: UpdateAccount,
    app_handle: tauri::AppHandle,
) -> Option<Account> {
    let conn = &mut establish_connection(&app_handle);

    diesel::update(accounts.find(account_id))
        .set(&changes)
        .returning(Account::as_returning())
        .get_result(conn)
        .optional()
        .expect("Error updating account")
}

pub fn spawn_greaderapi_accounts_sync_loop(app_handle: tauri::AppHandle) {
    tauri::async_runtime::spawn(async move {
        let _ = greaderapi_accounts_sync_loop(app_handle).await;
    });
}

async fn greaderapi_accounts_sync_loop(app_handle: tauri::AppHandle) {
    let mut first_run = true;
    loop {
        let conn = &mut establish_connection(&app_handle);

        let greader_accounts: Vec<Account> = accounts
            .filter(kind.eq("greaderapi"))
            .load(conn)
            .expect("Error loading GReader accounts");

        let report = first_run && !greader_accounts.is_empty();
        first_run = false;
        if report {
            crate::utils::sync_status::begin(&app_handle);
        }

        for account in greader_accounts {
            log::info!(target: "chaski:sync", "Starting sync for account: {} (ID: {})", account.name, account.id);

            let cloned_app_handle = app_handle.clone();
            match crate::entities::feeds::full_sync_greaderapi_account(&account, cloned_app_handle)
                .await
            {
                Ok(_) => {
                    log::info!(target: "chaski:sync", "Successfully synced account: {} (ID: {})", account.name, account.id);
                }
                Err(e) => {
                    log::error!(target: "chaski:sync", "Error syncing account {} (ID: {}): {}", account.name, account.id, e);
                    let payload = serde_json::json!({
                        "accountId": account.id,
                        "accountName": account.name,
                        "error": e.to_string()
                    });
                    if let Err(emit_err) = app_handle.emit("account://sync-error", payload) {
                        log::warn!(target: "chaski:sync", "Failed to emit sync error event: {:?}", emit_err);
                    }
                }
            }
        }

        if report {
            crate::utils::sync_status::end(&app_handle);
        }

        sleep(Duration::from_secs(60 * 60)).await;
    }
}
