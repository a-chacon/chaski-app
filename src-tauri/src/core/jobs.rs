use crate::core::common::remove_html_tags;
use crate::entities::entries;
use crate::entities::filters;
use crate::entities::filters::FilterFilters;
use crate::models::{Entry, Feed};
use crate::utils::notifications::notify_new_entries;
use crate::utils::scrape::{scrape_entry_content, scrape_feed_entries};
use chrono::Utc;

fn text_length(html: &Option<String>) -> usize {
    remove_html_tags(html.clone())
        .unwrap_or_default()
        .chars()
        .filter(|c| !c.is_whitespace())
        .count()
}

/// Fills the entry with the text of its web page. Returns false and leaves the entry as it was
/// if the page can't be read or has less text than the entry already has.
pub async fn complete_entry(entry: &mut Entry) -> bool {
    let page = match scrape_entry_content(&entry.link).await {
        Ok(page) => page,
        Err(e) => {
            log::warn!(target: "chaski:jobs", "Error scraping entry {}: {}", entry.id, e);
            return false;
        }
    };

    let current_length = text_length(&entry.content).max(text_length(&entry.description));
    if text_length(&page.content) < current_length.max(1) {
        return false;
    }

    if text_length(&entry.title) == 0 {
        entry.title = page.title;
    }
    if text_length(&entry.description) == 0 {
        entry.description = page.description;
    }
    entry.content = page.content;
    entry.full_content_at = Some(Utc::now().naive_utc());

    true
}

pub async fn collect_feed_content(feed: &Feed, app_handle: tauri::AppHandle) {
    log::info!(target: "chaski:jobs","Collecting feed content for {:?}", feed.link);
    let response_found_entries = scrape_feed_entries(feed).await;
    let mut updated_feed = feed.clone();

    if let Ok(found_entries) = response_found_entries {
        let filter_filters = Some(FilterFilters {
            feed_id_eq: Some(feed.id),
        });
        let final_entries = filters::apply_filters(
            found_entries,
            filters::index(filter_filters, app_handle.clone()),
        );
        let limited_entries = entries::limit_for_feed(feed, final_entries);

        if let Some(first_entry) = limited_entries.first() {
            updated_feed.latest_entry = first_entry.pub_date;

            let created_entries = entries::create_list(limited_entries, app_handle.clone()).await;
            entries::trim_feed_history(feed.clone(), app_handle.clone());
            notify_new_entries(app_handle.clone(), feed, created_entries);
        } else {
            log::info!(
                "No entries found in limited_entries for feed {:?}",
                updated_feed.link
            );
        }
    }

    updated_feed.last_fetch = Some(Utc::now().naive_utc());
    if let Err(e) = crate::entities::feeds::update(feed.id, updated_feed, app_handle.clone()) {
        log::error!(target: "chaski:jobs", "Failed to update feed {} after content collection: {}", feed.id, e);
    }
}
