use crate::models::{Feed, NewEntry, NewFeed};
use reqwest::{header::LOCATION, redirect::Policy, Client, Response, Url};
use serde::Deserialize;
use std::collections::HashMap;

// ── Subscription list ────────────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
struct GReaderSubscription {
    id: String,
    title: String,
    categories: Vec<GReaderCategory>,
    url: String,
    #[serde(rename = "iconUrl")]
    icon_url: String,
}

#[derive(Debug, Deserialize)]
struct GReaderCategory {
    label: String,
}

#[derive(Debug, Deserialize)]
struct GReaderSubscriptionList {
    subscriptions: Vec<GReaderSubscription>,
}

// ── Stream item contents ─────────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
pub struct GReaderItemContent {
    pub content: String,
}

#[derive(Debug, Deserialize)]
pub struct GReaderItemLink {
    pub href: String,
}

#[derive(Debug, Deserialize)]
pub struct GReaderItemOrigin {
    #[serde(rename = "streamId")]
    pub stream_id: String, // e.g. "feed/https://example.com/feed"
}

#[derive(Debug, Deserialize)]
pub struct GReaderItem {
    pub id: String,
    pub title: Option<String>,
    pub canonical: Option<Vec<GReaderItemLink>>,
    pub alternate: Option<Vec<GReaderItemLink>>,
    pub summary: Option<GReaderItemContent>,
    pub content: Option<GReaderItemContent>,
    pub author: Option<String>,
    pub published: Option<i64>, // unix timestamp
    pub origin: Option<GReaderItemOrigin>,
    pub categories: Option<Vec<String>>,
}

#[derive(Debug, Deserialize)]
struct GReaderItemsResponse {
    items: Vec<GReaderItem>,
}

// ── Client ───────────────────────────────────────────────────────────────────

pub struct GReaderClient {
    pub client: Client,
    pub server_url: String,
    pub auth_token: String,
    post_token: std::sync::Mutex<Option<String>>,
}

const MAX_LOGIN_REDIRECTS: usize = 5;

impl GReaderClient {
    // ── Auth ─────────────────────────────────────────────────────────────────

    /// Posts the login, and posts it again when the server redirects, for example to https.
    /// reqwest would drop the form after a 301 or 302, or send it to another host after a 307.
    async fn send_login(
        server_url: &str,
        username: &str,
        password: &str,
    ) -> Result<Response, String> {
        let client = Client::builder()
            .redirect(Policy::none())
            .build()
            .map_err(|e| format!("API request failed: {}", e))?;
        let mut url = Url::parse(&format!("{}/accounts/ClientLogin", server_url))
            .map_err(|e| format!("Invalid server URL: {}", e))?;

        for _ in 0..=MAX_LOGIN_REDIRECTS {
            let response = client
                .post(url.clone())
                .form(&[("Email", username), ("Passwd", password)])
                .send()
                .await
                .map_err(|e| format!("API request failed: {}", e.without_url()))?;

            if !matches!(response.status().as_u16(), 301 | 302 | 303 | 307 | 308) {
                return Ok(response);
            }

            let target = response
                .headers()
                .get(LOCATION)
                .and_then(|location| location.to_str().ok())
                .and_then(|location| url.join(location).ok())
                .ok_or("The server sent a redirect without a valid address")?;
            let upgrade =
                target.host() == url.host() && url.scheme() == "http" && target.scheme() == "https";
            if target.origin() != url.origin() && !upgrade {
                return Err(
                    "The server redirects the login to another address. Enter the final address of the server"
                        .to_string(),
                );
            }
            url = target;
        }

        Err("The server redirects the login too many times".to_string())
    }

    pub async fn login(server_url: &str, username: &str, password: &str) -> Result<Self, String> {
        let response = Self::send_login(server_url, username, password).await?;

        if !response.status().is_success() {
            return Err(format!("Login failed with status: {}", response.status()));
        }

        let response_text = response
            .text()
            .await
            .map_err(|e| format!("Failed to read response: {}", e))?;

        let mut params = HashMap::new();
        for line in response_text.lines() {
            if let Some((key, value)) = line.split_once('=') {
                params.insert(key.to_string(), value.to_string());
            }
        }

        let auth_token = params
            .get("Auth")
            .ok_or("Missing Auth token in response")?
            .to_string();

        Self::new(server_url.to_string(), auth_token)
    }

    pub fn new(server_url: String, auth_token: String) -> Result<Self, String> {
        if server_url.is_empty() || auth_token.is_empty() {
            return Err("Server URL and auth token must not be empty".to_string());
        }

        Ok(Self {
            client: Client::new(),
            server_url,
            auth_token,
            post_token: std::sync::Mutex::new(None),
        })
    }

    // ── Low-level request helpers ─────────────────────────────────────────────

    pub async fn request(
        &self,
        endpoint: &str,
        params: Option<HashMap<&str, &str>>,
    ) -> Result<String, String> {
        let url = format!("{}/{}", self.server_url, endpoint);

        let mut request = self.client.get(&url).header(
            "Authorization",
            format!("GoogleLogin auth={}", self.auth_token),
        );

        if let Some(params) = params {
            request = request.query(&params);
        }

        let response = request
            .send()
            .await
            .map_err(|e| format!("API request failed: {}", e))?;

        if !response.status().is_success() {
            return Err(format!(
                "API request failed with status: {}",
                response.status()
            ));
        }

        response
            .text()
            .await
            .map_err(|e| format!("Failed to read response: {}", e))
    }

    /// Token sent as form field `T` in POST requests (Miniflux requires it).
    /// Falls back to the auth token when the server has no token endpoint.
    async fn get_post_token(&self) -> String {
        if let Some(t) = self.post_token.lock().unwrap().clone() {
            return t;
        }
        let token = match self.request("reader/api/0/token", None).await {
            Ok(t) if !t.trim().is_empty() => t.trim().to_string(),
            _ => self.auth_token.clone(),
        };
        *self.post_token.lock().unwrap() = Some(token.clone());
        token
    }

    async fn post_form(&self, endpoint: &str, params: Vec<(&str, &str)>) -> Result<String, String> {
        let url = format!("{}/{}", self.server_url, endpoint);
        let token = self.get_post_token().await;
        let mut params = params;
        params.push(("T", token.as_str()));

        let response = self
            .client
            .post(&url)
            .header(
                "Authorization",
                format!("GoogleLogin auth={}", self.auth_token),
            )
            .form(&params)
            .send()
            .await
            .map_err(|e| format!("API request failed: {}", e))?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            return Err(format!("API request failed {}: {}", status, body));
        }

        response
            .text()
            .await
            .map_err(|e| format!("Failed to read response: {}", e))
    }

    // ── Feed subscription CRUD ────────────────────────────────────────────────

    pub async fn get_feeds(&self) -> Result<Vec<NewFeed>, String> {
        let response = self
            .request("reader/api/0/subscription/list?output=json", None)
            .await?;

        let subscriptions: GReaderSubscriptionList = serde_json::from_str(&response)
            .map_err(|e| format!("Failed to parse subscriptions: {}", e))?;

        let feeds = subscriptions
            .subscriptions
            .into_iter()
            .map(|sub| {
                let folder = sub
                    .categories
                    .first()
                    .map(|cat| cat.label.clone())
                    .unwrap_or_default();

                NewFeed {
                    title: sub.title,
                    description: String::new(),
                    link: sub.url,
                    icon: Some(sub.icon_url),
                    last_fetch: None,
                    latest_entry: None,
                    kind: "rss".to_string(),
                    items_count: None,
                    folder: Some(folder),
                    update_interval_minutes: 60,
                    notifications_enabled: 0,
                    account_id: None,
                    external_id: Some(sub.id),
                    default_entry_type: String::from("entry"),
                }
            })
            .collect();

        Ok(feeds)
    }

    pub async fn create_feed(&self, feed: &NewFeed) -> Result<String, String> {
        let response = self
            .post_form(
                "reader/api/0/subscription/quickadd",
                vec![("quickadd", feed.link.as_str())],
            )
            .await?;

        #[derive(Debug, Deserialize)]
        struct QuickAddResponse {
            #[serde(rename = "streamId")]
            stream_id: String,
            #[serde(rename = "numResults")]
            num_results: i32,
        }

        let quickadd_response: QuickAddResponse = serde_json::from_str(&response).map_err(|e| {
            log::error!(
                "Failed to parse quickadd response: {} - Response: {}",
                e,
                response
            );
            format!(
                "Failed to parse quickadd response: {} - Response: {}",
                e, response
            )
        })?;

        if quickadd_response.num_results == 0 {
            log::error!("Failed to add feed via quickadd");
            return Err("Failed to add feed via quickadd".to_string());
        }

        if let Some(folder) = &feed.folder {
            let folder_param = format!("user/-/label/{}", folder);
            let edit_params = vec![
                ("ac", "edit"),
                ("s", quickadd_response.stream_id.as_str()),
                ("a", folder_param.as_str()),
            ];

            let edit_response = self
                .post_form("reader/api/0/subscription/edit", edit_params)
                .await?;

            if edit_response != "OK" {
                log::error!("Failed to set folder: {}", edit_response);
                return Err(format!("Failed to set folder: {}", edit_response));
            }
        }

        Ok(quickadd_response.stream_id)
    }

    pub async fn update_feed(&self, feed: &Feed) -> Result<(), String> {
        let stream_id = Self::feed_stream_id(feed);
        let mut params = vec![("ac", "edit"), ("s", stream_id.as_str())];

        let category: String;
        if let Some(folder) = &feed.folder {
            category = format!("user/-/label/{}", folder);
            params.push(("a", category.as_str()));
        } else {
            params.push(("r", "user/-/label/"));
        }

        if !feed.title.is_empty() {
            params.push(("t", feed.title.as_str()));
        }

        let response = self
            .post_form("reader/api/0/subscription/edit", params)
            .await?;
        if response == "OK" {
            Ok(())
        } else {
            Err(format!("Failed to update feed: {}", response))
        }
    }

    /// Stream id the server gave the feed (`feed/<id>` on Miniflux), or `feed/<url>` as a fallback.
    fn feed_stream_id(feed: &Feed) -> String {
        match &feed.external_id {
            Some(id) if !id.is_empty() => id.clone(),
            _ => format!("feed/{}", feed.link),
        }
    }

    pub async fn delete_feed(&self, feed: &Feed) -> Result<(), String> {
        let stream_id = Self::feed_stream_id(feed);
        let params = vec![("ac", "unsubscribe"), ("s", stream_id.as_str())];

        let response = self
            .post_form("reader/api/0/subscription/edit", params)
            .await?;
        if response == "OK" {
            Ok(())
        } else {
            Err(format!("Failed to delete feed: {}", response))
        }
    }

    // ── Folder / tag management ───────────────────────────────────────────────

    pub async fn rename_tag(&self, old_tag: &str, new_tag: &str) -> Result<(), String> {
        let old_tag = if !old_tag.starts_with("user/-/label/") {
            format!("user/-/label/{}", old_tag)
        } else {
            old_tag.to_string()
        };

        let new_tag = if !new_tag.starts_with("user/-/label/") {
            format!("user/-/label/{}", new_tag)
        } else {
            new_tag.to_string()
        };

        let params = vec![("s", old_tag.as_str()), ("dest", new_tag.as_str())];
        let response = self.post_form("reader/api/0/rename-tag", params).await?;

        if response == "OK" {
            Ok(())
        } else {
            log::error!("Failed to rename tag: {}", response);
            Err(format!("Failed to rename tag: {}", response))
        }
    }

    pub async fn disable_tag(&self, folder_name: &str) -> Result<(), String> {
        let tag = if !folder_name.starts_with("user/-/label/") {
            format!("user/-/label/{}", folder_name)
        } else {
            folder_name.to_string()
        };

        let params = vec![("s", tag.as_str())];
        let response = self.post_form("reader/api/0/disable-tag", params).await?;

        if response == "OK" {
            Ok(())
        } else {
            log::error!("Failed to disable tag: {}", response);
            Err(format!("Failed to disable tag: {}", response))
        }
    }

    // ── Entry ID streams ──────────────────────────────────────────────────────

    /// Fetch IDs of unread items across all feeds for this account.
    /// `limit` caps how many we pull (default 25000 is sane for most users).
    pub async fn get_unread_ids(&self, limit: usize) -> Result<Vec<String>, String> {
        self.get_stream_ids(
            "user/-/state/com.google/reading-list",
            Some("user/-/state/com.google/read"),
            limit,
        )
        .await
    }

    /// Fetch IDs of starred items.
    pub async fn get_starred_ids(&self, limit: usize) -> Result<Vec<String>, String> {
        self.get_stream_ids("user/-/state/com.google/starred", None, limit)
            .await
    }

    async fn get_stream_ids(
        &self,
        stream: &str,
        exclude_stream: Option<&str>,
        limit: usize,
    ) -> Result<Vec<String>, String> {
        let limit_str = limit.to_string();
        let mut params = vec![("s", stream), ("n", limit_str.as_str()), ("output", "json")];

        if let Some(xt) = exclude_stream {
            params.push(("xt", xt));
        }

        let mut all_ids = Vec::new();
        let mut continuation: Option<String> = None;

        loop {
            let cont_str;
            let mut page_params = params.clone();
            if let Some(ref c) = continuation {
                cont_str = c.clone();
                page_params.push(("c", cont_str.as_str()));
            }

            let url = format!("{}/reader/api/0/stream/items/ids", self.server_url);
            let response = self
                .client
                .get(&url)
                .header(
                    "Authorization",
                    format!("GoogleLogin auth={}", self.auth_token),
                )
                .query(&page_params)
                .send()
                .await
                .map_err(|e| format!("API request failed: {}", e))?;

            if !response.status().is_success() {
                return Err(format!("Stream IDs request failed: {}", response.status()));
            }

            let body = response
                .text()
                .await
                .map_err(|e| format!("Failed to read response: {}", e))?;

            let parsed: serde_json::Value = serde_json::from_str(&body)
                .map_err(|e| format!("Failed to parse IDs response: {}", e))?;

            // itemRefs may be absent when there are 0 results
            if let Some(refs) = parsed.get("itemRefs").and_then(|v| v.as_array()) {
                for r in refs {
                    if let Some(id) = r.get("id").and_then(|v| v.as_str()) {
                        // Normalize to long form so IDs match what
                        // stream/items/contents returns and what we store.
                        all_ids.push(normalize_item_id(id));
                    }
                }
            }

            // Pagination
            continuation = parsed
                .get("continuation")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());

            if continuation.is_none() || all_ids.len() >= limit {
                break;
            }
        }

        Ok(all_ids)
    }

    // ── Entry contents ────────────────────────────────────────────────────────

    /// Fetch full item contents for a batch of GReader item IDs.
    /// GReader accepts multiple `i=` params in a single POST (up to ~250).
    pub async fn get_items_contents(&self, ids: &[String]) -> Result<Vec<GReaderItem>, String> {
        if ids.is_empty() {
            return Ok(vec![]);
        }

        let mut params: Vec<(&str, &str)> = ids.iter().map(|id| ("i", id.as_str())).collect();
        params.push(("output", "json"));

        let text = self
            .post_form("reader/api/0/stream/items/contents", params)
            .await
            .map_err(|e| format!("Items contents request failed: {}", e))?;

        let parsed: GReaderItemsResponse = serde_json::from_str(&text).map_err(|e| {
            format!(
                "Failed to parse items contents: {} — body: {}",
                e,
                &text[..text.len().min(300)]
            )
        })?;

        Ok(parsed.items)
    }

    // ── Read / starred state ──────────────────────────────────────────────────

    /// Mark items as read on the remote server.
    pub async fn mark_as_read(&self, ids: &[String]) -> Result<(), String> {
        self.edit_tag(ids, Some("user/-/state/com.google/read"), None)
            .await
    }

    /// Mark items as unread on the remote server.
    pub async fn mark_as_unread(&self, ids: &[String]) -> Result<(), String> {
        self.edit_tag(ids, None, Some("user/-/state/com.google/read"))
            .await
    }

    /// Mark items as starred (saved for later).
    pub async fn mark_as_starred(&self, ids: &[String]) -> Result<(), String> {
        self.edit_tag(ids, Some("user/-/state/com.google/starred"), None)
            .await
    }

    /// Remove starred tag from items.
    pub async fn mark_as_unstarred(&self, ids: &[String]) -> Result<(), String> {
        self.edit_tag(ids, None, Some("user/-/state/com.google/starred"))
            .await
    }

    /// Low-level edit-tag: add or remove a tag from a list of item IDs.
    /// Both `add` and `remove` are optional, but at least one should be Some.
    pub async fn edit_tag(
        &self,
        ids: &[String],
        add: Option<&str>,
        remove: Option<&str>,
    ) -> Result<(), String> {
        if ids.is_empty() {
            return Ok(());
        }

        let mut params: Vec<(&str, &str)> = ids.iter().map(|id| ("i", id.as_str())).collect();
        if let Some(a) = add {
            params.push(("a", a));
        }
        if let Some(r) = remove {
            params.push(("r", r));
        }

        self.post_form("reader/api/0/edit-tag", params)
            .await
            .map(|_| ())
            .map_err(|e| format!("edit-tag failed: {}", e))
    }
}

// ── Item ID normalization ─────────────────────────────────────────────────────

/// Convert any GReader item ID to the canonical long form:
/// `tag:google.com,2005:reader/item/XXXXXXXXXXXXXXXX` (16 hex digits).
///
/// `stream/items/ids` returns short signed-decimal form (e.g. `"344691561"`).
/// `stream/items/contents` returns the long form.
/// Both forms represent the same item; we normalise to long for storage.
pub fn normalize_item_id(id: &str) -> String {
    if id.starts_with("tag:google.com,2005:reader/item/") {
        return id.to_string();
    }
    // Short form: signed base-10 integer
    if let Ok(n) = id.parse::<i64>() {
        // Reinterpret the signed bits as unsigned for the hex representation
        let u = n as u64;
        return format!("tag:google.com,2005:reader/item/{:016x}", u);
    }
    // Unknown format — return as-is
    id.to_string()
}

// ── GReaderItem → NewEntry conversion ────────────────────────────────────────

/// Convert a GReader API item into a NewEntry, given the matching local feed_id.
pub fn greader_item_to_new_entry(item: &GReaderItem, feed_id: i32) -> NewEntry {
    let pub_date = item
        .published
        .and_then(|ts| chrono::DateTime::from_timestamp(ts, 0))
        .map(|dt| dt.naive_utc());

    let link = item
        .canonical
        .as_ref()
        .and_then(|v| v.first())
        .map(|l| l.href.clone())
        .or_else(|| {
            item.alternate
                .as_ref()
                .and_then(|v| v.first())
                .map(|l| l.href.clone())
        })
        .unwrap_or_default();

    let description =
        crate::core::common::remove_html_tags(item.summary.as_ref().map(|s| s.content.clone()));

    let content = item
        .content
        .as_ref()
        .map(|c| c.content.clone())
        .or_else(|| item.summary.as_ref().map(|s| s.content.clone()));

    // a new item is always not readed.
    let is_read = false;

    let is_starred = item
        .categories
        .as_ref()
        .map(|cats| cats.iter().any(|c| c.contains("/state/com.google/starred")))
        .unwrap_or(false);

    log::debug!(
        target: "chaski:sync",
        "Item {} categories: {:?} → read={} starred={}",
        item.id,
        item.categories,
        is_read,
        is_starred
    );

    let read = is_read as i32;
    let read_later = is_starred as i32;

    NewEntry {
        feed_id,
        title: crate::core::common::remove_html_tags(item.title.clone()),
        link,
        thumbnail: None,
        pub_date,
        description,
        content,
        read_later,
        read,
        hide: 0,
        author: item.author.clone(),
        external_id: Some(item.id.clone()),
        entry_type: String::from("entry"),
        media_content_url: None,
        media_content_type: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    /// Answers one request per response, and returns the requests
    fn serve(
        listener: TcpListener,
        responses: Vec<String>,
    ) -> std::thread::JoinHandle<Vec<String>> {
        std::thread::spawn(move || {
            responses
                .iter()
                .map(|response| {
                    let (mut stream, _) = listener.accept().unwrap();
                    let mut request = String::new();
                    let mut buf = [0; 4096];
                    while !request.contains("Passwd=") {
                        let n = stream.read(&mut buf).unwrap();
                        assert!(n > 0, "no password in {request}");
                        request.push_str(&String::from_utf8_lossy(&buf[..n]));
                    }
                    stream.write_all(response.as_bytes()).unwrap();
                    request
                })
                .collect()
        })
    }

    fn listen() -> (TcpListener, String) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        (listener, url)
    }

    fn redirect(status: u16, location: &str) -> String {
        format!("HTTP/1.1 {status} Redirect\r\nLocation: {location}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
    }

    const LOGGED_IN: &str =
        "HTTP/1.1 200 OK\r\nContent-Length: 9\r\nConnection: close\r\n\r\nAuth=abc\n";

    #[tokio::test]
    async fn login_sends_the_credentials_in_the_body() {
        let (listener, url) = listen();
        let server = serve(listener, vec![LOGGED_IN.to_string()]);

        let client = GReaderClient::login(&url, "me", "p&ss=1").await.unwrap();
        let requests = server.join().unwrap();

        assert_eq!(client.auth_token, "abc");
        assert!(requests[0].starts_with("POST /accounts/ClientLogin HTTP/1.1"));
        assert!(requests[0].ends_with("Email=me&Passwd=p%26ss%3D1"));
    }

    #[tokio::test]
    async fn login_is_sent_again_after_a_redirect_in_the_same_server() {
        for status in [301, 302, 303, 307, 308] {
            let (listener, url) = listen();
            let responses = vec![redirect(status, "/api/login"), LOGGED_IN.to_string()];
            let server = serve(listener, responses);

            let client = GReaderClient::login(&url, "me", "hunter2").await.unwrap();
            let requests = server.join().unwrap();

            assert_eq!(client.auth_token, "abc");
            assert!(requests[1].starts_with("POST /api/login HTTP/1.1"));
            assert!(requests[1].ends_with("Email=me&Passwd=hunter2"));
        }
    }

    #[tokio::test]
    async fn login_is_not_sent_to_another_server() {
        for host in ["localhost", "127.0.0.1"] {
            let (other, _) = listen();
            other.set_nonblocking(true).unwrap();
            let port = other.local_addr().unwrap().port();
            let (listener, url) = listen();
            let server = serve(
                listener,
                vec![redirect(307, &format!("http://{host}:{port}/"))],
            );

            let error = GReaderClient::login(&url, "me", "hunter2")
                .await
                .err()
                .unwrap();
            server.join().unwrap();

            assert!(error.contains("another address"), "{error}");
            assert!(!error.contains("hunter2"), "{error}");
            assert!(other.accept().is_err(), "{host} got a request");
        }
    }

    #[tokio::test]
    async fn failed_login_does_not_show_the_password() {
        let error = GReaderClient::login("http://127.0.0.1:1", "me", "hunter2")
            .await
            .err()
            .unwrap();

        assert!(!error.contains("hunter2"), "{error}");
    }

    // ── API calls against a mock server ──────────────────────────────────────

    /// Answers each request in order and returns the raw requests (lowercased headers
    /// are not guaranteed, so tests compare with `to_lowercase` where needed).
    fn mock(responses: Vec<String>) -> (String, std::thread::JoinHandle<Vec<String>>) {
        let (listener, url) = listen();
        let handle = std::thread::spawn(move || {
            responses
                .iter()
                .map(|response| {
                    let (mut stream, _) = listener.accept().unwrap();
                    let mut data: Vec<u8> = Vec::new();
                    let mut buf = [0; 4096];
                    loop {
                        let n = stream.read(&mut buf).unwrap();
                        assert!(n > 0, "connection closed early");
                        data.extend_from_slice(&buf[..n]);
                        let text = String::from_utf8_lossy(&data).to_string();
                        if let Some(pos) = text.find("\r\n\r\n") {
                            let length = text[..pos]
                                .to_lowercase()
                                .lines()
                                .find_map(|l| {
                                    l.strip_prefix("content-length:")
                                        .map(|v| v.trim().parse::<usize>().unwrap())
                                })
                                .unwrap_or(0);
                            if data.len() >= pos + 4 + length {
                                break;
                            }
                        }
                    }
                    stream.write_all(response.as_bytes()).unwrap();
                    String::from_utf8_lossy(&data).to_string()
                })
                .collect()
        });
        (url, handle)
    }

    fn ok(body: &str) -> String {
        format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        )
    }

    fn not_found() -> String {
        "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_string()
    }

    #[tokio::test]
    async fn post_sends_the_token_from_the_token_endpoint() {
        let (url, server) = mock(vec![ok("posttoken\n"), ok("OK")]);
        let client = GReaderClient::new(url, "authtok".to_string()).unwrap();

        client
            .mark_as_read(&["1".to_string(), "2".to_string()])
            .await
            .unwrap();
        let requests = server.join().unwrap();

        assert!(requests[0].starts_with("GET /reader/api/0/token "));
        assert!(requests[1].starts_with("POST /reader/api/0/edit-tag "));
        assert!(requests[1]
            .to_lowercase()
            .contains("authorization: googlelogin auth=authtok"));
        let body = requests[1].split("\r\n\r\n").nth(1).unwrap();
        assert_eq!(
            body,
            "i=1&i=2&a=user%2F-%2Fstate%2Fcom.google%2Fread&T=posttoken"
        );
    }

    #[tokio::test]
    async fn post_token_falls_back_to_the_auth_token() {
        let (url, server) = mock(vec![not_found(), ok("OK")]);
        let client = GReaderClient::new(url, "authtok".to_string()).unwrap();

        client.mark_as_unread(&["1".to_string()]).await.unwrap();
        let requests = server.join().unwrap();

        let body = requests[1].split("\r\n\r\n").nth(1).unwrap();
        assert_eq!(body, "i=1&r=user%2F-%2Fstate%2Fcom.google%2Fread&T=authtok");
    }

    #[tokio::test]
    async fn post_token_is_requested_only_once() {
        let (url, server) = mock(vec![ok("t"), ok("OK"), ok("OK")]);
        let client = GReaderClient::new(url, "authtok".to_string()).unwrap();

        client.mark_as_starred(&["1".to_string()]).await.unwrap();
        client.mark_as_unstarred(&["1".to_string()]).await.unwrap();
        let requests = server.join().unwrap();

        assert_eq!(requests.len(), 3);
        assert!(requests[2].starts_with("POST /reader/api/0/edit-tag "));
        assert!(requests[2].contains("r=user%2F-%2Fstate%2Fcom.google%2Fstarred"));
    }

    #[tokio::test]
    async fn edit_tag_without_ids_does_not_call_the_server() {
        let client =
            GReaderClient::new("http://127.0.0.1:1".to_string(), "authtok".to_string()).unwrap();

        client.mark_as_read(&[]).await.unwrap();
    }

    #[tokio::test]
    async fn edit_tag_reports_the_server_error() {
        let (url, server) = mock(vec![
            ok("t"),
            "HTTP/1.1 400 Bad Request\r\nContent-Length: 3\r\nConnection: close\r\n\r\nbad"
                .to_string(),
        ]);
        let client = GReaderClient::new(url, "authtok".to_string()).unwrap();

        let error = client.mark_as_read(&["1".to_string()]).await.unwrap_err();
        server.join().unwrap();

        assert!(error.contains("400") && error.contains("bad"), "{error}");
    }

    #[tokio::test]
    async fn get_feeds_parses_subscriptions() {
        let body = r#"{"subscriptions":[{"id":"feed/42","title":"Blog","categories":[{"id":"user/-/label/News","label":"News"}],"url":"https://example.com/rss","htmlUrl":"https://example.com","iconUrl":"https://example.com/i.png"}]}"#;
        let (url, server) = mock(vec![ok(body)]);
        let client = GReaderClient::new(url, "authtok".to_string()).unwrap();

        let feeds = client.get_feeds().await.unwrap();
        let requests = server.join().unwrap();

        assert!(requests[0].starts_with("GET /reader/api/0/subscription/list?output=json "));
        assert_eq!(feeds.len(), 1);
        assert_eq!(feeds[0].title, "Blog");
        assert_eq!(feeds[0].link, "https://example.com/rss");
        assert_eq!(feeds[0].folder.as_deref(), Some("News"));
        assert_eq!(feeds[0].external_id.as_deref(), Some("feed/42"));
    }

    #[tokio::test]
    async fn create_feed_posts_quickadd_and_sets_the_folder() {
        let (url, server) = mock(vec![
            ok("t"),
            ok(r#"{"numResults":1,"streamId":"feed/7"}"#),
            ok("OK"),
        ]);
        let client = GReaderClient::new(url, "authtok".to_string()).unwrap();

        let id = client
            .create_feed(&NewFeed {
                folder: Some("News".to_string()),
                ..NewFeed::fixture()
            })
            .await
            .unwrap();
        let requests = server.join().unwrap();

        assert_eq!(id, "feed/7");
        assert!(requests[1].starts_with("POST /reader/api/0/subscription/quickadd "));
        assert!(requests[1].ends_with("quickadd=https%3A%2F%2Fexample.com%2Frss&T=t"));
        assert!(requests[2].starts_with("POST /reader/api/0/subscription/edit "));
        assert!(requests[2].ends_with("ac=edit&s=feed%2F7&a=user%2F-%2Flabel%2FNews&T=t"));
    }

    #[tokio::test]
    async fn create_feed_fails_when_nothing_was_added() {
        let (url, server) = mock(vec![ok("t"), ok(r#"{"numResults":0,"streamId":""}"#)]);
        let client = GReaderClient::new(url, "authtok".to_string()).unwrap();

        let result = client.create_feed(&NewFeed::fixture()).await;
        server.join().unwrap();

        assert!(result.is_err());
    }

    #[tokio::test]
    async fn delete_feed_uses_the_stored_stream_id() {
        let (url, server) = mock(vec![ok("t"), ok("OK")]);
        let client = GReaderClient::new(url, "authtok".to_string()).unwrap();

        client
            .delete_feed(&Feed {
                external_id: Some("feed/42".to_string()),
                ..Feed::fixture()
            })
            .await
            .unwrap();
        let requests = server.join().unwrap();

        assert!(requests[1].starts_with("POST /reader/api/0/subscription/edit "));
        assert!(requests[1].ends_with("ac=unsubscribe&s=feed%2F42&T=t"));
    }

    #[tokio::test]
    async fn delete_feed_falls_back_to_the_url() {
        let (url, server) = mock(vec![ok("t"), ok("OK")]);
        let client = GReaderClient::new(url, "authtok".to_string()).unwrap();

        client.delete_feed(&Feed::fixture()).await.unwrap();
        let requests = server.join().unwrap();

        assert!(requests[1].contains("s=feed%2Fhttps%3A%2F%2Fexample.com%2Frss"));
    }

    #[tokio::test]
    async fn update_feed_sets_title_and_folder() {
        let (url, server) = mock(vec![ok("t"), ok("OK")]);
        let client = GReaderClient::new(url, "authtok".to_string()).unwrap();

        client
            .update_feed(&Feed {
                external_id: Some("feed/42".to_string()),
                folder: Some("News".to_string()),
                ..Feed::fixture()
            })
            .await
            .unwrap();
        let requests = server.join().unwrap();

        assert!(
            requests[1].ends_with("ac=edit&s=feed%2F42&a=user%2F-%2Flabel%2FNews&t=My+feed&T=t")
        );
    }

    #[tokio::test]
    async fn update_feed_without_folder_removes_the_label() {
        let (url, server) = mock(vec![ok("t"), ok("OK")]);
        let client = GReaderClient::new(url, "authtok".to_string()).unwrap();

        client
            .update_feed(&Feed {
                external_id: Some("feed/42".to_string()),
                ..Feed::fixture()
            })
            .await
            .unwrap();
        let requests = server.join().unwrap();

        assert!(requests[1].contains("r=user%2F-%2Flabel%2F&"));
    }

    #[tokio::test]
    async fn rename_and_disable_tag_post_the_full_label() {
        let (url, server) = mock(vec![ok("t"), ok("OK"), ok("OK")]);
        let client = GReaderClient::new(url, "authtok".to_string()).unwrap();

        client.rename_tag("Old", "New").await.unwrap();
        client.disable_tag("user/-/label/Old").await.unwrap();
        let requests = server.join().unwrap();

        assert!(requests[1].starts_with("POST /reader/api/0/rename-tag "));
        assert!(requests[1].ends_with("s=user%2F-%2Flabel%2FOld&dest=user%2F-%2Flabel%2FNew&T=t"));
        assert!(requests[2].starts_with("POST /reader/api/0/disable-tag "));
        assert!(requests[2].ends_with("s=user%2F-%2Flabel%2FOld&T=t"));
    }

    #[tokio::test]
    async fn unread_ids_are_normalized_and_exclude_read_items() {
        let (url, server) = mock(vec![ok(r#"{"itemRefs":[{"id":"1"},{"id":"-1"}]}"#)]);
        let client = GReaderClient::new(url, "authtok".to_string()).unwrap();

        let ids = client.get_unread_ids(100).await.unwrap();
        let requests = server.join().unwrap();

        assert_eq!(
            ids,
            vec![
                "tag:google.com,2005:reader/item/0000000000000001",
                "tag:google.com,2005:reader/item/ffffffffffffffff",
            ]
        );
        assert!(requests[0].contains("xt=user%2F-%2Fstate%2Fcom.google%2Fread"));
    }

    #[tokio::test]
    async fn unread_ids_are_empty_without_item_refs() {
        let (url, server) = mock(vec![ok("{}")]);
        let client = GReaderClient::new(url, "authtok".to_string()).unwrap();

        assert!(client.get_unread_ids(100).await.unwrap().is_empty());
        server.join().unwrap();
    }

    #[tokio::test]
    async fn items_contents_posts_the_ids_with_the_token() {
        let body = r#"{"items":[{"id":"tag:google.com,2005:reader/item/0000000000000001","title":"Hi","published":1700000000,"canonical":[{"href":"https://example.com/a"}],"summary":{"content":"<p>text</p>"},"categories":["user/-/state/com.google/starred"]}]}"#;
        let (url, server) = mock(vec![ok("t"), ok(body)]);
        let client = GReaderClient::new(url, "authtok".to_string()).unwrap();

        let items = client
            .get_items_contents(&["1".to_string(), "2".to_string()])
            .await
            .unwrap();
        let requests = server.join().unwrap();

        assert!(requests[1].starts_with("POST /reader/api/0/stream/items/contents "));
        assert!(requests[1].ends_with("i=1&i=2&output=json&T=t"));
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].title.as_deref(), Some("Hi"));
    }

    #[tokio::test]
    async fn items_contents_error_includes_the_status() {
        let (url, server) = mock(vec![
            ok("t"),
            "HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                .to_string(),
        ]);
        let client = GReaderClient::new(url, "authtok".to_string()).unwrap();

        let error = client
            .get_items_contents(&["1".to_string()])
            .await
            .unwrap_err();
        server.join().unwrap();

        assert!(
            error.contains("Items contents request failed") && error.contains("401"),
            "{error}"
        );
    }

    #[tokio::test]
    async fn items_contents_without_ids_does_not_call_the_server() {
        let client =
            GReaderClient::new("http://127.0.0.1:1".to_string(), "authtok".to_string()).unwrap();

        assert!(client.get_items_contents(&[]).await.unwrap().is_empty());
    }

    // ── Pure helpers ─────────────────────────────────────────────────────────

    #[test]
    fn new_rejects_empty_values() {
        assert!(GReaderClient::new(String::new(), "t".to_string()).is_err());
        assert!(GReaderClient::new("http://x".to_string(), String::new()).is_err());
    }

    #[test]
    fn normalize_item_id_handles_every_form() {
        let long = "tag:google.com,2005:reader/item/00000000000000ff";
        assert_eq!(normalize_item_id(long), long);
        assert_eq!(normalize_item_id("255"), long);
        assert_eq!(
            normalize_item_id("-1"),
            "tag:google.com,2005:reader/item/ffffffffffffffff"
        );
        assert_eq!(normalize_item_id("weird"), "weird");
    }

    #[test]
    fn item_is_converted_to_an_entry() {
        let item: GReaderItem = serde_json::from_str(
            r#"{"id":"tag:google.com,2005:reader/item/1","title":"Hi","published":1700000000,"canonical":[{"href":"https://example.com/a"}],"summary":{"content":"<p>text</p>"},"author":"Ann","categories":["user/-/state/com.google/starred"]}"#,
        )
        .unwrap();

        let entry = greader_item_to_new_entry(&item, 5);

        assert_eq!(entry.feed_id, 5);
        assert_eq!(entry.link, "https://example.com/a");
        assert_eq!(entry.read, 0);
        assert_eq!(entry.read_later, 1);
        assert_eq!(entry.author.as_deref(), Some("Ann"));
        assert_eq!(entry.content.as_deref(), Some("<p>text</p>"));
        assert_eq!(
            entry.external_id.as_deref(),
            Some("tag:google.com,2005:reader/item/1")
        );
        assert!(entry.pub_date.is_some());
    }

    #[test]
    fn item_link_falls_back_to_alternate() {
        let item: GReaderItem =
            serde_json::from_str(r#"{"id":"1","alternate":[{"href":"https://example.com/alt"}]}"#)
                .unwrap();

        let entry = greader_item_to_new_entry(&item, 1);

        assert_eq!(entry.link, "https://example.com/alt");
        assert_eq!(entry.read_later, 0);
    }
}
