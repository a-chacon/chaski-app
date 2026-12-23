use std::fs;
use std::path::Path;

use diesel::connection::SimpleConnection;
use diesel::dsl::sql;
use diesel::prelude::*;
use diesel::sql_types::Integer;
use diesel::sqlite::SqliteConnection;
use diesel_migrations::{embed_migrations, EmbeddedMigrations, MigrationHarness};
use tauri::Manager;

pub const MIGRATIONS: EmbeddedMigrations = embed_migrations!();

pub fn init(app_handle: &tauri::AppHandle) {
    let database_url = get_db_path(app_handle);
    print!("{:?}", database_url);

    if !db_file_exists(&database_url) {
        create_db_file(&database_url);
    }

    run_migrations(app_handle)
}

pub fn establish_connection(app_handle: &tauri::AppHandle) -> SqliteConnection {
    connect(&get_db_path(app_handle))
}

fn connect(database_url: &str) -> SqliteConnection {
    let mut conn = SqliteConnection::establish(database_url)
        .unwrap_or_else(|_| panic!("Error connecting to the database: {}", database_url));

    // Wait for locks instead of failing, and let readers run alongside a writer.
    if let Err(e) = conn.batch_execute("PRAGMA busy_timeout = 5000; PRAGMA journal_mode = WAL;") {
        log::warn!(target: "chaski:db", "Failed to set SQLite pragmas: {}", e);
    }

    conn
}

fn run_migrations(app_handle: &tauri::AppHandle) {
    log::info!(target: "chaski:db","Running pending migrations.");
    migrate(&mut establish_connection(app_handle));
}

fn migrate(connection: &mut SqliteConnection) {
    connection.run_pending_migrations(MIGRATIONS).unwrap();

    if let Err(e) = remove_old_passwords(connection) {
        log::warn!(target: "chaski:db", "Failed to vacuum the database: {}", e);
    }
}

/// The free space of the file can still have the passwords of accounts deleted before the
/// credentials column was dropped. This is not a migration because a failed one stops the app.
/// user_version is set only after VACUUM works, so a failure is tried again at the next start.
fn remove_old_passwords(connection: &mut SqliteConnection) -> QueryResult<()> {
    let version = sql::<Integer>("SELECT user_version FROM pragma_user_version")
        .get_result::<i32>(connection)?;
    if version < 1 {
        connection.batch_execute("VACUUM; PRAGMA user_version = 1;")?;
    }
    Ok(())
}

fn create_db_file(db_path: &String) {
    let db_dir = Path::new(&db_path).parent().unwrap();

    if !db_dir.exists() {
        fs::create_dir_all(db_dir).unwrap();
    }

    fs::File::create(db_path).unwrap();
}

fn db_file_exists(db_path: &String) -> bool {
    Path::new(&db_path).exists()
}

/// Retries a fallible database operation up to `MAX_RETRIES` times when SQLite
/// reports "database is locked", waiting `RETRY_DELAY_MS` milliseconds between
/// attempts. Any other error is returned immediately.
pub fn with_retry<T, F>(mut op: F) -> Result<T, String>
where
    F: FnMut() -> Result<T, diesel::result::Error>,
{
    const MAX_RETRIES: u32 = 3;
    const RETRY_DELAY_MS: u64 = 200;

    let mut attempts = 0;
    loop {
        attempts += 1;
        match op() {
            Ok(value) => return Ok(value),
            Err(e) if attempts < MAX_RETRIES && e.to_string().contains("database is locked") => {
                log::warn!(
                    target: "chaski:db",
                    "Database locked, retrying ({}/{})",
                    attempts,
                    MAX_RETRIES
                );
                std::thread::sleep(std::time::Duration::from_millis(RETRY_DELAY_MS));
            }
            Err(e) => return Err(e.to_string()),
        }
    }
}

fn get_db_path(app_handle: &tauri::AppHandle) -> String {
    match app_handle.path().app_data_dir() {
        Ok(base_dir) => base_dir.to_str().unwrap().to_string() + "/database.sqlite",
        Err(_) => "database.sqlite".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use diesel::migration::Migration;
    use diesel::sql_types::BigInt;

    fn count(conn: &mut SqliteConnection, from: &str) -> i64 {
        sql::<BigInt>(&format!("SELECT count(*) FROM {from}"))
            .get_result(conn)
            .unwrap()
    }

    /// Returns the name of each database file (.sqlite, -wal, -shm) with the text in it
    fn files_with(dir: &Path, text: &str) -> Vec<String> {
        fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap())
            .filter(|entry| {
                let bytes = fs::read(entry.path()).unwrap();
                bytes.windows(text.len()).any(|w| w == text.as_bytes())
            })
            .map(|entry| entry.file_name().into_string().unwrap())
            .collect()
    }

    #[test]
    fn dropping_the_credentials_removes_the_passwords_from_the_files() {
        let dir = std::env::temp_dir().join(format!("chaski-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let url = dir.join("database.sqlite").to_str().unwrap().to_string();

        let mut conn = connect(&url);
        for migration in conn.pending_migrations(MIGRATIONS).unwrap() {
            if migration.name().version().to_string() == "20261223000001" {
                break;
            }
            conn.run_migration(&migration).unwrap();
        }
        conn.batch_execute(
            "INSERT INTO accounts (id, name, kind, auth_token, credentials) VALUES
                 (2, 'kept', 'greaderapi', 'token', 'hunter2-kept'),
                 (3, 'deleted', 'greaderapi', 'token', 'hunter2-deleted');
             DELETE FROM accounts WHERE id = 3;
             INSERT INTO feeds (title, description, link, kind, account_id)
                 VALUES ('feed', '', 'https://example.com', 'rss', 2);",
        )
        .unwrap();
        let feeds = count(&mut conn, "feeds");
        drop(conn);
        assert!(!files_with(&dir, "hunter2-kept").is_empty());
        assert!(!files_with(&dir, "hunter2-deleted").is_empty());

        // As if the app was closed before VACUUM
        let mut conn = connect(&url);
        conn.run_pending_migrations(MIGRATIONS).unwrap();
        drop(conn);
        assert!(!files_with(&dir, "hunter2-deleted").is_empty());

        let mut conn = connect(&url);
        migrate(&mut conn);
        assert_eq!(
            count(
                &mut conn,
                "pragma_table_info('accounts') WHERE name = 'credentials'"
            ),
            0
        );
        assert_eq!(count(&mut conn, "accounts WHERE auth_token = 'token'"), 1);
        assert_eq!(count(&mut conn, "feeds"), feeds);
        assert_eq!(count(&mut conn, "feeds WHERE account_id = 2"), 1);
        assert_eq!(count(&mut conn, "pragma_foreign_key_check"), 0);
        drop(conn);

        assert_eq!(files_with(&dir, "hunter2"), Vec::<String>::new());
        fs::remove_dir_all(&dir).unwrap();
    }
}
