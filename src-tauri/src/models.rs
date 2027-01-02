use super::schema::{accounts, configurations, entries, entry_tags, feeds, filters, tags};
use crate::core::common::{
    calculate_default_fetch_interval, parse_date_to_utc, parse_rfc822_to_naive_datetime,
};
use chrono::{DateTime, NaiveDateTime, Utc};
use diesel::prelude::*;
use diesel::sql_types::{BigInt, Integer, Text};
use serde::{Deserialize, Serialize};

#[derive(Identifiable, Queryable, Selectable, Serialize, Debug, Clone)]
#[diesel(table_name = accounts)]
pub struct Account {
    pub id: i32,
    pub name: String,
    pub kind: String,
    #[serde(skip_serializing)]
    pub auth_token: Option<String>,
    pub server_url: Option<String>,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
}

#[derive(Insertable, Debug, Serialize, Deserialize)]
#[diesel(table_name = accounts)]
pub struct NewAccount {
    pub name: String,
    pub kind: String,
    pub auth_token: Option<String>,
    pub server_url: Option<String>,
}

/// Login of a greaderapi account. Only used to get a token: never store or log it.
#[derive(Deserialize)]
pub struct AccountCredentials {
    pub username: String,
    pub password: String,
}

#[derive(AsChangeset, Debug, Serialize, Deserialize)]
#[diesel(table_name = accounts)]
pub struct UpdateAccount {
    pub name: Option<String>,
    pub auth_token: Option<String>,
    pub server_url: Option<String>,
}

#[derive(
    Identifiable,
    Queryable,
    Selectable,
    Serialize,
    Clone,
    Debug,
    AsChangeset,
    Deserialize,
    QueryableByName,
)]
#[diesel(table_name = feeds)]
#[diesel(belongs_to(Account))]
pub struct Feed {
    pub id: i32,
    pub title: String,
    pub description: String,
    pub link: String,
    pub icon: Option<String>,
    pub last_fetch: Option<NaiveDateTime>,
    pub latest_entry: Option<NaiveDateTime>,
    pub kind: String,
    pub items_count: Option<i32>,
    pub folder: Option<String>,
    pub proxy: String,
    pub entry_limit: i32,
    pub history_limit: i32,
    pub update_interval_minutes: i32,
    pub notifications_enabled: i32,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
    pub account_id: Option<i32>,
    pub external_id: Option<String>,
    pub default_entry_type: String,
}

#[derive(QueryableByName, Queryable, Debug, Serialize)]
pub struct IndexFeed {
    #[diesel(sql_type = Integer)]
    pub id: i32,
    #[diesel(sql_type = Text)]
    pub title: String,
    #[diesel(sql_type = Text)]
    pub folder: String,
    #[diesel(sql_type = Text)]
    pub icon: String,
    #[diesel(sql_type = BigInt)]
    pub unread_count: i64,
}

#[derive(Insertable, Debug, Serialize, Deserialize, Clone)]
#[diesel(table_name = feeds)]
pub struct NewFeed {
    pub title: String,
    pub description: String,
    pub link: String,
    pub icon: Option<String>,
    pub last_fetch: Option<NaiveDateTime>,
    pub latest_entry: Option<NaiveDateTime>,
    pub kind: String,
    pub items_count: Option<i32>,
    pub folder: Option<String>,
    pub update_interval_minutes: i32,
    pub notifications_enabled: i32,
    pub account_id: Option<i32>,
    pub external_id: Option<String>,
    pub default_entry_type: String,
}

#[derive(
    Identifiable,
    Queryable,
    Selectable,
    Serialize,
    Deserialize,
    Associations,
    Debug,
    AsChangeset,
    QueryableByName,
    Clone,
)]
#[diesel(belongs_to(Feed))]
#[diesel(table_name = entries)]
pub struct Entry {
    pub id: i32,
    pub title: Option<String>,
    pub link: String,
    pub thumbnail: Option<String>,
    pub pub_date: Option<NaiveDateTime>,
    pub description: Option<String>,
    pub content: Option<String>,
    pub read_later: i32,
    pub read: i32,
    pub hide: i32,
    pub author: Option<String>,
    pub feed_id: i32,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
    pub external_id: Option<String>,
    pub entry_type: String,
    pub media_content_url: Option<String>,
    pub media_content_type: Option<String>,
}

#[derive(Insertable, Debug, Clone, Serialize)]
#[diesel(table_name = entries)]
pub struct NewEntry {
    pub title: Option<String>,
    pub link: String,
    pub thumbnail: Option<String>,
    pub pub_date: Option<NaiveDateTime>,
    pub description: Option<String>,
    pub content: Option<String>,
    pub read_later: i32,
    pub read: i32,
    pub hide: i32,
    pub author: Option<String>,
    pub feed_id: i32,
    pub external_id: Option<String>,
    pub entry_type: String,
    pub media_content_url: Option<String>,
    pub media_content_type: Option<String>,
}

#[derive(Debug, PartialEq, Queryable, Selectable, Serialize)]
#[diesel(table_name = entries)]
pub struct ShortEntry {
    pub id: i32,
    pub title: Option<String>,
    pub link: String,
    pub thumbnail: Option<String>,
    pub pub_date: Option<NaiveDateTime>,
    pub description: Option<String>,
    pub read_later: i32,
    pub read: i32,
    pub hide: i32,
    pub feed_id: i32,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
    pub entry_type: String,
    pub external_id: Option<String>,
    pub media_content_url: Option<String>,
    pub media_content_type: Option<String>,
}

#[derive(Serialize)]
pub struct ShortEntryWithFeed {
    #[serde(flatten)]
    pub entry: ShortEntry,
    pub feed: Feed,
    /// Search excerpt with matches wrapped in \u{1}..\u{2}. Only set by search.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub snippet: Option<String>,
}

#[derive(Serialize)]
pub struct EntryWithFeed {
    #[serde(flatten)]
    pub entry: Entry,
    pub feed: Feed,
}

#[derive(Debug, Queryable, Insertable, AsChangeset)]
#[diesel(belongs_to(Entry))]
#[diesel(table_name = tags)]
pub struct Tag {
    pub id: i32,
    pub value: String,
    pub entry_id: i32,
}

// Define the EntryTag model (for many-to-many relationships)
#[derive(Debug, Queryable, Insertable)]
#[diesel(table_name = entry_tags)]
pub struct EntryTag {
    pub entry_id: i32,
    pub tag_id: i32,
}

#[derive(Debug, Queryable, Insertable, Selectable, Serialize, AsChangeset, Deserialize)]
#[diesel(table_name = filters)]
pub struct Filter {
    pub id: i32,
    pub field: String,
    pub operator: String,
    pub value: String,
    pub logical_operator: String,
    pub feed_id: i32,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
}

#[derive(Debug, Queryable, Insertable, Selectable, Serialize, Deserialize)]
#[diesel(table_name = filters)]
pub struct NewFilter {
    pub field: String,
    pub operator: String,
    pub value: String,
    pub logical_operator: String,
    pub feed_id: i32,
}

#[derive(Identifiable, Queryable, Selectable, Serialize, Debug, Deserialize, AsChangeset)]
#[diesel(table_name = configurations)]
pub struct Configuration {
    pub id: i32,
    pub name: String,
    pub value: String,
    pub kind: String,
    pub updated_at: NaiveDateTime,
    pub created_at: NaiveDateTime,
}

/// A feed together with the entries found while scraping it. The entries have
/// `feed_id == 0` until the feed is inserted and its real id is known.
#[derive(Debug, Clone)]
pub struct ScrapedFeed {
    pub feed: NewFeed,
    pub entries: Vec<NewEntry>,
}

impl ScrapedFeed {
    pub fn from_rss(mut channel: rss::Channel, link: &str) -> Self {
        let mut feed = NewFeed::from(&channel);
        feed.link = link.to_string();

        let entries = std::mem::take(&mut channel.items)
            .into_iter()
            .map(|item| NewEntry::from_rss_item(item, link, &feed.default_entry_type))
            .collect();

        ScrapedFeed { feed, entries }
    }

    pub fn from_atom(mut atom: atom_syndication::Feed, link: &str) -> Self {
        let mut feed = NewFeed::from(&atom);
        feed.link = link.to_string();

        let entries = std::mem::take(&mut atom.entries)
            .into_iter()
            .filter_map(|entry| {
                NewEntry::from_atom_entry(entry, &feed.title, &feed.default_entry_type)
            })
            .collect();

        ScrapedFeed { feed, entries }
    }
}

/// The `pubDate` of an item, or the `dc:date` that RSS 1.0 uses instead.
fn item_date(item: &rss::Item) -> Option<DateTime<Utc>> {
    let dc_date = || item.dublin_core_ext()?.dates().first().map(String::as_str);

    item.pub_date().or_else(dc_date).and_then(parse_date_to_utc)
}

impl From<&rss::Channel> for NewFeed {
    fn from(channel: &rss::Channel) -> Self {
        let entries_pub_dates: Vec<DateTime<Utc>> =
            channel.items.iter().filter_map(item_date).collect();

        let update_interval = calculate_default_fetch_interval(&entries_pub_dates, 30, 1440);

        NewFeed {
            title: channel.title.to_string(),
            description: channel.description.to_string(),
            link: channel.link.to_string(),
            icon: channel.image().map(|img| img.url().to_string()),
            last_fetch: Some(Utc::now().naive_utc()),
            latest_entry: parse_rfc822_to_naive_datetime(channel.pub_date.clone()),
            kind: String::from("rss"),
            items_count: Some(channel.items.len() as i32),
            folder: None,
            update_interval_minutes: update_interval,
            notifications_enabled: 0,
            account_id: None,
            external_id: None,
            default_entry_type: String::from("entry"),
        }
    }
}

impl From<&atom_syndication::Feed> for NewFeed {
    fn from(feed: &atom_syndication::Feed) -> Self {
        let entries_pub_dates: Vec<DateTime<Utc>> = feed
            .entries
            .iter()
            .map(|entry| entry.updated.with_timezone(&Utc)) // Convert to Utc
            .collect();
        let update_interval: i32 = calculate_default_fetch_interval(&entries_pub_dates, 30, 1440);

        NewFeed {
            title: feed.title.to_string(),
            description: feed
                .subtitle
                .as_ref()
                .map(|text| text.as_str().to_string())
                .unwrap_or("".to_string()),
            link: feed.base.clone().unwrap_or("".to_string()),
            icon: feed.icon.clone().or(feed.logo.clone()),
            last_fetch: Some(Utc::now().naive_utc()),
            latest_entry: Some(feed.updated.naive_utc()),
            kind: String::from("atom"),
            items_count: Some(feed.entries.len() as i32),
            folder: None,
            update_interval_minutes: update_interval,
            notifications_enabled: 0,
            account_id: None,
            external_id: None,
            default_entry_type: String::from("entry"),
        }
    }
}

impl From<&Entry> for NewEntry {
    fn from(entry: &Entry) -> Self {
        NewEntry {
            title: entry.title.clone(),
            link: entry.link.clone(),
            thumbnail: entry.thumbnail.clone(),
            pub_date: entry.pub_date,
            description: entry.description.clone(),
            content: entry.content.clone(),
            read_later: entry.read_later,
            read: entry.read,
            hide: entry.hide,
            author: entry.author.clone(),
            feed_id: entry.feed_id,
            external_id: entry.external_id.clone(),
            entry_type: entry.entry_type.clone(),
            media_content_url: entry.media_content_url.clone(),
            media_content_type: entry.media_content_type.clone(),
        }
    }
}

impl NewEntry {
    pub fn from_feed_and_item(feed: &Feed, item: rss::Item) -> Self {
        Self::from_rss_item(item, &feed.link, &feed.default_entry_type).with_feed_id(feed.id)
    }

    pub fn from_feed_and_entry(feed: &Feed, entry: atom_syndication::Entry) -> Option<Self> {
        Self::from_atom_entry(entry, &feed.title, &feed.default_entry_type)
            .map(|new_entry| new_entry.with_feed_id(feed.id))
    }

    pub fn with_feed_id(mut self, feed_id: i32) -> Self {
        self.feed_id = feed_id;
        self
    }

    pub fn from_rss_item(item: rss::Item, fallback_link: &str, entry_type: &str) -> Self {
        let mut media_content_url = None;
        let mut media_content_type = Some(String::from("image/png"));
        let mut thumbnail = None;

        let pub_date = item_date(&item).map(|date| date.naive_utc());

        let extensions = item.extensions();
        if let Some(media_map) = extensions.get("media") {
            // Check for media:content
            if let Some(contents) = media_map.get("content") {
                if let Some(first_content) = contents.first() {
                    if let Some(url) = first_content.attrs.get("url").cloned() {
                        media_content_url = Some(url);
                        if let Some(media_type) = first_content.attrs.get("type").cloned() {
                            media_content_type = Some(media_type);
                        }
                    }
                }
            }

            if let Some(thumbnails) = media_map.get("thumbnail") {
                if let Some(first_thumbnail) = thumbnails.first() {
                    if let Some(thumbnail_url) = first_thumbnail.attrs.get("url").cloned() {
                        thumbnail = Some(thumbnail_url);
                    }
                }
            }
        }

        NewEntry {
            feed_id: 0,
            title: item.title,
            link: item.link.unwrap_or_else(|| fallback_link.to_string()),
            thumbnail,
            pub_date,
            description: crate::core::common::remove_html_tags(item.description.clone()),
            content: item.content.or(item.description),
            read_later: 0,
            read: 0,
            hide: 0,
            author: item.author,
            external_id: None,
            entry_type: entry_type.to_string(),
            media_content_url,
            media_content_type,
        }
    }

    pub fn from_atom_entry(
        entry: atom_syndication::Entry,
        author: &str,
        entry_type: &str,
    ) -> Option<Self> {
        let link = entry.links.into_iter().next()?.href;
        let pub_date = entry
            .published
            .map(|dt| dt.naive_utc())
            .or(Some(entry.updated.naive_utc()));
        let summary = Some(entry.summary.unwrap_or_default().value);

        Some(NewEntry {
            feed_id: 0,
            title: Some(entry.title.value),
            link,
            thumbnail: None,
            pub_date,
            description: crate::core::common::remove_html_tags(summary.clone()),
            content: entry.content.and_then(|content| content.value).or(summary),
            read_later: 0,
            read: 0,
            hide: 0,
            author: Some(author.to_string()),
            external_id: None,
            entry_type: entry_type.to_string(),
            media_content_url: None,
            media_content_type: None,
        })
    }
}

#[cfg(test)]
impl Feed {
    pub fn fixture() -> Self {
        let epoch = DateTime::from_timestamp(0, 0).unwrap().naive_utc();
        Feed {
            id: 1,
            title: "My feed".to_string(),
            description: String::new(),
            link: "https://example.com/rss".to_string(),
            icon: None,
            last_fetch: None,
            latest_entry: None,
            kind: "rss".to_string(),
            items_count: None,
            folder: None,
            proxy: String::new(),
            entry_limit: 0,
            history_limit: 0,
            update_interval_minutes: 60,
            notifications_enabled: 0,
            created_at: epoch,
            updated_at: epoch,
            account_id: Some(1),
            external_id: None,
            default_entry_type: "entry".to_string(),
        }
    }
}

#[cfg(test)]
impl NewFeed {
    pub fn fixture() -> Self {
        NewFeed {
            title: "My feed".to_string(),
            description: String::new(),
            link: "https://example.com/rss".to_string(),
            icon: None,
            last_fetch: None,
            latest_entry: None,
            kind: "rss".to_string(),
            items_count: None,
            folder: None,
            update_interval_minutes: 60,
            notifications_enabled: 0,
            account_id: None,
            external_id: None,
            default_entry_type: "entry".to_string(),
        }
    }
}

#[cfg(test)]
impl Entry {
    pub fn fixture() -> Self {
        let epoch = DateTime::from_timestamp(0, 0).unwrap().naive_utc();
        Entry {
            id: 1,
            title: Some("Title".to_string()),
            link: "https://example.com/a".to_string(),
            thumbnail: None,
            pub_date: None,
            description: None,
            content: None,
            read_later: 0,
            read: 0,
            hide: 0,
            author: None,
            feed_id: 1,
            created_at: epoch,
            updated_at: epoch,
            external_id: None,
            entry_type: "entry".to_string(),
            media_content_url: None,
            media_content_type: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn datetime(y: i32, m: u32, d: u32, h: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(y, m, d)
            .unwrap()
            .and_hms_opt(h, 0, 0)
            .unwrap()
    }

    fn rss_channel(items: &str) -> rss::Channel {
        let xml = format!(
            r#"<?xml version="1.0"?>
<rss version="2.0" xmlns:media="http://search.yahoo.com/mrss/">
<channel>
  <title>Blog</title>
  <link>https://example.com</link>
  <description>About things</description>
  <pubDate>Mon, 01 Jan 2024 10:00:00 +0000</pubDate>
  <image><url>https://example.com/logo.png</url><title>Blog</title><link>https://example.com</link></image>
  {items}
</channel>
</rss>"#
        );
        rss::Channel::read_from(xml.as_bytes()).unwrap()
    }

    fn atom_feed(attrs: &str, extra: &str, entries: &str) -> atom_syndication::Feed {
        let xml = format!(
            r#"<?xml version="1.0"?>
<feed xmlns="http://www.w3.org/2005/Atom" {attrs}>
  <id>urn:feed</id>
  <title>Atom blog</title>
  <updated>2024-01-02T10:00:00Z</updated>
  {extra}
  {entries}
</feed>"#
        );
        xml.parse().unwrap()
    }

    fn atom_entry(inner: &str) -> atom_syndication::Entry {
        atom_feed("", "", &format!("<entry><id>urn:e</id><title>Post</title><updated>2024-01-02T10:00:00Z</updated>{inner}</entry>"))
            .entries
            .remove(0)
    }

    // ── NewFeed from rss / atom ───────────────────────────────────────────────

    #[test]
    fn new_feed_from_rss_channel() {
        let channel = rss_channel(
            "<item><title>One</title><pubDate>Mon, 01 Jan 2024 10:00:00 +0000</pubDate></item>",
        );

        let feed = NewFeed::from(&channel);

        assert_eq!(feed.title, "Blog");
        assert_eq!(feed.description, "About things");
        assert_eq!(feed.link, "https://example.com");
        assert_eq!(feed.icon.as_deref(), Some("https://example.com/logo.png"));
        assert_eq!(feed.kind, "rss");
        assert_eq!(feed.items_count, Some(1));
        assert_eq!(feed.latest_entry, Some(datetime(2024, 1, 1, 10)));
        assert_eq!(feed.folder, None);
        assert_eq!(feed.account_id, None);
        assert_eq!(feed.external_id, None);
        assert_eq!(feed.default_entry_type, "entry");
        assert!(feed.last_fetch.is_some());
        // Fewer than two dates: falls back to the maximum interval
        assert_eq!(feed.update_interval_minutes, 1440);
    }

    #[test]
    fn new_feed_from_atom_feed() {
        let atom = atom_feed(
            r#"xml:base="https://example.com/""#,
            "<subtitle>About things</subtitle><logo>https://example.com/logo.png</logo>",
            "<entry><id>urn:e</id><title>Post</title><updated>2024-01-02T10:00:00Z</updated></entry>",
        );

        let feed = NewFeed::from(&atom);

        assert_eq!(feed.title, "Atom blog");
        assert_eq!(feed.description, "About things");
        assert_eq!(feed.link, "https://example.com/");
        assert_eq!(feed.icon.as_deref(), Some("https://example.com/logo.png"));
        assert_eq!(feed.kind, "atom");
        assert_eq!(feed.items_count, Some(1));
        assert_eq!(feed.latest_entry, Some(datetime(2024, 1, 2, 10)));
        assert_eq!(feed.update_interval_minutes, 1440);
    }

    #[test]
    fn new_feed_from_atom_prefers_icon_over_logo_and_defaults_empty_fields() {
        let atom = atom_feed(
            "",
            "<icon>https://example.com/icon.png</icon><logo>https://example.com/logo.png</logo>",
            "",
        );

        let feed = NewFeed::from(&atom);

        assert_eq!(feed.icon.as_deref(), Some("https://example.com/icon.png"));
        assert_eq!(feed.description, "");
        assert_eq!(feed.link, "");
        assert_eq!(feed.items_count, Some(0));
    }

    // ── NewEntry from rss items ───────────────────────────────────────────────

    #[test]
    fn new_entry_from_rss_item() {
        let channel = rss_channel(
            r#"<item>
                <title>One</title>
                <link>https://example.com/one</link>
                <description>&lt;p&gt;Hello &lt;b&gt;world&lt;/b&gt;&lt;/p&gt;</description>
                <author>ann@example.com</author>
                <pubDate>Mon, 01 Jan 2024 10:00:00 +0000</pubDate>
            </item>"#,
        );
        let item = channel.items().first().unwrap().clone();

        let entry = NewEntry::from_rss_item(item, "https://fallback", "video");

        assert_eq!(entry.feed_id, 0);
        assert_eq!(entry.title.as_deref(), Some("One"));
        assert_eq!(entry.link, "https://example.com/one");
        assert_eq!(entry.description.as_deref(), Some("Hello world"));
        assert_eq!(entry.content.as_deref(), Some("<p>Hello <b>world</b></p>"));
        assert_eq!(entry.author.as_deref(), Some("ann@example.com"));
        assert_eq!(entry.pub_date, Some(datetime(2024, 1, 1, 10)));
        assert_eq!(entry.entry_type, "video");
        assert_eq!((entry.read, entry.read_later, entry.hide), (0, 0, 0));
        assert_eq!(entry.external_id, None);
        assert_eq!(entry.media_content_url, None);
        assert_eq!(entry.media_content_type.as_deref(), Some("image/png"));
    }

    #[test]
    fn new_entry_from_rss_item_uses_the_fallback_link() {
        let channel = rss_channel("<item><title>One</title></item>");
        let item = channel.items().first().unwrap().clone();

        let entry = NewEntry::from_rss_item(item, "https://fallback", "entry");

        assert_eq!(entry.link, "https://fallback");
        assert_eq!(entry.pub_date, None);
    }

    #[test]
    fn new_entry_from_rss_item_reads_media_content_and_thumbnail() {
        let channel = rss_channel(
            r#"<item>
                <title>One</title>
                <media:content url="https://example.com/v.mp4" type="video/mp4"/>
                <media:thumbnail url="https://example.com/t.jpg"/>
            </item>"#,
        );
        let item = channel.items().first().unwrap().clone();

        let entry = NewEntry::from_rss_item(item, "https://fallback", "entry");

        assert_eq!(
            entry.media_content_url.as_deref(),
            Some("https://example.com/v.mp4")
        );
        assert_eq!(entry.media_content_type.as_deref(), Some("video/mp4"));
        assert_eq!(
            entry.thumbnail.as_deref(),
            Some("https://example.com/t.jpg")
        );
    }

    // ── NewEntry from atom entries ────────────────────────────────────────────

    #[test]
    fn new_entry_from_atom_entry() {
        let atom = atom_entry(
            r#"<link href="https://example.com/post"/>
               <published>2024-01-01T08:00:00Z</published>
               <summary>&lt;p&gt;Short&lt;/p&gt;</summary>
               <content type="html">&lt;p&gt;Long&lt;/p&gt;</content>"#,
        );

        let entry = NewEntry::from_atom_entry(atom, "Atom blog", "entry").unwrap();

        assert_eq!(entry.feed_id, 0);
        assert_eq!(entry.title.as_deref(), Some("Post"));
        assert_eq!(entry.link, "https://example.com/post");
        // `published` wins over `updated`
        assert_eq!(entry.pub_date, Some(datetime(2024, 1, 1, 8)));
        assert_eq!(entry.description.as_deref(), Some("Short"));
        assert_eq!(entry.content.as_deref(), Some("<p>Long</p>"));
        assert_eq!(entry.author.as_deref(), Some("Atom blog"));
    }

    #[test]
    fn new_entry_from_atom_entry_falls_back_to_updated_and_summary() {
        let atom = atom_entry(r#"<link href="https://example.com/post"/><summary>Short</summary>"#);

        let entry = NewEntry::from_atom_entry(atom, "Atom blog", "entry").unwrap();

        assert_eq!(entry.pub_date, Some(datetime(2024, 1, 2, 10)));
        assert_eq!(entry.content.as_deref(), Some("Short"));
    }

    #[test]
    fn new_entry_from_atom_entry_without_link_is_skipped() {
        let atom = atom_entry("<summary>Short</summary>");

        assert!(NewEntry::from_atom_entry(atom, "Atom blog", "entry").is_none());
    }

    // ── Feed + item / entry helpers ───────────────────────────────────────────

    #[test]
    fn new_entry_from_feed_and_item_sets_feed_id_and_type() {
        let channel = rss_channel("<item><title>One</title></item>");
        let item = channel.items().first().unwrap().clone();
        let feed = Feed {
            id: 9,
            default_entry_type: "video".to_string(),
            ..Feed::fixture()
        };

        let entry = NewEntry::from_feed_and_item(&feed, item);

        assert_eq!(entry.feed_id, 9);
        assert_eq!(entry.entry_type, "video");
        assert_eq!(entry.link, "https://example.com/rss");
    }

    #[test]
    fn new_entry_from_feed_and_entry_sets_feed_id() {
        let atom = atom_entry(r#"<link href="https://example.com/post"/>"#);
        let feed = Feed {
            id: 9,
            ..Feed::fixture()
        };

        let entry = NewEntry::from_feed_and_entry(&feed, atom).unwrap();

        assert_eq!(entry.feed_id, 9);
        assert_eq!(entry.author.as_deref(), Some("My feed"));
    }

    #[test]
    fn new_entry_from_entry_copies_every_field() {
        let source = Entry {
            id: 5,
            thumbnail: Some("t".to_string()),
            pub_date: Some(datetime(2024, 1, 1, 10)),
            description: Some("d".to_string()),
            content: Some("c".to_string()),
            read_later: 1,
            read: 1,
            hide: 1,
            author: Some("a".to_string()),
            feed_id: 3,
            external_id: Some("ext".to_string()),
            entry_type: "video".to_string(),
            media_content_url: Some("u".to_string()),
            media_content_type: Some("m".to_string()),
            ..Entry::fixture()
        };

        let entry = NewEntry::from(&source);

        assert_eq!(entry.title, source.title);
        assert_eq!(entry.link, source.link);
        assert_eq!(entry.thumbnail, source.thumbnail);
        assert_eq!(entry.pub_date, source.pub_date);
        assert_eq!(entry.description, source.description);
        assert_eq!(entry.content, source.content);
        assert_eq!(
            (entry.read_later, entry.read, entry.hide, entry.feed_id),
            (1, 1, 1, 3)
        );
        assert_eq!(entry.author, source.author);
        assert_eq!(entry.external_id, source.external_id);
        assert_eq!(entry.entry_type, "video");
        assert_eq!(entry.media_content_url, source.media_content_url);
        assert_eq!(entry.media_content_type, source.media_content_type);
    }

    // ── ScrapedFeed ───────────────────────────────────────────────────────────

    #[test]
    fn scraped_feed_from_rss_uses_the_given_link() {
        let channel = rss_channel("<item><title>One</title></item><item><title>Two</title></item>");

        let scraped = ScrapedFeed::from_rss(channel, "https://example.com/feed.xml");

        assert_eq!(scraped.feed.link, "https://example.com/feed.xml");
        assert_eq!(scraped.feed.items_count, Some(2));
        assert_eq!(scraped.entries.len(), 2);
        assert!(scraped.entries.iter().all(|e| e.feed_id == 0));
        assert_eq!(scraped.entries[0].link, "https://example.com/feed.xml");
    }

    #[test]
    fn scraped_feed_from_atom_skips_entries_without_link() {
        let atom = atom_feed(
            "",
            "",
            r#"<entry><id>urn:1</id><title>With</title><updated>2024-01-02T10:00:00Z</updated><link href="https://example.com/1"/></entry>
               <entry><id>urn:2</id><title>Without</title><updated>2024-01-02T10:00:00Z</updated></entry>"#,
        );

        let scraped = ScrapedFeed::from_atom(atom, "https://example.com/atom.xml");

        assert_eq!(scraped.feed.link, "https://example.com/atom.xml");
        assert_eq!(scraped.feed.kind, "atom");
        assert_eq!(scraped.entries.len(), 1);
        assert_eq!(scraped.entries[0].title.as_deref(), Some("With"));
        assert_eq!(scraped.entries[0].author.as_deref(), Some("Atom blog"));
    }
}
