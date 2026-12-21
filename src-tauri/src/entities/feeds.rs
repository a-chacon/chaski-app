use crate::core::jobs::collect_feed_content;
use crate::db::establish_connection;
use crate::entities::entries::{create_list as create_entries, limit_for_feed};
use crate::integrations::greader::{greader_item_to_new_entry, GReaderClient};
use crate::models::Account;
use crate::models::{Feed, IndexFeed, NewFeed, ScrapedFeed};
use crate::schema::accounts;
use crate::schema::entries;
use crate::schema::feeds::dsl::*;
use crate::schema::filters;

use chrono::Utc;
use diesel::dsl::{now, sql};
use diesel::prelude::*;
use diesel::sql_query;
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use tokio::time::{sleep, Duration};

#[derive(Deserialize, Debug)]
pub struct FeedsFilters {
    account_id_eq: Option<i32>,
}

pub fn show(feed_id: i32, app_handle: tauri::AppHandle) -> Option<Feed> {
    let conn = &mut establish_connection(&app_handle);

    let response = feeds
        .filter(id.eq(feed_id))
        .select(Feed::as_select())
        .first(conn)
        .optional();

    response.unwrap_or_default()
}

pub fn get_folders(account_id_eq: i32, app_handle: tauri::AppHandle) -> Vec<String> {
    let conn = &mut establish_connection(&app_handle);

    let result: Vec<Option<String>> = feeds
        .select(folder)
        .filter(account_id.eq(account_id_eq))
        .distinct()
        .load::<Option<String>>(conn)
        .expect("Error loading folders");

    result.into_iter().flatten().collect()
}

fn normalize_new_feed(new_feed: &mut NewFeed) {
    if new_feed.folder.is_none() {
        new_feed.folder = Some(String::from("Quipu"));
    }

    new_feed.default_entry_type = String::from("entry");
}

fn insert_feed(mut new_feed: NewFeed, app_handle: &tauri::AppHandle) -> Result<Feed, String> {
    use crate::schema::feeds;

    let conn = &mut establish_connection(app_handle);

    normalize_new_feed(&mut new_feed);

    crate::db::with_retry(|| {
        diesel::insert_into(feeds::table)
            .values(&new_feed)
            .returning(Feed::as_returning())
            .get_result(conn)
    })
    .map_err(|e| {
        log::error!(target: "chaski:entities", "Failed to create feed: {}", e);
        e
    })
}

pub fn create_feed(
    mut new_feed: NewFeed,
    should_collect_data: bool,
    app_handle: tauri::AppHandle,
) -> Result<Feed, String> {
    if !should_collect_data {
        new_feed.last_fetch = None;
    }

    let created_feed = insert_feed(new_feed, &app_handle)?;

    let created_feed_clone = created_feed.clone();
    let cloned_app_handle = app_handle.clone();

    if should_collect_data {
        tauri::async_runtime::spawn(async move {
            let _ = collect_feed_content(&created_feed_clone, cloned_app_handle).await;
        });
    }

    Ok(created_feed)
}

pub fn update(feed_id: i32, mut feed: Feed, app_handle: tauri::AppHandle) -> Result<Feed, String> {
    let conn = &mut establish_connection(&app_handle);

    feed.updated_at = Utc::now().naive_utc();

    crate::db::with_retry(|| {
        diesel::update(feeds.find(feed_id))
            .set(feed.clone())
            .returning(Feed::as_returning())
            .get_result(conn)
    })
    .map_err(|e| {
        log::error!(target: "chaski:entities", "Failed to update feed {}: {}", feed_id, e);
        e
    })
}

pub async fn full_text_search(
    text: &String,
    account_id_filter: Option<i32>,
    app_handle: tauri::AppHandle,
) -> Vec<Feed> {
    let conn = &mut establish_connection(&app_handle);

    let mut query = String::from(
        "SELECT feeds.* FROM feeds INNER JOIN feeds_fts ON feeds_fts.feed_id = feeds.id WHERE feeds_fts MATCH ?",
    );

    if let Some(account_id_eq) = account_id_filter {
        query.push_str(&format!(" AND feeds.account_id = {}", account_id_eq));
    }

    query.push_str(" LIMIT 15");

    sql_query(query)
        .bind::<diesel::sql_types::Text, _>(crate::core::common::fts_phrase(text))
        .load::<Feed>(conn)
        .expect("Error loading feeds")
}

pub fn destroy(feed_id: i32, app_handle: tauri::AppHandle) {
    let conn = &mut establish_connection(&app_handle);

    let _ = diesel::delete(filters::table.filter(filters::feed_id.eq(feed_id))).execute(conn);
    let _ = diesel::delete(entries::table.filter(entries::feed_id.eq(feed_id))).execute(conn);
    let _ = diesel::delete(feeds.filter(id.eq(feed_id))).execute(conn);
}

pub fn index(app_handle: tauri::AppHandle, filters: Option<FeedsFilters>) -> Vec<IndexFeed> {
    let conn = &mut establish_connection(&app_handle);

    let mut query = r#"
        SELECT
            feeds.id,
            feeds.title,
            feeds.folder,
            feeds.icon,
            COALESCE(COUNT(entries.id), 0) AS unread_count
        FROM
            feeds
        LEFT JOIN
            entries
        ON
            entries.feed_id = feeds.id
            AND entries.read = 0
    "#
    .to_string();

    if let Some(filters) = filters {
        if let Some(account_id_eq) = filters.account_id_eq {
            query.push_str(&format!(" WHERE feeds.account_id = {}", account_id_eq));
        }
    }
    query.push_str(
        r#"
        GROUP BY
            feeds.id, feeds.title, feeds.folder, feeds.icon
    "#,
    );

    sql_query(query)
        .load::<IndexFeed>(conn)
        .expect("Error loading feeds with unread count")
}

pub async fn create_scraped_list(
    scraped_feeds: Vec<ScrapedFeed>,
    app_handle: tauri::AppHandle,
) -> Vec<Feed> {
    let mut created_feeds = Vec::new();

    for scraped in scraped_feeds {
        match insert_feed(scraped.feed, &app_handle) {
            Ok(feed) => {
                let feed_entries = scraped
                    .entries
                    .into_iter()
                    .map(|entry| entry.with_feed_id(feed.id))
                    .collect();
                create_entries(limit_for_feed(&feed, feed_entries), app_handle.clone()).await;
                created_feeds.push(feed);
            }
            Err(e) => {
                log::error!(target: "chaski:entities", "Skipping feed in create_scraped_list: {}", e);
            }
        }
    }

    created_feeds
}

pub fn delete_list(feed_ids: Vec<i32>, app_handle: tauri::AppHandle) {
    let conn = &mut establish_connection(&app_handle);

    diesel::delete(filters::table.filter(filters::feed_id.eq_any(&feed_ids)))
        .execute(conn)
        .expect("Error deleting related filters");

    diesel::delete(entries::table.filter(entries::feed_id.eq_any(&feed_ids)))
        .execute(conn)
        .expect("Error deleting related entries");

    diesel::delete(feeds.filter(id.eq_any(feed_ids)))
        .execute(conn)
        .expect("Error deleting feeds");
}

pub fn update_list(feeds_to_update: Vec<Feed>, app_handle: tauri::AppHandle) {
    let conn = &mut establish_connection(&app_handle);

    for feed in feeds_to_update {
        diesel::update(feeds.find(feed.id))
            .set((
                title.eq(feed.title),
                link.eq(feed.link),
                icon.eq(feed.icon),
                folder.eq(feed.folder),
                updated_at.eq(Utc::now().naive_utc()),
            ))
            .execute(conn)
            .expect("Error updating feed");
    }
}

pub fn spawn_feeds_update_loop(app_handle: tauri::AppHandle) {
    tauri::async_runtime::spawn(async move {
        let _ = feeds_update_loop(app_handle).await;
    });
}

pub async fn sync_local_account_top_feeds(
    target_account_id: i32,
    limit: i64,
    app_handle: tauri::AppHandle,
) {
    let conn = &mut establish_connection(&app_handle);

    let top_feeds: Vec<Feed> = feeds
        .filter(account_id.eq(target_account_id))
        .order(update_interval_minutes.asc())
        .then_order_by(last_fetch.asc())
        .limit(limit)
        .select(Feed::as_select())
        .load::<Feed>(conn)
        .expect("Error loading top feeds to sync");

    let semaphore = std::sync::Arc::new(tokio::sync::Semaphore::new(5));
    let mut tasks = tokio::task::JoinSet::new();

    for feed in top_feeds {
        let handle = app_handle.clone();
        let semaphore = semaphore.clone();
        tasks.spawn(async move {
            let _permit = semaphore.acquire_owned().await;
            collect_feed_content(&feed, handle).await;
        });
    }

    while let Some(result) = tasks.join_next().await {
        if let Err(e) = result {
            log::error!(target: "chaski:sync", "Feed sync task failed: {}", e);
        }
    }
}

async fn feeds_update_loop(app_handle: tauri::AppHandle) {
    sleep(Duration::from_secs(60)).await;
    loop {
        let conn = &mut establish_connection(&app_handle);

        let feeds_to_update: Vec<Feed> = feeds
            .inner_join(accounts::table)
            .filter(accounts::kind.eq("local"))
            .filter(
                sql::<diesel::sql_types::Timestamp>(
                    "datetime(feeds.last_fetch, '+' || feeds.update_interval_minutes || ' minutes')",
                )
                .lt(now)
                .or(last_fetch.is_null()),
            )
            .select(Feed::as_select())
            .load::<Feed>(conn)
            .expect("Error loading feeds that need to be updated");

        for feed in feeds_to_update {
            let cloned_app_handle = app_handle.clone();
            collect_feed_content(&feed, cloned_app_handle).await;
        }
        sleep(Duration::from_secs(60)).await;
    }
}

pub async fn full_sync_greaderapi_account(
    account: &Account,
    app_handle: tauri::AppHandle,
) -> Result<(), String> {
    let client = GReaderClient::new(
        account.server_url.clone().unwrap_or_default(),
        account.auth_token.clone().unwrap_or_default(),
    )
    .map_err(|e| {
        log::error!("Failed to create GReader client: {}", e);
        e
    })?;

    // ── Phase 1: sync feed list ───────────────────────────────────────────────
    sync_feeds(&client, account, app_handle.clone()).await?;

    // ── Phase 2: sync entries ─────────────────────────────────────────────────
    sync_entries(&client, account, app_handle.clone()).await?;

    Ok(())
}

// Keep old name as an alias so existing callers don't break
pub async fn full_sync_greaderapi_account_feeds(
    account: &Account,
    app_handle: tauri::AppHandle,
) -> Result<(), String> {
    full_sync_greaderapi_account(account, app_handle).await
}

async fn sync_feeds(
    client: &GReaderClient,
    account: &Account,
    app_handle: tauri::AppHandle,
) -> Result<(), String> {
    let conn = &mut establish_connection(&app_handle);

    let api_feeds = client.get_feeds().await.map_err(|e| {
        log::error!("Failed to get API feeds: {}", e);
        e
    })?;

    let db_feeds: Vec<Feed> = feeds
        .filter(account_id.eq(account.id))
        .load(conn)
        .expect("Error loading DB feeds");

    let api_feed_map: HashMap<String, NewFeed> = api_feeds
        .into_iter()
        .map(|f| (f.external_id.clone().unwrap_or_default(), f))
        .collect();

    let db_feed_map: HashMap<String, Feed> = db_feeds
        .into_iter()
        .map(|f| (f.external_id.clone().unwrap_or_default(), f))
        .collect();

    let mut to_create = Vec::new();
    let mut to_delete = Vec::new();
    let mut to_update = Vec::new();

    for (ext_id, new_feed) in &api_feed_map {
        if !db_feed_map.contains_key(ext_id) {
            let mut feed_to_create = new_feed.clone();
            feed_to_create.account_id = Some(account.id);
            to_create.push(feed_to_create);
        }
    }

    for (ext_id, db_feed) in &db_feed_map {
        if !api_feed_map.contains_key(ext_id) {
            to_delete.push(db_feed.id);
        }
    }

    for (ext_id, db_feed) in &db_feed_map {
        if let Some(api_feed) = api_feed_map.get(ext_id) {
            if feed_needs_update(db_feed, api_feed) {
                let mut updated_feed = db_feed.clone();
                updated_feed.title = api_feed.title.clone();
                updated_feed.link = api_feed.link.clone();
                updated_feed.icon = api_feed.icon.clone();
                updated_feed.folder = api_feed.folder.clone();
                to_update.push(updated_feed);
            }
        }
    }

    if !to_create.is_empty() {
        let scraped_feeds = to_create
            .into_iter()
            .map(|feed| ScrapedFeed {
                feed,
                entries: Vec::new(),
            })
            .collect();
        create_scraped_list(scraped_feeds, app_handle.clone()).await;
    }
    if !to_delete.is_empty() {
        delete_list(to_delete, app_handle.clone());
    }
    if !to_update.is_empty() {
        update_list(to_update, app_handle.clone());
    }

    diesel::update(feeds)
        .filter(account_id.eq(account.id))
        .set((
            last_fetch.eq(Utc::now().naive_utc()),
            updated_at.eq(Utc::now().naive_utc()),
        ))
        .execute(conn)
        .expect("Error updating feed");

    Ok(())
}

fn feed_needs_update(db_feed: &Feed, api_feed: &NewFeed) -> bool {
    db_feed.title != api_feed.title
        || db_feed.link != api_feed.link
        || db_feed.icon != api_feed.icon
        || db_feed.folder != api_feed.folder
}

async fn sync_entries(
    client: &GReaderClient,
    account: &Account,
    app_handle: tauri::AppHandle,
) -> Result<(), String> {
    log::info!(target: "chaski:sync", "Starting entries sync for account {} (ID: {})", account.name, account.id);

    // ── 1. Fetch remote unread + starred IDs ──────────────────────────────────
    let unread_ids: HashSet<String> = client
        .get_unread_ids(25_000)
        .await
        .unwrap_or_else(|e| {
            log::warn!(target: "chaski:sync", "Could not fetch unread IDs: {}", e);
            vec![]
        })
        .into_iter()
        .collect();

    let starred_ids: HashSet<String> = client
        .get_starred_ids(10_000)
        .await
        .unwrap_or_else(|e| {
            log::warn!(target: "chaski:sync", "Could not fetch starred IDs: {}", e);
            vec![]
        })
        .into_iter()
        .collect();

    let remote_ids: HashSet<String> = unread_ids.union(&starred_ids).cloned().collect();

    if remote_ids.is_empty() {
        log::info!(target: "chaski:sync", "No remote IDs to sync for account {}", account.id);
        return Ok(());
    }

    // ── 2. Load local state ───────────────────────────────────────────────────
    // Build a map: external_id -> (entry_id, read, read_later) for all entries
    // belonging to this account's feeds.
    let conn = &mut establish_connection(&app_handle);

    // Get all feed ids for this account
    let account_feed_ids: Vec<i32> = feeds
        .filter(account_id.eq(account.id))
        .select(id)
        .load(conn)
        .expect("Error loading feed ids for account");

    if account_feed_ids.is_empty() {
        log::info!(target: "chaski:sync", "No feeds for account {}, skipping entry sync", account.id);
        return Ok(());
    }

    // Load existing entries: (external_id, local_id, read, read_later)
    #[derive(QueryableByName, Debug)]
    struct LocalEntryState {
        #[diesel(sql_type = diesel::sql_types::Text)]
        #[diesel(column_name = "external_id")]
        ext_id: String,
        #[diesel(sql_type = diesel::sql_types::Integer)]
        entry_id: i32,
        #[diesel(sql_type = diesel::sql_types::Integer)]
        #[diesel(column_name = "read")]
        is_read: i32,
        #[diesel(sql_type = diesel::sql_types::Integer)]
        #[diesel(column_name = "read_later")]
        is_read_later: i32,
    }

    let feed_ids_sql = account_feed_ids
        .iter()
        .map(|i| i.to_string())
        .collect::<Vec<_>>()
        .join(",");

    let local_entries: Vec<LocalEntryState> = sql_query(format!(
        "SELECT external_id, id as entry_id, read, read_later FROM entries \
         WHERE feed_id IN ({}) AND external_id IS NOT NULL",
        feed_ids_sql
    ))
    .load(conn)
    .unwrap_or_default();

    let local_map: HashMap<String, (i32, i32, i32)> = local_entries
        .into_iter()
        .map(|e| (e.ext_id, (e.entry_id, e.is_read, e.is_read_later)))
        .collect();

    let local_ids: HashSet<String> = local_map.keys().cloned().collect();

    // ── 3. Determine missing entries (need to fetch from remote) ──────────────
    let missing_ids: Vec<String> = remote_ids.difference(&local_ids).cloned().collect();

    log::info!(
        target: "chaski:sync",
        "Account {}: {} remote, {} local, {} to fetch",
        account.id,
        remote_ids.len(),
        local_ids.len(),
        missing_ids.len()
    );

    // ── 4. Fetch and insert missing entries in batches of 250 ─────────────────
    if !missing_ids.is_empty() {
        // Build a map: feed external_id -> local feed id
        let account_feeds: Vec<Feed> = feeds
            .filter(account_id.eq(account.id))
            .load(conn)
            .expect("Error loading feeds for account");

        let feed_ext_to_id: HashMap<String, i32> = account_feeds
            .iter()
            .map(|f| {
                // GReader stream_id for a feed is "feed/<url>"
                let key = format!("feed/{}", f.link);
                (key, f.id)
            })
            .collect();

        // Also index by external_id stored in the feeds table (the "feed/..." form)
        let feed_ext_id_to_id: HashMap<String, i32> = account_feeds
            .iter()
            .filter_map(|f| f.external_id.as_ref().map(|eid| (eid.clone(), f.id)))
            .collect();

        // Guard against the API returning duplicate IDs within a batch
        let mut inserted_in_run: HashSet<String> = local_ids.clone();

        for chunk in missing_ids.chunks(250) {
            match client.get_items_contents(chunk).await {
                Ok(items) => {
                    for item in &items {
                        // Skip if we already inserted this ID earlier in the run
                        if inserted_in_run.contains(&item.id) {
                            continue;
                        }

                        // Resolve feed_id from origin stream_id
                        let feed_id = item
                            .origin
                            .as_ref()
                            .and_then(|o| {
                                feed_ext_to_id
                                    .get(&o.stream_id)
                                    .or_else(|| feed_ext_id_to_id.get(&o.stream_id))
                            })
                            .copied();

                        let feed_id = match feed_id {
                            Some(fid) => fid,
                            None => {
                                log::warn!(
                                    target: "chaski:sync",
                                    "Could not resolve feed for item {} origin {:?}",
                                    item.id,
                                    item.origin.as_ref().map(|o| &o.stream_id)
                                );
                                continue;
                            }
                        };

                        let new_entry = greader_item_to_new_entry(item, feed_id);

                        let result = crate::db::with_retry(|| {
                            diesel::insert_into(entries::table)
                                .values(&new_entry)
                                .execute(conn)
                                .and_then(|_| {
                                    diesel::update(feeds.find(feed_id))
                                        .filter(
                                            latest_entry
                                                .is_null()
                                                .or(latest_entry.lt(new_entry.pub_date)),
                                        )
                                        .set(latest_entry.eq(new_entry.pub_date))
                                        .execute(conn)
                                })
                        });

                        match result {
                            Ok(_) => {
                                inserted_in_run.insert(item.id.clone());
                            }
                            Err(e) => {
                                log::warn!(target: "chaski:sync", "Failed to insert entry {}: {}", item.id, e);
                            }
                        }
                    }
                }
                Err(e) => {
                    log::error!(target: "chaski:sync", "Failed to fetch item contents: {}", e);
                }
            }
        }
    }

    // ── 5. Reconcile read / starred state ────────────────────────────────────
    //
    // For each locally-known entry we compare local state vs remote state:
    //
    // READ:
    //   remote=unread, local=read   → local was changed offline → push read to remote
    //   remote=read,   local=unread → changed elsewhere → mark local as read
    //
    // STARRED:
    //   remote=starred,   local=unstarred → changed elsewhere → mark local starred
    //   remote=unstarred, local=starred   → local changed offline → push starred to remote
    //
    // Entries NOT in remote_ids are outside the remote sync window (already read
    // on the server long ago). If locally still unread, that's an offline change
    // → push read to remote.

    // Changes to apply locally
    let mut to_mark_read_locally: Vec<i32> = Vec::new();
    let mut to_mark_starred_locally: Vec<i32> = Vec::new();
    let to_mark_unstarred_locally: Vec<i32> = Vec::new();

    // IDs to push upstream (use external_id string for the API)
    let mut to_mark_read_remotely: Vec<String> = Vec::new();
    let mut to_mark_starred_remotely: Vec<String> = Vec::new();

    for (ext_id, (entry_id, local_read, local_read_later)) in &local_map {
        let remote_is_unread = unread_ids.contains(ext_id);
        let remote_is_starred = starred_ids.contains(ext_id);

        // READ reconcile
        if !remote_is_unread && *local_read == 0 {
            // Remote does not list this entry as unread → remote considers it read.
            // Mark local as read.
            to_mark_read_locally.push(*entry_id);
        } else if remote_is_unread && *local_read == 1 {
            // Remote says unread but local says read → user read it offline.
            // Push read to remote.
            to_mark_read_remotely.push(ext_id.clone());
        }

        // STARRED reconcile
        if remote_is_starred && *local_read_later == 0 {
            // Starred on another client → mark local starred
            to_mark_starred_locally.push(*entry_id);
        } else if !remote_is_starred && *local_read_later == 1 {
            // Starred locally (offline) → push to remote
            to_mark_starred_remotely.push(ext_id.clone());
        }
    }

    // Apply local DB changes
    if !to_mark_read_locally.is_empty() {
        match crate::db::with_retry(|| {
            diesel::update(entries::table.filter(entries::id.eq_any(&to_mark_read_locally)))
                .set(entries::read.eq(1))
                .execute(conn)
        }) {
            Ok(n) => log::info!(target: "chaski:sync", "Marked {} entries as read locally", n),
            Err(e) => {
                log::error!(target: "chaski:sync", "Failed to mark entries read locally: {}", e)
            }
        }
    }

    if !to_mark_starred_locally.is_empty() {
        match crate::db::with_retry(|| {
            diesel::update(entries::table.filter(entries::id.eq_any(&to_mark_starred_locally)))
                .set(entries::read_later.eq(1))
                .execute(conn)
        }) {
            Ok(n) => log::info!(target: "chaski:sync", "Marked {} entries as starred locally", n),
            Err(e) => {
                log::error!(target: "chaski:sync", "Failed to mark entries starred locally: {}", e)
            }
        }
    }

    if !to_mark_unstarred_locally.is_empty() {
        match crate::db::with_retry(|| {
            diesel::update(entries::table.filter(entries::id.eq_any(&to_mark_unstarred_locally)))
                .set(entries::read_later.eq(0))
                .execute(conn)
        }) {
            Ok(n) => log::info!(target: "chaski:sync", "Marked {} entries as unstarred locally", n),
            Err(e) => {
                log::error!(target: "chaski:sync", "Failed to mark entries unstarred locally: {}", e)
            }
        }
    }

    // Push offline changes upstream
    if !to_mark_read_remotely.is_empty() {
        log::info!(target: "chaski:sync", "Pushing {} read entries to remote", to_mark_read_remotely.len());
        if let Err(e) = client.mark_as_read(&to_mark_read_remotely).await {
            log::warn!(target: "chaski:sync", "Failed to push read state to remote: {}", e);
        }
    }

    if !to_mark_starred_remotely.is_empty() {
        log::info!(target: "chaski:sync", "Pushing {} starred entries to remote", to_mark_starred_remotely.len());
        if let Err(e) = client.mark_as_starred(&to_mark_starred_remotely).await {
            log::warn!(target: "chaski:sync", "Failed to push starred state to remote: {}", e);
        }
    }

    log::info!(target: "chaski:sync", "Entries sync complete for account {}", account.id);
    Ok(())
}
