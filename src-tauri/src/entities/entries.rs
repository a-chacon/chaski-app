use crate::db::establish_connection;
use crate::models::{Entry, EntryWithFeed, Feed, NewEntry, ShortEntry, ShortEntryWithFeed};
use diesel::prelude::*;
use diesel::sql_query;
use serde::Deserialize;

use crate::schema::entries;
use crate::schema::entries::dsl::*;
use crate::schema::feeds;
use crate::schema::feeds::dsl::*;

#[derive(Deserialize, Debug)]
pub struct EntriesFilters {
    pub feed_id_eq: Option<i32>,
    pub read_later_eq: Option<i32>,
    pub read_eq: Option<i32>,
    pub hidden_eq: Option<i32>,
    pub folder_eq: Option<String>,
    pub account_id_eq: Option<i32>,
    /// "asc" for oldest first; anything else (or none) means newest first.
    pub order: Option<String>,
}

pub fn get_entries_with_feed(
    page: i64,
    items: i64,
    filters: Option<EntriesFilters>,
    app_handle: tauri::AppHandle,
) -> Vec<ShortEntryWithFeed> {
    let offset = (page - 1) * items;

    let mut query = entries
        .inner_join(feeds)
        .select((ShortEntry::as_select(), Feed::as_select()))
        .limit(items)
        .offset(offset)
        .order(pub_date.desc())
        .into_boxed();

    if let Some(filter) = filters {
        if filter.order.as_deref() == Some("asc") {
            query = query.order(pub_date.asc());
        }

        if let Some(folder_eq) = filter.folder_eq {
            query = query.filter(feeds::folder.eq(folder_eq));
        }

        if let Some(account_id_eq) = filter.account_id_eq {
            query = query.filter(feeds::account_id.eq(account_id_eq));
        }

        if let Some(feed_id_eq) = filter.feed_id_eq {
            query = query.filter(entries::feed_id.eq(feed_id_eq));
        }

        if let Some(read_later_eq) = filter.read_later_eq {
            if read_later_eq == 1 {
                query = query.filter(entries::read_later.eq(1));
            } else {
                query = query.filter(entries::read_later.eq(0));
            }
        } else {
            query = query.filter(entries::read_later.eq(0));
        }

        if let Some(read_eq) = filter.read_eq {
            // By default include only unread. read_eq 1 include both states.
            if read_eq != 1 {
                query = query.filter(entries::read.eq(0));
            }
        } else {
            query = query.filter(entries::read.eq(0));
        }

        if let Some(hidden_eq) = filter.hidden_eq {
            // By default include only not hide entries. hidden_eq 1 include both states.
            if hidden_eq != 1 {
                query = query.filter(entries::hide.eq(0));
            }
        } else {
            query = query.filter(entries::hide.eq(0));
        }
    }

    let entries_with_feeds: Vec<(ShortEntry, Feed)> = query
        .load::<(ShortEntry, Feed)>(&mut establish_connection(&app_handle))
        .expect("Error loading entries with feeds");

    entries_with_feeds
        .into_iter()
        .map(|(entry, feed)| ShortEntryWithFeed {
            entry,
            feed,
            snippet: None,
        })
        .collect()
}

pub fn show(entry_id: i32, app_handle: tauri::AppHandle) -> Option<EntryWithFeed> {
    let response = entries
        .inner_join(feeds)
        .filter(entries::id.eq(entry_id))
        .select((Entry::as_select(), Feed::as_select()))
        .first::<(Entry, Feed)>(&mut establish_connection(&app_handle))
        .optional();

    match response {
        Ok(Some((entry, feed))) => Some(EntryWithFeed { entry, feed }),
        Ok(None) => None,
        Err(_) => None, // Handle the error as needed
    }
}

pub fn update(entry_id: i32, entry: Entry, app_handle: tauri::AppHandle) -> Result<Entry, String> {
    let conn = &mut establish_connection(&app_handle);

    crate::db::with_retry(|| {
        diesel::update(entries.find(entry_id))
            .set(entry.clone())
            .returning(Entry::as_returning())
            .get_result(conn)
    })
    .map_err(|e| {
        log::error!(target: "chaski:entities", "Failed to update entry {}: {}", entry_id, e);
        e
    })
}

pub fn update_all_as_read(account_id_eq: i32, app_handle: tauri::AppHandle) {
    let conn = &mut establish_connection(&app_handle);

    let result = diesel::update(
        entries.filter(
            entries::feed_id
                .eq_any(
                    feeds::table
                        .filter(feeds::account_id.eq(account_id_eq))
                        .select(feeds::id),
                )
                .and(entries::read.eq(0)),
        ),
    )
    .set(read.eq(1))
    .execute(conn);

    match result {
        Ok(count) => {
            log::info!(target: "chaski:entries","All entries updated as read, {:?}", count);
        }
        Err(e) => {
            log::error!(target: "chaski:entries","Error updating all entries as read: {:?}", e);
        }
    }
}

pub fn update_all_read_later_as_read(account_id_eq: i32, app_handle: tauri::AppHandle) {
    let conn = &mut establish_connection(&app_handle);
    let result = diesel::update(
        entries.filter(
            entries::read_later.eq(1).and(
                entries::feed_id
                    .eq_any(
                        feeds::table
                            .filter(feeds::account_id.eq(account_id_eq))
                            .select(feeds::id),
                    )
                    .and(entries::read.eq(0)),
            ),
        ),
    )
    .set(read.eq(1))
    .execute(conn);

    match result {
        Ok(count) => {
            log::info!(target: "chaski:entries","Read later entries updated as read, {:?}", count);
        }
        Err(e) => {
            log::error!(target: "chaski:entries","Error updating read later entries as read: {:?}", e);
        }
    }
}

pub fn update_all_as_read_by_feed_id(feed_id_eq: i32, app_handle: tauri::AppHandle) {
    let conn = &mut establish_connection(&app_handle);
    let result = diesel::update(entries)
        .set(read.eq(1))
        .filter(entries::feed_id.eq(feed_id_eq))
        .filter(read.eq(0))
        .execute(conn);

    match result {
        Ok(count) => {
            log::info!(target: "chaski:entries","All entries by feed updated as read, {:?}", count);
        }
        Err(e) => {
            log::error!(target: "chaski:entries","Error updating all entries by feed as read: {:?}", e);
        }
    }
}

pub fn update_all_as_read_by_folder(
    folder_eq: String,
    account_id_eq: i32,
    app_handle: tauri::AppHandle,
) {
    let conn = &mut establish_connection(&app_handle);
    let result = diesel::update(
        entries.filter(
            entries::feed_id
                .eq_any(
                    feeds::table
                        .filter(feeds::folder.eq(folder_eq))
                        .filter(feeds::account_id.eq(account_id_eq))
                        .select(feeds::id),
                )
                .and(entries::read.eq(0)),
        ),
    )
    .set(read.eq(1))
    .execute(conn);

    match result {
        Ok(count) => {
            log::info!(target: "chaski:entries","All entries by folder and account updated as read, {:?}", count);
        }
        Err(e) => {
            log::error!(target: "chaski:entries","Error updating all entries by folder and account as read: {:?}", e);
        }
    }
}

pub async fn full_text_search(
    text: &String,
    account_id_filter: Option<i32>,
    app_handle: tauri::AppHandle,
) -> Vec<ShortEntryWithFeed> {
    #[derive(QueryableByName)]
    struct MatchedId {
        #[diesel(sql_type = diesel::sql_types::Integer)]
        matched_id: i32,
        #[diesel(sql_type = diesel::sql_types::Nullable<diesel::sql_types::Text>)]
        snippet: Option<String>,
    }

    let conn = &mut establish_connection(&app_handle);

    let mut query = String::from(
        "SELECT entries.id AS matched_id, snippet(entries_fts, -1, char(1), char(2), '…', 32) AS snippet FROM entries INNER JOIN entries_fts ON entries_fts.entry_id = entries.id WHERE entries_fts MATCH ?",
    );

    if let Some(account_id_eq) = account_id_filter {
        query.push_str(&format!(
            " AND entries.feed_id IN (SELECT id FROM feeds WHERE account_id = {})",
            account_id_eq
        ));
    }

    query.push_str(" ORDER BY entries_fts.rank LIMIT 50");

    let matches: Vec<MatchedId> = match sql_query(query)
        .bind::<diesel::sql_types::Text, _>(crate::core::common::fts_phrase(text))
        .load::<MatchedId>(conn)
    {
        Ok(rows) => rows,
        Err(e) => {
            log::error!(target: "chaski:entries", "Error searching entries: {:?}", e);
            return Vec::new();
        }
    };

    let ids: Vec<i32> = matches.iter().map(|m| m.matched_id).collect();

    let mut rows: Vec<(ShortEntry, Feed)> = entries
        .inner_join(feeds)
        .filter(entries::id.eq_any(&ids))
        .select((ShortEntry::as_select(), Feed::as_select()))
        .load(conn)
        .unwrap_or_default();

    // Keep FTS relevance order.
    rows.sort_by_key(|(e, _)| ids.iter().position(|i| *i == e.id).unwrap_or(usize::MAX));

    rows.into_iter()
        .map(|(entry, feed)| {
            let snippet = matches
                .iter()
                .find(|m| m.matched_id == entry.id)
                .and_then(|m| m.snippet.clone());
            ShortEntryWithFeed {
                entry,
                feed,
                snippet,
            }
        })
        .collect()
}

pub fn trim_feed_history(feed: Feed, app_handle: tauri::AppHandle) {
    let conn = &mut establish_connection(&app_handle);

    if feed.history_limit <= 0 {
        return;
    }

    let entry_count: i64 = entries::table
        .filter(entries::feed_id.eq(feed.id))
        .filter(entries::read_later.ne(1))
        .count()
        .get_result(conn)
        .expect("Error counting entries");

    if entry_count <= feed.history_limit as i64 {
        return;
    }

    let to_delete = entry_count - feed.history_limit as i64;

    let delete_ids: Vec<i32> = entries::table
        .filter(entries::feed_id.eq(feed.id))
        .filter(entries::read_later.ne(1))
        .order(entries::pub_date.asc())
        .select(entries::id)
        .limit(to_delete)
        .load(conn)
        .expect("Error getting entry IDs to delete");

    let result = diesel::delete(entries::table)
        .filter(entries::id.eq_any(delete_ids))
        .execute(conn);

    match result {
        Ok(count) => {
            log::info!(target: "chaski:entries","Trimmed {} entries from feed {}", count, feed.id);
        }
        Err(e) => {
            log::error!(target: "chaski:entries","Error trimming feed {} history: {}", feed.id, e);
        }
    }
}

// SQLite limits bind variables per statement (999 on older builds); entries have 15 columns.
const INSERT_BATCH_SIZE: usize = 50;

/// Keeps at most `feed.entry_limit` entries (the list is expected newest first).
pub fn limit_for_feed(feed: &Feed, mut list_entries: Vec<NewEntry>) -> Vec<NewEntry> {
    list_entries.truncate(feed.entry_limit.max(0) as usize);
    list_entries
}

/// Inserts the entries of a single feed (all must share the same `feed_id`), skipping
/// links that already exist, in batches.
pub async fn create_list(list_entries: Vec<NewEntry>, app_handle: tauri::AppHandle) -> Vec<Entry> {
    let Some(first) = list_entries.first() else {
        return Vec::new();
    };
    let conn = &mut establish_connection(&app_handle);

    let existing_links: std::collections::HashSet<String> = entries
        .filter(feed_id.eq(first.feed_id))
        .select(entries::link)
        .load::<String>(conn)
        .unwrap_or_default()
        .into_iter()
        .collect();

    let new_entries: Vec<NewEntry> = list_entries
        .into_iter()
        .filter(|entry| !existing_links.contains(&entry.link))
        .collect();

    let mut created_entries = Vec::with_capacity(new_entries.len());
    for batch in new_entries.chunks(INSERT_BATCH_SIZE) {
        // Take the write lock up front: the entries_fts trigger makes a deferred transaction
        // read before it writes, and SQLite then skips busy_timeout and fails at once.
        match conn.immediate_transaction(|conn| {
            diesel::insert_into(entries)
                .values(batch)
                .returning(Entry::as_returning())
                .get_results::<Entry>(conn)
        }) {
            Ok(created) => created_entries.extend(created),
            Err(e) => log::error!(target: "chaski:entries", "Error saving new entries: {}", e),
        }
    }

    created_entries
}
