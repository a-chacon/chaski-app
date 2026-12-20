use crate::core::common::remove_html_tags;
use crate::core::jobs::complete_entry;
use crate::entities::entries::EntriesFilters;
use crate::models::Entry;
use crate::utils::sidebar::emit_sidebar_updated;
use tauri::command;

#[command]
pub async fn list_entries(
    page: i64,
    items: i64,
    filters: Option<EntriesFilters>,
    app_handle: tauri::AppHandle,
) -> Result<String, ()> {
    log::debug!(target: "chaski:commands","Command list_entries. Page: {page:?}, Items: {items:?}, Filters: {filters:?}");

    let result = crate::entities::entries::get_entries_with_feed(page, items, filters, app_handle);

    match serde_json::to_string(&result) {
        Ok(json_string) => Ok(json_string),
        Err(_) => Err(()),
    }
}

#[command]
pub async fn show_entry(entry_id: i32, app_handle: tauri::AppHandle) -> Result<String, ()> {
    log::debug!(target: "chaski:commands","Command show_entry. entry_id: {entry_id:?}");

    let result = crate::entities::entries::show(entry_id, app_handle.clone());

    match serde_json::to_string(&result) {
        Ok(json_string) => Ok(json_string),
        Err(_) => Err(()),
    }
}

/// Downloads the entry's web page and saves its text. This is always a forced fetch.
/// Fails, and keeps the existing content, if the page gives no text or less than there is.
#[command]
pub async fn scrape_entry(entry_id: i32, app_handle: tauri::AppHandle) -> Result<String, ()> {
    log::debug!(target: "chaski:commands","Command scrape_entry. entry_id: {entry_id:?}");

    let mut entry = crate::entities::entries::show(entry_id, app_handle.clone())
        .ok_or(())?
        .entry;

    if !complete_entry(&mut entry).await {
        return Err(());
    }
    crate::entities::entries::update_text(entry, app_handle.clone()).map_err(|_| ())?;

    let result = crate::entities::entries::show(entry_id, app_handle);

    match serde_json::to_string(&result) {
        Ok(json_string) => Ok(json_string),
        Err(_) => Err(()),
    }
}

/// Feeds without content use their description as content. When that is only a
/// short preview, Read Later still has to download the page.
fn is_preview(entry: &Entry) -> bool {
    let description = entry.description.as_deref().unwrap_or_default();

    description.chars().count() < 1000
        && remove_html_tags(entry.content.clone()) == entry.description
}

#[command]
pub async fn update_entry(
    entry_id: i32,
    mut entry: Entry,
    app_handle: tauri::AppHandle,
) -> Result<String, ()> {
    log::debug!(target: "chaski:commands","Command update_entry. entry_id: {entry_id:?} {entry:?}");

    // Lists send no content, and an open entry may still hold the text of the feed.
    if let Some(saved) = crate::entities::entries::show(entry_id, app_handle.clone()) {
        entry.content = saved.entry.content;
    }

    let has_content = entry
        .content
        .as_ref()
        .map(|content| !content.trim().is_empty())
        .unwrap_or(false);

    if entry.read_later == 1 && (!has_content || is_preview(&entry)) {
        complete_entry(&mut entry).await;
    }

    let result = match crate::entities::entries::update(entry_id, entry.clone(), app_handle.clone())
    {
        Ok(r) => r,
        Err(_) => return Err(()),
    };

    push_entry_state_to_greader(entry, app_handle);

    match serde_json::to_string(&result) {
        Ok(json_string) => Ok(json_string),
        Err(_) => Err(()),
    }
}

#[command]
pub async fn update_entries_as_read(
    account_id: i32,
    app_handle: tauri::AppHandle,
) -> Result<(), ()> {
    log::debug!(target: "chaski:commands","Command update_entries_as_read.");
    crate::entities::entries::update_all_as_read(account_id, app_handle.clone());
    emit_sidebar_updated(&app_handle, None, "feed", "update");
    Ok(())
}

#[command]
pub async fn update_all_read_later_as_read(
    account_id: i32,
    app_handle: tauri::AppHandle,
) -> Result<(), ()> {
    log::debug!(target: "chaski:commands","Command update_all_read_later_as_read. account_id: {account_id:?}");
    crate::entities::entries::update_all_read_later_as_read(account_id, app_handle.clone());
    emit_sidebar_updated(&app_handle, account_id, "feed", "update");
    Ok(())
}

#[command]
pub async fn update_entries_as_read_by_feed_id(
    feed_id: i32,
    app_handle: tauri::AppHandle,
) -> Result<(), ()> {
    log::debug!(target: "chaski:commands","Command update_entries_as_read_by_feed. feed_id: {feed_id:?}");
    crate::entities::entries::update_all_as_read_by_feed_id(feed_id, app_handle.clone());
    emit_sidebar_updated(&app_handle, None, "feed", "update");
    Ok(())
}

fn push_entry_state_to_greader(entry: Entry, app_handle: tauri::AppHandle) {
    let external_id = match entry.external_id.clone() {
        Some(eid) if !eid.is_empty() => eid,
        _ => return,
    };

    tauri::async_runtime::spawn(async move {
        // Load the feed to check if it belongs to a GReader account
        let feed = match crate::entities::feeds::show(entry.feed_id, app_handle.clone()) {
            Some(f) => f,
            None => return,
        };

        let acc_id = match feed.account_id {
            Some(id) => id,
            None => return,
        };

        let account = match crate::entities::accounts::show(acc_id, app_handle.clone()) {
            Some(a) => a,
            None => return,
        };

        if account.kind != "greaderapi" {
            return;
        }

        let client = match crate::integrations::greader::GReaderClient::new(
            account.server_url.unwrap_or_default(),
            account.auth_token.unwrap_or_default(),
        ) {
            Ok(c) => c,
            Err(e) => {
                log::warn!(target: "chaski:sync", "Could not create GReader client for push: {}", e);
                return;
            }
        };

        let ids = vec![external_id];

        // Sync read state
        let read_result = if entry.read == 1 {
            client.mark_as_read(&ids).await
        } else {
            client.mark_as_unread(&ids).await
        };
        if let Err(e) = read_result {
            log::warn!(target: "chaski:sync", "Failed to push read state upstream: {}", e);
        }

        // Sync starred / read_later state
        let starred_result = if entry.read_later == 1 {
            client.mark_as_starred(&ids).await
        } else {
            client.mark_as_unstarred(&ids).await
        };
        if let Err(e) = starred_result {
            log::warn!(target: "chaski:sync", "Failed to push starred state upstream: {}", e);
        }
    });
}
