use crate::entities::entries;
use crate::entities::filters;
use crate::entities::filters::FilterFilters;
use crate::models::{Entry, Feed};
use crate::utils::notifications::notify_new_entries;
use crate::utils::scrape::{scrape_entry_content, scrape_feed_entries, EntryContentData};
use chrono::Utc;
use scraper::{ElementRef, Html, Selector};

/// Separates the media of the feed from the text of the page.
const FEED_MEDIA_END: &str = "<!-- end of feed media -->";

struct Media {
    is_image: bool,
    source: String,
    html: String,
}

/// Number of characters that are shown, without spaces, and the pictures, videos and other embeds.
fn measure(html: &Option<String>) -> (usize, Vec<Media>) {
    let html = Html::parse_fragment(html.as_deref().unwrap_or_default());
    // Without the pictures that only count visits
    let selector = Selector::parse(
        "img:not([width='1']):not([height='1']), iframe, object, embed, video, audio",
    )
    .unwrap();

    let length = html
        .tree
        .nodes()
        .filter(|node| {
            !node
                .parent()
                .and_then(ElementRef::wrap)
                .is_some_and(|parent| {
                    matches!(
                        parent.value().name(),
                        "script" | "style" | "noscript" | "iframe"
                    )
                })
        })
        .filter_map(|node| node.value().as_text())
        .flat_map(|text| text.chars())
        .filter(|c| !c.is_whitespace())
        .count();
    let media = html
        .select(&selector)
        // What is inside another one is its fallback
        .filter(|element| {
            !element
                .ancestors()
                .filter_map(ElementRef::wrap)
                .any(|parent| selector.matches(&parent))
        })
        .map(|element| Media {
            is_image: element.value().name() == "img",
            source: element
                .descendent_elements()
                .find_map(|e| e.attr("srcset").or(e.attr("src")).or(e.attr("data")))
                .unwrap_or_default()
                .to_string(),
            html: element.html(),
        })
        .collect();

    (length, media)
}

/// The videos that the page doesn't have, and the pictures if it has none: the same picture often
/// has another address there.
fn missing_media(media: Vec<Media>, page_media: &[Media]) -> String {
    let page_has_images = page_media
        .iter()
        // The others are waiting for a script
        .any(|m| m.is_image && !m.source.is_empty() && !m.source.starts_with("data:"));

    media
        .into_iter()
        .filter(|m| match m.is_image {
            true => !page_has_images,
            false => {
                m.source.is_empty() || !page_media.iter().any(|other| other.source == m.source)
            }
        })
        .map(|m| m.html)
        .collect()
}

fn text_length(html: &Option<String>) -> usize {
    measure(html).0
}

/// Fills the entry with the text of its web page. Returns false and leaves the entry as it was
/// if the page has nothing better, and an error if it can't be read.
pub async fn complete_entry(entry: &mut Entry) -> Result<bool, ()> {
    let page = scrape_entry_content(&entry.link).await.map_err(
        |e| log::warn!(target: "chaski:jobs", "Error scraping entry {}: {}", entry.id, e),
    )?;

    Ok(fill_entry(entry, page))
}

fn fill_entry(entry: &mut Entry, page: EntryContentData) -> bool {
    // A text that was downloaded before may be wrong, so it is replaced and only the media of the
    // feed stays. The text of the feed can't be recovered, so the page must have as much.
    let (feed_content, description_length) = match (&entry.full_content_at, &entry.content) {
        (Some(_), Some(content)) => {
            let media = content.split_once(FEED_MEDIA_END).map(|(media, _)| media);
            (media.map(String::from), 0)
        }
        _ => (entry.content.clone(), text_length(&entry.description)),
    };
    let (page_length, page_media) = measure(&page.content);
    let (feed_length, feed_media) = measure(&feed_content);
    let missing = missing_media(feed_media, &page_media);

    // The missing media moves to the top, which is only worth it for clearly more text
    let needed = match missing.is_empty() {
        true => feed_length,
        false => feed_length + feed_length / 4,
    };
    if page_length < needed.max(description_length).max(1) {
        return false;
    }

    if text_length(&entry.title) == 0 {
        entry.title = page.title;
    }
    if text_length(&entry.description) == 0 {
        entry.description = page.description;
    }
    entry.content = match missing.is_empty() {
        true => page.content,
        false => page.content.map(|text| missing + FEED_MEDIA_END + &text),
    };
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

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDateTime;

    fn entry(content: &str) -> Entry {
        Entry {
            id: 1,
            title: Some("Title".to_string()),
            link: "https://site.com/post".to_string(),
            thumbnail: None,
            pub_date: None,
            description: Some("Preview".to_string()),
            content: Some(content.to_string()),
            read_later: 0,
            read: 0,
            hide: 0,
            author: None,
            feed_id: 1,
            created_at: NaiveDateTime::default(),
            updated_at: NaiveDateTime::default(),
            external_id: None,
            entry_type: "text".to_string(),
            media_content_url: None,
            media_content_type: None,
            full_content_at: None,
        }
    }

    fn fill(entry: &mut Entry, content: &str) -> bool {
        let page = EntryContentData {
            title: Some("Page title".to_string()),
            description: Some("Page description".to_string()),
            content: Some(content.to_string()),
        };
        fill_entry(entry, page)
    }

    #[test]
    fn replaces_a_preview_with_the_page() {
        let mut entry = entry("<p>Short preview</p>");
        assert!(fill(&mut entry, "<p>The text of the whole article</p>"));
        assert_eq!(
            entry.content.as_deref(),
            Some("<p>The text of the whole article</p>")
        );
        assert_eq!(entry.title.as_deref(), Some("Title"));
        assert_eq!(entry.description.as_deref(), Some("Preview"));
        assert!(entry.full_content_at.is_some());
    }

    #[test]
    fn keeps_the_entry_if_the_page_has_less_text() {
        for page in ["", "<p> </p>", "<p>Not found</p>"] {
            let mut entry = entry("<p>The text of the whole article</p>");
            assert!(!fill(&mut entry, page));
            assert!(entry.full_content_at.is_none());
        }
    }

    #[test]
    fn keeps_the_media_of_the_feed() {
        let video = r#"<iframe src="https://video.com/1"></iframe>"#;
        let comic = r#"<img src="https://site.com/comic.png">"#;
        let page = "<p>The text of the whole article</p>";

        let article = format!("{page}{video}");
        let mut full = entry(&article);
        assert!(!fill(&mut full, "<p>The text of the whole article!</p>"));
        assert_eq!(full.content, Some(article));

        for media in [video, comic] {
            let mut preview = entry(&format!("<p>Watch it</p>{media}"));
            // The second time replaces a downloaded text
            for _ in 0..2 {
                assert!(fill(&mut preview, page));
                assert_eq!(
                    preview.content,
                    Some(format!("{media}{FEED_MEDIA_END}{page}"))
                );
            }
        }
    }

    #[test]
    fn adds_only_the_media_that_the_page_lacks() {
        let kept = r#"<video><source src="https://video.com/1.mp4"></video>"#;
        let lost = r#"<iframe src="https://video.com/2"></iframe>"#;
        let page = format!(
            r#"<p>The whole article</p>{kept}<audio src="/listen.mp3"></audio><img src="/large.png">"#
        );

        let mut entry = entry(&format!(r#"{kept}{lost}<img src="/small.png">"#));
        assert!(fill(&mut entry, &page));
        assert_eq!(entry.content, Some(format!("{lost}{FEED_MEDIA_END}{page}")));
    }

    #[test]
    fn compares_only_the_text_that_is_shown() {
        let mut entry = entry(
            "<p>Tom&nbsp;&amp;&nbsp;Ann&#8217;s</p><script>track()</script><style>p{}</style>\
            <noscript><img src='https://site.com/picture.jpg'></noscript>",
        );
        assert!(fill(&mut entry, "<p>Tom & Ann\u{2019}s home</p>"));
    }

    #[test]
    fn downloading_again_repairs_a_bad_download() {
        let mut entry = entry(
            "<p>We use cookies. Accept them all to keep reading.</p><video src='/ad'></video>",
        );
        entry.full_content_at = Some(NaiveDateTime::default());
        entry.description = Some("A description that is longer than the article".to_string());
        assert!(!fill(&mut entry, "<p> </p>"));
        assert!(fill(&mut entry, "<p>The whole article</p>"));
        assert_eq!(entry.content.as_deref(), Some("<p>The whole article</p>"));
    }

    #[test]
    fn ignores_pictures_that_are_not_shown() {
        let mut preview = entry(r#"<p>The text of the</p><img src="/count" width="1" height="1">"#);
        assert!(fill(&mut preview, "<p>The text of the page</p>"));
        assert_eq!(
            preview.content.as_deref(),
            Some("<p>The text of the page</p>")
        );

        let comic = r#"<img src="/comic.png">"#;
        let page = r#"<p>The strip</p><img src="data:image/gif;base64,R0" data-src="/large.png">"#;
        let mut preview = entry(comic);
        assert!(fill(&mut preview, page));
        assert_eq!(
            preview.content,
            Some(format!("{comic}{FEED_MEDIA_END}{page}"))
        );
    }
}
