use crate::models::{Feed, NewEntry, ScrapedFeed};
use chrono::NaiveDateTime;
use futures_util::{stream, StreamExt};
use readabilityrs::Readability;
use reqwest::{
    header::{HeaderMap, HeaderValue, ACCEPT, CACHE_CONTROL, CONNECTION, USER_AGENT},
    redirect::Policy,
    Client, Url,
};
use rss::Channel;
use scraper::{Html, Selector};
use std::error::Error;
use std::io::Cursor;
use tokio::time::{sleep, Duration};

fn build_headers() -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert(
        USER_AGENT,
        HeaderValue::from_static("Chaski/0.12 RSS Reader"),
    );
    headers.insert(
        ACCEPT,
        HeaderValue::from_static(
            "application/rss+xml,application/atom+xml,application/xml;q=0.9,text/xml;q=0.8,text/html;q=0.7,*/*;q=0.5",
        ),
    );
    headers.insert(CONNECTION, HeaderValue::from_static("keep-alive"));
    headers.insert("DNT", HeaderValue::from_static("1"));
    headers.insert(CACHE_CONTROL, HeaderValue::from_static("no-cache"));

    headers
}

fn create_async_client() -> Result<Client, Box<dyn std::error::Error>> {
    let headers = build_headers();
    let client = Client::builder()
        .timeout(Duration::from_secs(30))
        .pool_max_idle_per_host(0)
        .redirect(Policy::limited(10))
        .default_headers(headers)
        .build()?;

    Ok(client)
}

async fn fetch_with_retries(
    client: &Client,
    link: &str,
    retries: usize,
) -> Result<reqwest::Response, reqwest::Error> {
    let mut attempts = 0;

    while attempts < retries {
        match client.get(link).send().await {
            Ok(response) => return Ok(response),
            Err(err) => {
                println!("Error: {:?}", err);
                attempts += 1;
                if attempts >= retries {
                    return Err(err);
                }
                sleep(Duration::from_secs(2)).await;
            }
        }
    }

    unreachable!()
}

pub async fn scrape_site_feeds(
    link: String,
) -> Result<Vec<ScrapedFeed>, Box<dyn std::error::Error>> {
    let client = create_async_client()?;
    let response = fetch_with_retries(&client, link.as_str(), 3).await?;

    let mut new_feeds = Vec::new();

    if !response.status().is_success() {
        return Ok(Vec::new());
    }

    let page_url = response.url().clone();
    let body_bytes = response.bytes().await?;
    let body = String::from_utf8_lossy(&body_bytes);

    if is_feed_body(&body) {
        new_feeds.extend(parse_feed(&body_bytes, &link).await?);
    } else if body.contains("<html") {
        extract_feeds_from_html(body.to_string(), &mut new_feeds, &link).await?;
    }

    if new_feeds.is_empty() {
        new_feeds.extend(autodiscover_feed(&page_url, &body).await?);
    }

    Ok(new_feeds)
}

/// Name of the first element, skipping the XML declaration, doctype and comments.
fn root_tag(body: &str) -> Option<&str> {
    let mut rest = body;

    loop {
        rest = &rest[rest.find('<')? + 1..];

        if rest.starts_with("!--") {
            rest = &rest[rest.find("-->")?..];
        } else if !rest.starts_with(['?', '!']) {
            return rest
                .split(|c: char| c.is_whitespace() || c == '>' || c == '/')
                .next();
        }
    }
}

fn is_feed_body(body: &str) -> bool {
    matches!(root_tag(body), Some("rss" | "rdf:RDF" | "feed"))
}

fn sort_newest_first(entries: &mut [NewEntry]) {
    entries.sort_by(|a, b| {
        let pub_date_a = a.pub_date.unwrap_or(NaiveDateTime::MIN);
        let pub_date_b = b.pub_date.unwrap_or(NaiveDateTime::MIN);

        pub_date_b.cmp(&pub_date_a)
    });
}

async fn parse_feed(
    body_bytes: &[u8],
    link: &str,
) -> Result<Option<ScrapedFeed>, Box<dyn std::error::Error>> {
    let body = String::from_utf8_lossy(body_bytes);

    let mut scraped = match root_tag(&body) {
        Some("rss" | "rdf:RDF") => ScrapedFeed::from_rss(Channel::read_from(body_bytes)?, link),
        Some("feed") => {
            ScrapedFeed::from_atom(atom_syndication::Feed::read_from(body_bytes)?, link)
        }
        _ => return Ok(None),
    };

    sort_newest_first(&mut scraped.entries);

    if scraped.feed.icon.is_none() {
        let client = create_async_client()?;
        scraped.feed.icon = discover_favicon(&client, link).await;
    }

    Ok(Some(scraped))
}

/// The feed at `url`, or `None` if the request fails or the answer is not a feed.
async fn fetch_feed(client: &Client, url: &Url) -> Option<ScrapedFeed> {
    let response = client.get(url.clone()).send().await.ok()?;

    if !response.status().is_success() {
        return None;
    }

    let body_bytes = response.bytes().await.ok()?;
    parse_feed(&body_bytes, url.as_str()).await.ok()?
}

async fn extract_feeds_from_html(
    body: String,
    new_feeds: &mut Vec<ScrapedFeed>,
    link: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let client = create_async_client()?;
    let base = Url::parse(link)?;

    for href in parse_html_for_feeds(&body) {
        if let Ok(href_url) = base.join(&href) {
            new_feeds.extend(fetch_feed(&client, &href_url).await);
        }
    }

    Ok(())
}

fn parse_html_for_feeds(body: &str) -> Vec<String> {
    let document = Html::parse_document(body);
    let selector = Selector::parse("link").unwrap();
    let mut hrefs = Vec::new();

    for element in document.select(&selector) {
        let link_type = element
            .value()
            .attr("type")
            .unwrap_or("")
            .to_ascii_lowercase();
        let is_feed_type = link_type.contains("application/rss+xml")
            || link_type.contains("application/rdf+xml")
            || link_type.contains("application/atom+xml");

        if is_feed_type {
            if let Some(href) = element.value().attr("href") {
                hrefs.push(href.to_string());
            }
        }
    }

    hrefs
}

fn parse_html_for_favicon(body: &str, base_url: &str) -> Option<String> {
    let document = Html::parse_document(body);
    let selector = Selector::parse("link").unwrap();

    let favicon_rels = ["icon", "shortcut icon", "apple-touch-icon", "mask-icon"];

    for element in document.select(&selector) {
        let rel_value = element
            .value()
            .attr("rel")
            .unwrap_or("")
            .to_ascii_lowercase();

        let rel_tokens: Vec<&str> = rel_value.split_whitespace().collect();
        let is_icon_rel = favicon_rels.iter().any(|r| {
            if *r == "shortcut icon" {
                rel_tokens.contains(&"shortcut") && rel_tokens.contains(&"icon")
            } else {
                rel_tokens.contains(r)
            }
        });

        if is_icon_rel {
            if let Some(href) = element.value().attr("href") {
                if let Ok(base) = Url::parse(base_url) {
                    if let Ok(full_url) = base.join(href) {
                        return Some(full_url.to_string());
                    }
                }
            }
        }
    }

    None
}

async fn discover_favicon(client: &Client, link: &str) -> Option<String> {
    let parsed = Url::parse(link).ok()?;

    let mut page_candidates = vec![link.to_string()];
    if let Ok(root) = parsed.join("/") {
        let root_str = root.to_string();
        if root_str != link {
            page_candidates.push(root_str);
        }
    }

    for page_url in page_candidates {
        let response = match client.get(&page_url).send().await {
            Ok(response) if response.status().is_success() => response,
            _ => continue,
        };

        let body = match response.text().await {
            Ok(body) => body,
            Err(_) => continue,
        };

        if let Some(icon_url) = parse_html_for_favicon(&body, &page_url) {
            return Some(icon_url);
        }
    }

    if let Ok(fallback) = parsed.join("/favicon.ico") {
        return Some(fallback.to_string());
    }

    None
}

/// Links in the page body that look like a feed of the same site.
fn parse_html_for_feed_links(body: &str, page_url: &Url) -> Vec<Url> {
    let document = Html::parse_document(body);
    let selector = Selector::parse("a[href]").unwrap();
    let mut urls = Vec::new();

    for element in document.select(&selector) {
        let Ok(url) = page_url.join(element.value().attr("href").unwrap_or("")) else {
            continue;
        };
        let path = url.path().trim_end_matches('/').to_ascii_lowercase();
        let looks_like_feed = ["/rss", "/feed", "/atom", ".rss", ".atom", ".xml"]
            .iter()
            .any(|end| path.ends_with(end));

        if looks_like_feed && url.host() == page_url.host() && !urls.contains(&url) {
            urls.push(url);
        }
    }

    urls.truncate(5);
    urls
}

/// Usual feed addresses, first below `page_url` and then at the root of the site.
fn guess_feed_urls(page_url: &Url) -> Vec<Url> {
    let possible_paths = [
        "feed/",
        "rss/",
        "feed.xml",
        "index.xml",
        "feed.rss",
        "feed.atom",
    ];
    let page_dir = format!("{}/", page_url.path().trim_end_matches('/'));
    let mut urls = Vec::new();

    for dir in [page_dir.as_str(), "/"] {
        for path in possible_paths {
            let mut url = page_url.clone();
            url.set_path(&format!("{dir}{path}"));
            url.set_query(None);
            url.set_fragment(None);

            if !urls.contains(&url) {
                urls.push(url);
            }
        }
    }

    urls
}

/// The first feed among the links of the page and the usual addresses.
async fn autodiscover_feed(
    page_url: &Url,
    body: &str,
) -> Result<Option<ScrapedFeed>, Box<dyn std::error::Error>> {
    let client = create_async_client()?;

    let mut urls = parse_html_for_feed_links(body, page_url);

    for url in guess_feed_urls(page_url) {
        if !urls.contains(&url) {
            urls.push(url);
        }
    }

    let requests: Vec<_> = urls.iter().map(|url| fetch_feed(&client, url)).collect();
    // `buffered` keeps the order, and dropping it cancels the requests still running.
    let mut feeds = stream::iter(requests).buffered(3);

    while let Some(feed) = feeds.next().await {
        if feed.is_some() {
            return Ok(feed);
        }
    }

    Ok(None)
}

pub async fn scrape_feed_entries(feed: &Feed) -> Result<Vec<NewEntry>, ()> {
    let client = create_async_client()
        .map_err(|e| log::error!("Error creating client for feed {}: {}", feed.link, e))?;
    let feed_response = match client.get(&feed.link).send().await {
        Ok(response) => response,
        Err(e) => {
            log::error!("Error fetching feed {}: {}", feed.link, e);
            return Ok(Vec::new());
        }
    };
    let mut new_entries = Vec::new();

    if feed_response.status().is_success() {
        let feed_body_bytes = feed_response
            .bytes()
            .await
            .map_err(|e| log::error!("Error reading feed {}: {}", feed.link, e))?;
        let feed_body_str = String::from_utf8_lossy(&feed_body_bytes);

        let cursor = Cursor::new(feed_body_bytes.to_vec());

        // TODO: I already detect and save if it is rss or feed

        if matches!(root_tag(&feed_body_str), Some("rss" | "rdf:RDF")) {
            let channel = Channel::read_from(cursor)
                .map_err(|e| log::error!("Error parsing feed {}: {}", feed.link, e))?;

            for item in channel.items {
                new_entries.push(NewEntry::from_feed_and_item(feed, item));
            }
        } else if feed_body_str.contains("<feed") {
            let atom_syndication_feed = atom_syndication::Feed::read_from(cursor)
                .map_err(|e| log::error!("Error parsing feed {}: {}", feed.link, e))?;

            new_entries.extend(
                atom_syndication_feed
                    .entries
                    .into_iter()
                    .filter_map(|entry| NewEntry::from_feed_and_entry(feed, entry)),
            );
        }
    }

    sort_newest_first(&mut new_entries);

    Ok(new_entries)
}

#[derive(Debug)]
pub struct EntryContentData {
    pub title: Option<String>,
    pub description: Option<String>,
    pub content: Option<String>,
}

pub async fn scrape_entry_content(url: &str) -> Result<EntryContentData, Box<dyn Error>> {
    let client = create_async_client()?;
    let response = client.get(url).send().await?;

    if !response.status().is_success() {
        return Ok(EntryContentData {
            title: None,
            description: None,
            content: None,
        });
    }

    let body = response.text().await?;
    let readability = Readability::new(&body, None, None)?;

    if let Some(article) = readability.parse() {
        let title = article.title;
        let description = article.excerpt;
        let content = article.content;

        return Ok(EntryContentData {
            title,
            description,
            content,
        });
    }

    Ok(EntryContentData {
        title: None,
        description: None,
        content: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn guesses(page_url: &str) -> Vec<String> {
        guess_feed_urls(&Url::parse(page_url).unwrap())
            .into_iter()
            .map(String::from)
            .collect()
    }

    #[test]
    fn guesses_below_the_page_and_at_the_root() {
        let root = guesses("https://site.com");
        assert_eq!(root.len(), 6);
        assert_eq!(root[3], "https://site.com/index.xml");
        assert_eq!(guesses("https://site.com/"), root);

        let section = guesses("https://site.com/some/section?page=2#top");
        assert_eq!(section[0], "https://site.com/some/section/feed/");
        assert_eq!(section[6..], root);
    }

    #[test]
    fn finds_feed_links_of_the_same_site() {
        let page_url = Url::parse("https://site.com/blog/").unwrap();
        let body = r#"<a href="/index.xml">RSS</a> <a href="atom">Atom</a>
            <a href="https://site.com/index.xml">RSS again</a>
            <a href="/news/live-feed">Article</a> <a href="https://other.com/feed">Other</a>"#;

        let urls: Vec<String> = parse_html_for_feed_links(body, &page_url)
            .into_iter()
            .map(String::from)
            .collect();

        assert_eq!(
            urls,
            ["https://site.com/index.xml", "https://site.com/blog/atom"]
        );
    }

    #[test]
    fn recognizes_feeds_by_their_root_element() {
        assert!(is_feed_body(
            "<?xml version=\"1.0\"?>\n<!-- <html> -->\n<rss version=\"2.0\">"
        ));
        assert!(is_feed_body(
            "\u{feff}<feed xmlns=\"http://www.w3.org/2005/Atom\">"
        ));
        assert!(!is_feed_body(
            "<!DOCTYPE html><html><feedback-form></feedback-form></html>"
        ));
        assert!(!is_feed_body("<feedback-form>"));
        assert!(!is_feed_body("<!-- <rss>"));
    }

    #[test]
    fn uses_feed_reader_headers() {
        let headers = build_headers();

        assert_eq!(
            headers
                .get(USER_AGENT)
                .and_then(|value| value.to_str().ok()),
            Some("Chaski/0.12 RSS Reader")
        );
        assert_eq!(
            headers.get(ACCEPT).and_then(|value| value.to_str().ok()),
            Some("application/rss+xml,application/atom+xml,application/xml;q=0.9,text/xml;q=0.8,text/html;q=0.7,*/*;q=0.5")
        );
        assert!(headers.get("referer").is_none());
    }

    #[test]
    fn reads_rss_1_feeds() {
        let body = r#"<?xml version="1.0"?>
            <rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"
                xmlns="http://purl.org/rss/1.0/" xmlns:dc="http://purl.org/dc/elements/1.1/">
            <channel rdf:about="https://site.com/"><title>Site</title></channel>
            <item rdf:about="https://site.com/1"><title>One</title>
                <link>https://site.com/1</link><dc:date>2026-12-18T14:26+09:00</dc:date></item>
            </rdf:RDF>"#;

        assert!(is_feed_body(body));

        let channel = Channel::read_from(body.as_bytes()).unwrap();
        let scraped = ScrapedFeed::from_rss(channel, "https://site.com/index.rdf");
        let entry = &scraped.entries[0];

        assert_eq!(scraped.feed.title, "Site");
        assert_eq!(entry.title.as_deref(), Some("One"));
        assert_eq!(entry.link, "https://site.com/1");
        assert_eq!(entry.pub_date.unwrap().to_string(), "2026-12-18 05:26:00");
    }

    #[test]
    fn finds_announced_rdf_feeds() {
        let body = r#"<link rel="alternate" type="application/rdf+xml" href="/index.rdf">"#;

        assert_eq!(parse_html_for_feeds(body), ["/index.rdf"]);
    }
}
