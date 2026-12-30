use folio_rs::service;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

pub struct Tokens {
    pub add: String,
    pub list: String,
}

impl Tokens {
    pub fn new(add: String, list: String) -> Result<Self, &'static str> {
        if add.is_empty() {
            return Err("ADD_TOKEN is missing");
        }
        if list.is_empty() {
            return Err("LIST_TOKEN is missing");
        }
        Ok(Self { add, list })
    }
}

pub fn constant_time_eq(provided: &str, expected: &str) -> bool {
    let provided = provided.as_bytes();
    let expected = expected.as_bytes();
    let mut difference = provided.len() ^ expected.len();
    for (index, expected_byte) in expected.iter().enumerate() {
        let provided_byte = provided.get(index).copied().unwrap_or(0);
        difference |= usize::from(provided_byte ^ expected_byte);
    }
    difference == 0
}

#[derive(Debug, Default)]
pub struct AddForm {
    pub token: Option<String>,
    pub source_url: Option<String>,
    pub title: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReadingListEntry {
    pub url: String,
    pub title: String,
    #[serde(rename = "savedAt")]
    pub saved_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredEntry {
    pub id: String,
    pub entry: ReadingListEntry,
}

#[derive(Debug, PartialEq, Eq)]
pub struct HtmlPage {
    pub status: u16,
    pub body: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderedArticle {
    pub bytes: Vec<u8>,
    pub file_name: String,
    pub title: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ReadingListResponse {
    Html(HtmlPage),
    Redirect { status: u16, location: String },
    Epub(RenderedArticle),
}

impl ReadingListResponse {
    pub fn cache_control(&self) -> &'static str {
        "no-store"
    }
}

#[worker::async_trait::async_trait(?Send)]
pub trait ReadingListStore {
    async fn list(&self) -> Result<Vec<StoredEntry>, String>;
    async fn get(&self, id: &str) -> Result<Option<StoredEntry>, String>;
    async fn put(&self, id: &str, entry: &ReadingListEntry, ttl_secs: u64) -> Result<(), String>;
    async fn delete(&self, id: &str) -> Result<(), String>;
}

#[worker::async_trait::async_trait(?Send)]
pub trait ArticleRenderer {
    async fn render(&self, url: &str) -> Result<RenderedArticle, String>;
}

pub const ENTRY_TTL_SECS: u64 = 30 * 24 * 60 * 60;
pub const ENTRY_CAP: usize = 50;
const MAX_SOURCE_URL_BYTES: usize = 2_048;
const MAX_TITLE_BYTES: usize = 1_000;

const STYLE: &str = "html{background:#fff;color:#000;font-family:sans-serif;}body{display:block;margin:0 auto;padding:16px;max-width:44rem;}h1{font-size:1.5rem;}ul{display:block;margin:0;padding:0;list-style:none;}li{display:block;margin:0 0 24px;padding:0;border-bottom:1px solid #000;}.title{display:block;min-height:44px;padding:12px 0;color:#000;text-decoration:underline;font-weight:bold;line-height:1.3;word-wrap:break-word;overflow-wrap:break-word;}small{display:block;color:#000;font-size:0.9rem;}.delete{display:block;min-height:44px;padding:12px 0;color:#000;text-decoration:underline;}label{display:block;margin:16px 0 4px;}input{display:block;box-sizing:border-box;width:100%;min-height:44px;font-size:1rem;}button{display:block;min-width:44px;min-height:44px;margin-top:16px;font-size:1rem;}a{color:#000;}";

pub fn display_title(raw_url: &str, title: Option<&str>) -> Result<String, folio_rs::Error> {
    let title = title.unwrap_or_default().trim();
    if !title.is_empty() {
        return Ok(title.to_string());
    }
    let url = service::require_public_http_url(raw_url)?;
    let host = url.host_str().unwrap_or_default();
    let path = url.path();
    if path == "/" {
        Ok(host.to_string())
    } else {
        Ok(format!("{host}{path}"))
    }
}

pub fn epub_file_name(file_name: &str, kepub: bool) -> String {
    if !kepub {
        return file_name.to_string();
    }
    match file_name.strip_suffix(".epub") {
        Some(stem) => format!("{stem}.kepub.epub"),
        None => format!("{file_name}.kepub.epub"),
    }
}

pub fn handle_add_form(tokens: &Tokens, token: Option<&str>) -> ReadingListResponse {
    if !token.is_some_and(|token| constant_time_eq(token, &tokens.add)) {
        return forbidden();
    }
    let token = escape_html(&tokens.add);
    let body = format!(
        "<h1>Save an article</h1><form method=\"post\" action=\"/add\"><input type=\"hidden\" name=\"token\" value=\"{token}\"><label for=\"sourceUrl\">Article URL</label><input id=\"sourceUrl\" type=\"url\" name=\"sourceUrl\" required><label for=\"title\">Title (optional)</label><input id=\"title\" type=\"text\" name=\"title\"><button type=\"submit\">Save article</button></form>"
    );
    html(html_page(200, "Save an article", &body))
}

pub async fn handle_add<S: ReadingListStore + ?Sized>(
    store: &S,
    tokens: &Tokens,
    form: AddForm,
    new_id: String,
    saved_at: String,
) -> ReadingListResponse {
    if !form
        .token
        .as_deref()
        .is_some_and(|token| constant_time_eq(token, &tokens.add))
    {
        return forbidden();
    }
    let source_url = match form.source_url.as_deref().map(str::trim) {
        Some(url) if !url.is_empty() => url,
        _ => return add_error(400, "Enter an article URL.", tokens),
    };
    if source_url.len() > MAX_SOURCE_URL_BYTES {
        return add_error(400, "The article URL must be at most 2,048 bytes.", tokens);
    }
    let url = match service::require_public_http_url(source_url) {
        Ok(url) => url,
        Err(_) => {
            return add_error(
                400,
                "The article URL must be a public http or https address.",
                tokens,
            )
        }
    };
    let normalized_url = url.to_string();
    if normalized_url.len() > MAX_SOURCE_URL_BYTES {
        return add_error(
            400,
            "The article URL must be at most 2,048 bytes after normalization.",
            tokens,
        );
    }
    let title = match display_title(&normalized_url, form.title.as_deref()) {
        Ok(title) => title,
        Err(_) => {
            return add_error(
                400,
                "The article URL must be a public http or https address.",
                tokens,
            )
        }
    };
    if title.len() > MAX_TITLE_BYTES {
        return add_error(
            400,
            "The title must be at most 1,000 bytes. Enter a shorter custom title or use a shorter URL.",
            tokens,
        );
    }
    let mut entries = match store.list().await {
        Ok(entries) => entries,
        Err(_) => {
            return add_error(
                502,
                "The reading list could not be updated. Try again.",
                tokens,
            )
        }
    };
    let id = entries
        .iter()
        .find(|stored| stored.entry.url == normalized_url)
        .map(|stored| stored.id.clone())
        .unwrap_or(new_id);
    let entry = ReadingListEntry {
        url: normalized_url,
        title: title.clone(),
        saved_at,
    };
    if store.put(&id, &entry, ENTRY_TTL_SECS).await.is_err() {
        return add_error(
            502,
            "The reading list could not be updated. Try again.",
            tokens,
        );
    }
    let mut evicted: Vec<String> = entries
        .iter()
        .filter(|stored| stored.entry.url == entry.url && stored.id != id)
        .map(|stored| stored.id.clone())
        .collect();
    entries.retain(|stored| stored.entry.url != entry.url);
    entries.push(StoredEntry {
        id: id.clone(),
        entry: entry.clone(),
    });
    sort_entries(&mut entries);
    evicted.extend(
        entries
            .iter()
            .skip(ENTRY_CAP)
            .map(|stored| stored.id.clone()),
    );
    evicted.sort();
    evicted.dedup();
    for evicted_id in evicted {
        if store.delete(&evicted_id).await.is_err() {
            return add_error(
                502,
                "The reading list could not be updated. Try again.",
                tokens,
            );
        }
    }
    let save_url = escape_html(&capability_url("/add", &tokens.add, None, None));
    let title = escape_html(&title);
    let body = format!(
        "<h1>Article saved</h1><p>Saved <strong>{title}</strong>.</p><p><a href=\"{save_url}\">Save another</a></p>"
    );
    html(html_page(200, "Article saved", &body))
}

pub async fn handle_list<S: ReadingListStore + ?Sized>(
    store: &S,
    tokens: &Tokens,
    token: Option<&str>,
) -> ReadingListResponse {
    if !token.is_some_and(|token| constant_time_eq(token, &tokens.list)) {
        return forbidden();
    }
    let mut entries = match store.list().await {
        Ok(entries) => entries,
        Err(_) => {
            return list_error(
                502,
                "Could not load reading list",
                "The reading list could not be loaded. Try again.",
                tokens,
            )
        }
    };
    prepare_list_entries(&mut entries);
    if entries.is_empty() {
        return html(html_page(
            200,
            "Reading list",
            "<h1>Reading list</h1><p>No saved articles</p>",
        ));
    }
    let mut items = String::new();
    for stored in entries {
        let title = escape_html(&stored.entry.title);
        let host = worker::Url::parse(&stored.entry.url)
            .ok()
            .and_then(|url| url.host_str().map(str::to_string))
            .unwrap_or_else(|| "Unknown host".to_string());
        let host = escape_html(&host);
        let read_url = escape_html(&capability_url(
            "/read",
            &tokens.list,
            Some(&stored.id),
            Some(true),
        ));
        let delete_url = escape_html(&capability_url(
            "/delete",
            &tokens.list,
            Some(&stored.id),
            None,
        ));
        let delete_label = escape_html(&format!("Delete {}", stored.entry.title));
        items.push_str(&format!(
            "<li><a class=\"title\" href=\"{read_url}\">{title}</a><small>{host}</small><a class=\"delete\" href=\"{delete_url}\" aria-label=\"{delete_label}\">Delete</a></li>"
        ));
    }
    html(html_page(
        200,
        "Reading list",
        &format!("<h1>Reading list</h1><ul>{items}</ul>"),
    ))
}

pub async fn handle_delete<S: ReadingListStore + ?Sized>(
    store: &S,
    tokens: &Tokens,
    token: Option<&str>,
    id: Option<&str>,
) -> ReadingListResponse {
    if !token.is_some_and(|token| constant_time_eq(token, &tokens.list)) {
        return forbidden();
    }
    let id = match id.filter(|id| !id.is_empty()) {
        Some(id) => id,
        None => {
            return list_error(
                400,
                "Could not delete article",
                "The entry id is missing.",
                tokens,
            )
        }
    };
    if store.delete(id).await.is_err() {
        return list_error(
            502,
            "Could not delete article",
            "The entry could not be deleted. Try again.",
            tokens,
        );
    }
    ReadingListResponse::Redirect {
        status: 303,
        location: capability_url("/list", &tokens.list, None, None),
    }
}

pub async fn handle_read<S: ReadingListStore + ?Sized, R: ArticleRenderer + ?Sized>(
    store: &S,
    renderer: &R,
    tokens: &Tokens,
    token: Option<&str>,
    id: Option<&str>,
    kepub: Option<&str>,
) -> ReadingListResponse {
    if !token.is_some_and(|token| constant_time_eq(token, &tokens.list)) {
        return forbidden();
    }
    let id = match id.filter(|id| !id.is_empty()) {
        Some(id) => id,
        None => {
            return list_error(
                400,
                "Could not read article",
                "The entry id is missing.",
                tokens,
            )
        }
    };
    let kepub = match kepub {
        None | Some("0") => false,
        Some("1") => true,
        Some(_) => {
            return list_error(
                400,
                "Could not read article",
                "The kepub flag must be 0 or 1.",
                tokens,
            )
        }
    };
    let stored = match store.get(id).await {
        Ok(Some(stored)) => stored,
        Ok(None) => {
            return list_error(
                410,
                "Entry expired",
                "This entry has expired. Save it again from your phone.",
                tokens,
            )
        }
        Err(_) => {
            return list_error(
                502,
                "Could not read article",
                "The reading list could not be loaded. Try again.",
                tokens,
            )
        }
    };
    let url = match service::require_public_http_url(&stored.entry.url) {
        Ok(url) => url.to_string(),
        Err(_) => {
            return list_error(
                400,
                "Could not read article",
                "The saved article URL is not valid. Save it again from your phone.",
                tokens,
            )
        }
    };
    let mut rendered =
        match renderer.render(&url).await {
            Ok(rendered) => rendered,
            Err(_) => return list_error(
                502,
                "Could not read article",
                "The article could not be fetched. Save it again from your phone and try again.",
                tokens,
            ),
        };
    rendered.file_name = epub_file_name(&rendered.file_name, kepub);
    ReadingListResponse::Epub(rendered)
}

fn sort_entries(entries: &mut [StoredEntry]) {
    entries.sort_by(|left, right| {
        right
            .entry
            .saved_at
            .cmp(&left.entry.saved_at)
            .then_with(|| left.id.cmp(&right.id))
    });
}

fn prepare_list_entries(entries: &mut Vec<StoredEntry>) {
    sort_entries(entries);
    let mut urls = HashSet::new();
    entries.retain(|stored| urls.insert(stored.entry.url.clone()));
    entries.truncate(ENTRY_CAP);
}

fn capability_url(path: &str, token: &str, id: Option<&str>, kepub: Option<bool>) -> String {
    let mut url = worker::Url::parse(&format!("https://folio.invalid{path}"))
        .expect("the capability URL base is valid");
    {
        let mut query = url.query_pairs_mut();
        query.append_pair("token", token);
        if let Some(id) = id {
            query.append_pair("id", id);
        }
        if let Some(kepub) = kepub {
            query.append_pair("kepub", if kepub { "1" } else { "0" });
        }
    }
    let absolute = url.to_string();
    absolute
        .strip_prefix("https://folio.invalid")
        .unwrap_or(&absolute)
        .to_string()
}

fn escape_html(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for character in value.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#39;"),
            _ => escaped.push(character),
        }
    }
    escaped
}

fn html_page(status: u16, title: &str, body: &str) -> HtmlPage {
    let title = escape_html(title);
    HtmlPage {
        status,
        body: format!(
            "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><title>{title}</title><style>{STYLE}</style></head><body>{body}</body></html>"
        ),
    }
}

fn html(page: HtmlPage) -> ReadingListResponse {
    ReadingListResponse::Html(page)
}

pub fn service_error(status: u16, message: &str) -> ReadingListResponse {
    error_page(status, "Reading list unavailable", message, None)
}

pub fn bad_request(message: &str) -> ReadingListResponse {
    error_page(400, "Bad request", message, None)
}

fn forbidden() -> ReadingListResponse {
    html(html_page(
        403,
        "Access denied",
        "<h1>Access denied</h1><p>Access denied.</p>",
    ))
}

fn list_error(status: u16, title: &str, message: &str, tokens: &Tokens) -> ReadingListResponse {
    error_page(
        status,
        title,
        message,
        Some((
            &capability_url("/list", &tokens.list, None, None),
            "Back to list",
        )),
    )
}

fn add_error(status: u16, message: &str, tokens: &Tokens) -> ReadingListResponse {
    error_page(
        status,
        "Could not save article",
        message,
        Some((
            &capability_url("/add", &tokens.add, None, None),
            "Back to add form",
        )),
    )
}

fn error_page(
    status: u16,
    title: &str,
    message: &str,
    recovery: Option<(&str, &str)>,
) -> ReadingListResponse {
    let title = escape_html(title);
    let message = escape_html(message);
    let recovery = recovery
        .map(|(url, label)| {
            format!(
                "<p><a href=\"{}\">{}</a></p>",
                escape_html(url),
                escape_html(label)
            )
        })
        .unwrap_or_default();
    html(html_page(
        status,
        &title,
        &format!("<h1>{title}</h1><p>{message}</p>{recovery}"),
    ))
}

#[cfg(test)]
mod tests {
    use super::{
        bad_request, constant_time_eq, display_title, epub_file_name, escape_html, handle_add,
        handle_add_form, handle_delete, handle_list, handle_read, service_error, AddForm,
        ArticleRenderer, ReadingListEntry, ReadingListResponse, ReadingListStore, RenderedArticle,
        StoredEntry, Tokens, ENTRY_TTL_SECS,
    };
    use std::collections::HashMap;
    use std::future::Future;
    use std::sync::Mutex;
    use std::task::{Context, Poll, Waker};

    fn block_on<F: Future>(future: F) -> F::Output {
        let mut context = Context::from_waker(Waker::noop());
        let mut future = std::pin::pin!(future);
        loop {
            match future.as_mut().poll(&mut context) {
                Poll::Ready(output) => return output,
                Poll::Pending => std::thread::yield_now(),
            }
        }
    }

    #[derive(Default)]
    struct MemoryStore {
        entries: Mutex<Vec<StoredEntry>>,
        ttls: Mutex<HashMap<String, u64>>,
        calls: Mutex<usize>,
    }

    impl MemoryStore {
        fn touch(&self) {
            *self.calls.lock().unwrap() += 1;
        }

        fn seed(&self, entry: StoredEntry) {
            self.entries.lock().unwrap().push(entry);
        }

        fn call_count(&self) -> usize {
            *self.calls.lock().unwrap()
        }
    }

    #[worker::async_trait::async_trait(?Send)]
    impl ReadingListStore for MemoryStore {
        async fn list(&self) -> Result<Vec<StoredEntry>, String> {
            self.touch();
            Ok(self.entries.lock().unwrap().clone())
        }

        async fn get(&self, id: &str) -> Result<Option<StoredEntry>, String> {
            self.touch();
            Ok(self
                .entries
                .lock()
                .unwrap()
                .iter()
                .find(|entry| entry.id == id)
                .cloned())
        }

        async fn put(
            &self,
            id: &str,
            entry: &ReadingListEntry,
            ttl_secs: u64,
        ) -> Result<(), String> {
            self.touch();
            let mut entries = self.entries.lock().unwrap();
            entries.retain(|stored| stored.id != id);
            entries.push(StoredEntry {
                id: id.to_string(),
                entry: entry.clone(),
            });
            self.ttls.lock().unwrap().insert(id.to_string(), ttl_secs);
            Ok(())
        }

        async fn delete(&self, id: &str) -> Result<(), String> {
            self.touch();
            self.entries.lock().unwrap().retain(|entry| entry.id != id);
            self.ttls.lock().unwrap().remove(id);
            Ok(())
        }
    }

    struct MemoryRenderer {
        fail: bool,
        requests: Mutex<Vec<String>>,
    }

    impl MemoryRenderer {
        fn success() -> Self {
            Self {
                fail: false,
                requests: Mutex::new(Vec::new()),
            }
        }

        fn failure() -> Self {
            Self {
                fail: true,
                requests: Mutex::new(Vec::new()),
            }
        }

        fn request_count(&self) -> usize {
            self.requests.lock().unwrap().len()
        }
    }

    #[worker::async_trait::async_trait(?Send)]
    impl ArticleRenderer for MemoryRenderer {
        async fn render(&self, url: &str) -> Result<RenderedArticle, String> {
            self.requests.lock().unwrap().push(url.to_string());
            if self.fail {
                return Err("render failed".to_string());
            }
            Ok(RenderedArticle {
                bytes: vec![1, 2, 3],
                file_name: "article-title.epub".to_string(),
                title: "Article title".to_string(),
            })
        }
    }

    fn tokens() -> Tokens {
        Tokens::new("add-secret".to_string(), "list-secret".to_string()).unwrap()
    }

    fn form(url: &str) -> AddForm {
        AddForm {
            token: Some("add-secret".to_string()),
            source_url: Some(url.to_string()),
            title: None,
        }
    }

    fn stored(id: &str, url: &str, title: &str, saved_at: &str) -> StoredEntry {
        StoredEntry {
            id: id.to_string(),
            entry: ReadingListEntry {
                url: url.to_string(),
                title: title.to_string(),
                saved_at: saved_at.to_string(),
            },
        }
    }

    fn html(response: ReadingListResponse) -> super::HtmlPage {
        match response {
            ReadingListResponse::Html(page) => page,
            _ => panic!("expected an HTML response"),
        }
    }

    fn redirect(response: ReadingListResponse) -> (u16, String) {
        match response {
            ReadingListResponse::Redirect { status, location } => (status, location),
            _ => panic!("expected a redirect response"),
        }
    }

    fn epub(response: ReadingListResponse) -> RenderedArticle {
        match response {
            ReadingListResponse::Epub(rendered) => rendered,
            _ => panic!("expected an EPUB response"),
        }
    }

    #[test]
    fn constant_time_compare_accepts_equal_tokens() {
        assert!(constant_time_eq("same-token", "same-token"));
    }

    #[test]
    fn constant_time_compare_rejects_unequal_tokens() {
        assert!(!constant_time_eq("first-token", "other-token"));
    }

    #[test]
    fn constant_time_compare_rejects_different_lengths() {
        assert!(!constant_time_eq("short", "much-longer-token"));
        assert!(!constant_time_eq("much-longer-token", "short"));
    }

    #[test]
    fn tokens_require_both_secrets() {
        assert!(Tokens::new("add".to_string(), "list".to_string()).is_ok());
        assert!(Tokens::new(String::new(), "list".to_string()).is_err());
        assert!(Tokens::new("add".to_string(), String::new()).is_err());
    }

    #[test]
    fn display_title_uses_host_and_path_when_title_is_empty() {
        assert_eq!(
            display_title("https://example.com/story", None).unwrap(),
            "example.com/story"
        );
        assert_eq!(
            display_title("https://example.com", Some("")).unwrap(),
            "example.com"
        );
        assert_eq!(
            display_title("https://example.com/story", Some("  Custom title  ")).unwrap(),
            "Custom title"
        );
    }

    #[test]
    fn entry_json_round_trip_uses_the_planned_fields() {
        let entry = ReadingListEntry {
            url: "https://example.com/story".to_string(),
            title: "Story".to_string(),
            saved_at: "2026-01-02T03:04:05Z".to_string(),
        };
        let value = serde_json::to_value(&entry).unwrap();
        assert_eq!(
            value,
            serde_json::json!({
                "url": "https://example.com/story",
                "title": "Story",
                "savedAt": "2026-01-02T03:04:05Z"
            })
        );
        assert_eq!(
            serde_json::from_value::<ReadingListEntry>(value).unwrap(),
            entry
        );
    }

    #[test]
    fn malformed_add_requests_get_an_html_400_without_secrets() {
        let page = html(bad_request("The form body could not be read."));
        assert_eq!(page.status, 400);
        assert!(page.body.contains("The form body could not be read."));
        assert!(!page.body.contains("add-secret"));
        assert!(!page.body.contains("list-secret"));
    }

    #[test]
    fn add_form_has_the_planned_fields_and_protects_the_hidden_token() {
        let page = html(handle_add_form(&tokens(), Some("add-secret")));
        assert_eq!(page.status, 200);
        assert!(page.body.contains("method=\"post\""));
        assert!(page.body.contains("name=\"sourceUrl\""));
        assert!(page.body.contains("name=\"title\""));
        assert!(page.body.contains("type=\"hidden\""));
        assert!(page.body.contains("value=\"add-secret\""));
        assert!(!page.body.contains("list-secret"));
        assert!(!page.body.contains("<script"));

        let denied = html(handle_add_form(&tokens(), Some("wrong")));
        assert_eq!(denied.status, 403);
        assert!(!denied.body.contains("add-secret"));
        assert!(!denied.body.contains("list-secret"));
    }

    #[test]
    fn add_rejects_a_bad_token_before_using_the_store() {
        let store = MemoryStore::default();
        let mut form = form("https://example.com/story");
        form.token = Some("wrong".to_string());
        let page = html(block_on(handle_add(
            &store,
            &tokens(),
            form,
            "new-id".to_string(),
            "2026-02-01T00:00:00Z".to_string(),
        )));
        assert_eq!(page.status, 403);
        assert_eq!(store.call_count(), 0);
        assert!(!page.body.contains("add-secret"));
        assert!(!page.body.contains("list-secret"));
    }

    #[test]
    fn add_rejects_a_non_public_url_before_using_the_store() {
        let store = MemoryStore::default();
        let page = html(block_on(handle_add(
            &store,
            &tokens(),
            form("http://127.0.0.1/private"),
            "new-id".to_string(),
            "2026-02-01T00:00:00Z".to_string(),
        )));
        assert_eq!(page.status, 400);
        assert_eq!(store.call_count(), 0);
    }

    #[test]
    fn add_requires_a_source_url() {
        let store = MemoryStore::default();
        let mut form = form("https://example.com/story");
        form.source_url = None;
        let page = html(block_on(handle_add(
            &store,
            &tokens(),
            form,
            "new-id".to_string(),
            "2026-02-01T00:00:00Z".to_string(),
        )));
        assert_eq!(page.status, 400);
        assert_eq!(store.call_count(), 0);
    }

    #[test]
    fn add_saves_json_with_a_thirty_day_ttl_and_escapes_the_confirmation() {
        let store = MemoryStore::default();
        let mut form = form("https://example.com/story");
        form.title = Some("A <title>".to_string());
        let page = html(block_on(handle_add(
            &store,
            &tokens(),
            form,
            "new-id".to_string(),
            "2026-02-01T00:00:00Z".to_string(),
        )));
        assert_eq!(page.status, 200);
        assert!(page.body.contains("A &lt;title&gt;"));
        assert!(page.body.contains("Save another"));
        assert!(!page.body.contains("A <title>"));
        let entries = store.entries.lock().unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].id, "new-id");
        assert_eq!(entries[0].entry.title, "A <title>");
        assert_eq!(entries[0].entry.saved_at, "2026-02-01T00:00:00Z");
        assert_eq!(ENTRY_TTL_SECS, 30 * 24 * 60 * 60);
        assert_eq!(
            store.ttls.lock().unwrap().get("new-id"),
            Some(&ENTRY_TTL_SECS)
        );
    }

    #[test]
    fn add_replaces_a_duplicate_url_instead_of_adding_a_row() {
        let store = MemoryStore::default();
        store.seed(stored(
            "original-id",
            "https://example.com/story",
            "Old title",
            "2026-01-01T00:00:00Z",
        ));
        let mut form = form("https://example.com/story");
        form.title = Some("New title".to_string());
        let page = html(block_on(handle_add(
            &store,
            &tokens(),
            form,
            "replacement-id".to_string(),
            "2026-02-01T00:00:00Z".to_string(),
        )));
        assert_eq!(page.status, 200);
        let entries = store.entries.lock().unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].id, "original-id");
        assert_eq!(entries[0].entry.title, "New title");
        assert_eq!(entries[0].entry.saved_at, "2026-02-01T00:00:00Z");
    }

    #[test]
    fn add_evicts_the_oldest_entry_above_the_cap() {
        let store = MemoryStore::default();
        for index in 0..50 {
            store.seed(stored(
                &format!("id-{index}"),
                &format!("https://example.com/{index}"),
                &format!("Story {index}"),
                &format!("2026-01-01T00:00:{index:02}Z"),
            ));
        }
        let page = html(block_on(handle_add(
            &store,
            &tokens(),
            form("https://example.com/new"),
            "new-id".to_string(),
            "2026-02-01T00:00:00Z".to_string(),
        )));
        assert_eq!(page.status, 200);
        let entries = store.entries.lock().unwrap();
        assert_eq!(entries.len(), 50);
        assert!(!entries.iter().any(|entry| entry.id == "id-0"));
        assert!(entries.iter().any(|entry| entry.id == "new-id"));
    }

    #[test]
    fn html_escaping_covers_text_and_attribute_delimiters() {
        assert_eq!(escape_html("&<>\"'"), "&amp;&lt;&gt;&quot;&#39;");
    }

    #[test]
    fn list_shows_an_empty_state() {
        let store = MemoryStore::default();
        let page = html(block_on(handle_list(
            &store,
            &tokens(),
            Some("list-secret"),
        )));
        assert_eq!(page.status, 200);
        assert!(page.body.contains("No saved articles"));
    }

    #[test]
    fn list_sorts_newest_first_and_escapes_titles_and_links() {
        let store = MemoryStore::default();
        store.seed(stored(
            "old-id",
            "https://example.com/old",
            "Old story",
            "2026-01-01T00:00:00Z",
        ));
        store.seed(stored(
            "new-id",
            "https://example.com/new",
            "<script>alert(\"x\")</script> & More",
            "2026-02-01T00:00:00Z",
        ));
        let page = html(block_on(handle_list(
            &store,
            &tokens(),
            Some("list-secret"),
        )));
        assert_eq!(page.status, 200);
        let escaped = "&lt;script&gt;alert(&quot;x&quot;)&lt;/script&gt; &amp; More";
        assert!(page.body.contains(escaped));
        assert!(!page.body.contains("<script>alert"));
        assert!(page.body.find(escaped).unwrap() < page.body.find("Old story").unwrap());
        assert!(page.body.contains("<ul>"));
        assert!(page.body.contains("<li>"));
        assert!(page.body.contains("<small>example.com</small>"));
        assert!(page
            .body
            .contains("/read?token=list-secret&amp;id=new-id&amp;kepub=1"));
        assert!(page
            .body
            .contains("/delete?token=list-secret&amp;id=new-id"));
        assert!(page
            .body
            .contains(&format!("aria-label=\"Delete {escaped}\"")));
        assert!(page.body.contains("min-height:44px"));
        assert!(!page.body.contains("display:flex"));
        assert!(!page.body.contains("display:grid"));
    }

    #[test]
    fn list_rejects_a_bad_token_before_using_the_store() {
        let store = MemoryStore::default();
        let page = html(block_on(handle_list(&store, &tokens(), Some("wrong"))));
        assert_eq!(page.status, 403);
        assert_eq!(store.call_count(), 0);
        assert!(!page.body.contains("add-secret"));
        assert!(!page.body.contains("list-secret"));
    }

    #[test]
    fn list_places_a_resaved_url_before_older_entries() {
        let store = MemoryStore::default();
        store.seed(stored(
            "original-id",
            "https://example.com/story",
            "Old title",
            "2026-01-01T00:00:00Z",
        ));
        store.seed(stored(
            "other-id",
            "https://example.com/other",
            "Other story",
            "2026-01-15T00:00:00Z",
        ));
        let mut form = form("https://example.com/story");
        form.title = Some("New title".to_string());
        block_on(handle_add(
            &store,
            &tokens(),
            form,
            "replacement-id".to_string(),
            "2026-02-01T00:00:00Z".to_string(),
        ));
        let page = html(block_on(handle_list(
            &store,
            &tokens(),
            Some("list-secret"),
        )));
        assert!(page.body.find("New title").unwrap() < page.body.find("Other story").unwrap());
    }

    #[test]
    fn delete_removes_the_entry_and_redirects_to_the_list() {
        let store = MemoryStore::default();
        store.seed(stored(
            "entry-id",
            "https://example.com/story",
            "Story",
            "2026-01-01T00:00:00Z",
        ));
        let (status, location) = redirect(block_on(handle_delete(
            &store,
            &tokens(),
            Some("list-secret"),
            Some("entry-id"),
        )));
        assert_eq!(status, 303);
        assert_eq!(location, "/list?token=list-secret");
        assert!(store.entries.lock().unwrap().is_empty());
    }

    #[test]
    fn delete_rejects_a_bad_token_without_touching_the_entry() {
        let store = MemoryStore::default();
        store.seed(stored(
            "entry-id",
            "https://example.com/story",
            "Story",
            "2026-01-01T00:00:00Z",
        ));
        let page = html(block_on(handle_delete(
            &store,
            &tokens(),
            Some("wrong"),
            Some("entry-id"),
        )));
        assert_eq!(page.status, 403);
        assert_eq!(store.call_count(), 0);
        assert_eq!(store.entries.lock().unwrap().len(), 1);
        assert!(!page.body.contains("add-secret"));
        assert!(!page.body.contains("list-secret"));
    }

    #[test]
    fn delete_requires_an_entry_id() {
        let store = MemoryStore::default();
        let page = html(block_on(handle_delete(
            &store,
            &tokens(),
            Some("list-secret"),
            None,
        )));
        assert_eq!(page.status, 400);
        assert_eq!(store.call_count(), 0);
        assert!(page.body.contains("Back to list"));
    }

    #[test]
    fn kepub_file_name_selection_preserves_the_epub_stem() {
        assert_eq!(epub_file_name("story.epub", false), "story.epub");
        assert_eq!(epub_file_name("story.epub", true), "story.kepub.epub");
    }

    #[test]
    fn read_returns_410_for_a_missing_or_expired_entry() {
        let store = MemoryStore::default();
        let renderer = MemoryRenderer::success();
        let page = html(block_on(handle_read(
            &store,
            &renderer,
            &tokens(),
            Some("list-secret"),
            Some("missing-id"),
            Some("0"),
        )));
        assert_eq!(page.status, 410);
        assert!(page
            .body
            .contains("This entry has expired. Save it again from your phone."));
        assert!(page.body.contains("Back to list"));
        assert_eq!(renderer.request_count(), 0);
    }

    #[test]
    fn read_returns_a_kepub_download_through_the_renderer() {
        let store = MemoryStore::default();
        store.seed(stored(
            "entry-id",
            "https://example.com/story",
            "Story",
            "2026-01-01T00:00:00Z",
        ));
        let renderer = MemoryRenderer::success();
        let rendered = epub(block_on(handle_read(
            &store,
            &renderer,
            &tokens(),
            Some("list-secret"),
            Some("entry-id"),
            Some("1"),
        )));
        assert_eq!(rendered.file_name, "article-title.kepub.epub");
        assert_eq!(rendered.bytes, vec![1, 2, 3]);
        assert_eq!(rendered.title, "Article title");
        assert_eq!(
            renderer.requests.lock().unwrap().as_slice(),
            ["https://example.com/story"]
        );
    }

    #[test]
    fn read_revalidates_the_stored_url_before_rendering() {
        let store = MemoryStore::default();
        store.seed(stored(
            "entry-id",
            "http://127.0.0.1/private",
            "Private",
            "2026-01-01T00:00:00Z",
        ));
        let renderer = MemoryRenderer::success();
        let page = html(block_on(handle_read(
            &store,
            &renderer,
            &tokens(),
            Some("list-secret"),
            Some("entry-id"),
            Some("0"),
        )));
        assert_eq!(page.status, 400);
        assert!(page.body.contains("Save it again"));
        assert_eq!(renderer.request_count(), 0);
    }

    #[test]
    fn read_rejects_a_bad_token_before_using_the_store_or_renderer() {
        let store = MemoryStore::default();
        let renderer = MemoryRenderer::success();
        let page = html(block_on(handle_read(
            &store,
            &renderer,
            &tokens(),
            Some("wrong"),
            Some("entry-id"),
            Some("1"),
        )));
        assert_eq!(page.status, 403);
        assert_eq!(store.call_count(), 0);
        assert_eq!(renderer.request_count(), 0);
        assert!(!page.body.contains("add-secret"));
        assert!(!page.body.contains("list-secret"));
    }

    #[test]
    fn read_rejects_an_invalid_kepub_flag_before_using_the_store() {
        let store = MemoryStore::default();
        let renderer = MemoryRenderer::success();
        let page = html(block_on(handle_read(
            &store,
            &renderer,
            &tokens(),
            Some("list-secret"),
            Some("entry-id"),
            Some("yes"),
        )));
        assert_eq!(page.status, 400);
        assert_eq!(store.call_count(), 0);
        assert_eq!(renderer.request_count(), 0);
    }

    #[test]
    fn read_requires_an_entry_id() {
        let store = MemoryStore::default();
        let renderer = MemoryRenderer::success();
        let page = html(block_on(handle_read(
            &store,
            &renderer,
            &tokens(),
            Some("list-secret"),
            None,
            Some("0"),
        )));
        assert_eq!(page.status, 400);
        assert_eq!(store.call_count(), 0);
        assert_eq!(renderer.request_count(), 0);
    }

    #[test]
    fn read_maps_render_failures_to_a_recoverable_502() {
        let store = MemoryStore::default();
        store.seed(stored(
            "entry-id",
            "https://example.com/story",
            "Story",
            "2026-01-01T00:00:00Z",
        ));
        let renderer = MemoryRenderer::failure();
        let page = html(block_on(handle_read(
            &store,
            &renderer,
            &tokens(),
            Some("list-secret"),
            Some("entry-id"),
            Some("0"),
        )));
        assert_eq!(page.status, 502);
        assert!(page.body.contains("The article could not be fetched."));
        assert!(page.body.contains("Save it again"));
        assert!(page.body.contains("Back to list"));
        assert_eq!(renderer.request_count(), 1);
    }

    #[test]
    fn list_deduplicates_and_caps_store_results() {
        let store = MemoryStore::default();
        for index in 0..51 {
            store.seed(stored(
                &format!("id-{index}"),
                &format!("https://example.com/{index}"),
                &format!("Story {index}"),
                &format!("2026-01-01T00:00:{index:02}Z"),
            ));
        }
        store.seed(stored(
            "duplicate-new",
            "https://example.com/10",
            "Newest duplicate",
            "2026-02-01T00:00:00Z",
        ));
        let page = html(block_on(handle_list(
            &store,
            &tokens(),
            Some("list-secret"),
        )));
        assert_eq!(page.status, 200);
        assert_eq!(page.body.matches("<li>").count(), 50);
        assert!(page.body.contains("id=duplicate-new"));
        assert!(!page.body.contains("id=id-10"));
        assert!(!page.body.contains("id=id-0"));
    }

    #[test]
    fn every_reading_list_response_prohibits_caching() {
        let responses = [
            ReadingListResponse::Html(super::HtmlPage {
                status: 200,
                body: String::new(),
            }),
            ReadingListResponse::Redirect {
                status: 303,
                location: "/list".to_string(),
            },
            ReadingListResponse::Epub(RenderedArticle {
                bytes: Vec::new(),
                file_name: String::new(),
                title: String::new(),
            }),
        ];
        for response in responses {
            assert_eq!(response.cache_control(), "no-store");
        }
    }

    #[test]
    fn add_rejects_a_source_url_over_2048_bytes_before_using_the_store() {
        let store = MemoryStore::default();
        let url = format!("https://example.com/{}", "a".repeat(2_048));
        let mut form = form(&url);
        form.title = Some("Story".to_string());
        let page = html(block_on(handle_add(
            &store,
            &tokens(),
            form,
            "new-id".to_string(),
            "2026-02-01T00:00:00Z".to_string(),
        )));
        assert_eq!(page.status, 400);
        assert!(page.body.contains("2,048 bytes"));
        assert_eq!(store.call_count(), 0);
    }

    #[test]
    fn add_rejects_a_utf8_title_over_1000_bytes_before_using_the_store() {
        let store = MemoryStore::default();
        let mut form = form("https://example.com/story");
        form.title = Some("é".repeat(501));
        let page = html(block_on(handle_add(
            &store,
            &tokens(),
            form,
            "new-id".to_string(),
            "2026-02-01T00:00:00Z".to_string(),
        )));
        assert_eq!(page.status, 400);
        assert!(page.body.contains("1,000 bytes"));
        assert_eq!(store.call_count(), 0);
    }

    #[test]
    fn add_rejects_an_overlong_derived_title_before_using_the_store() {
        let store = MemoryStore::default();
        let url = format!("https://example.com/{}", "a".repeat(1_100));
        let page = html(block_on(handle_add(
            &store,
            &tokens(),
            form(&url),
            "new-id".to_string(),
            "2026-02-01T00:00:00Z".to_string(),
        )));
        assert_eq!(page.status, 400);
        assert!(page.body.contains("1,000 bytes"));
        assert!(page.body.contains("custom title"));
        assert_eq!(store.call_count(), 0);
    }

    #[test]
    fn add_rejects_a_normalized_source_url_over_2048_bytes() {
        let store = MemoryStore::default();
        let url = format!("https://example.com/{}", "é".repeat(600));
        assert!(url.len() <= 2_048);
        let mut form = form(&url);
        form.title = Some("Story".to_string());
        let page = html(block_on(handle_add(
            &store,
            &tokens(),
            form,
            "new-id".to_string(),
            "2026-02-01T00:00:00Z".to_string(),
        )));
        assert_eq!(page.status, 400);
        assert!(page.body.contains("2,048 bytes"));
        assert_eq!(store.call_count(), 0);
    }

    #[test]
    fn add_accepts_source_url_and_utf8_title_at_the_byte_limits() {
        let store = MemoryStore::default();
        let prefix = "https://example.com/";
        let url = format!("{prefix}{}", "a".repeat(2_048 - prefix.len()));
        assert_eq!(url.len(), 2_048);
        let mut form = form(&url);
        form.title = Some("é".repeat(500));
        assert_eq!(form.title.as_ref().unwrap().len(), 1_000);
        let page = html(block_on(handle_add(
            &store,
            &tokens(),
            form,
            "new-id".to_string(),
            "2026-02-01T00:00:00Z".to_string(),
        )));
        assert_eq!(page.status, 200);
        assert_eq!(store.entries.lock().unwrap().len(), 1);
    }

    #[test]
    fn service_errors_are_html_and_do_not_contain_secrets() {
        for (status, message) in [
            (500, "The reading list is not configured."),
            (429, "Too many requests. Try again later."),
            (
                500,
                "The reading list rate limit is unavailable. Try again.",
            ),
        ] {
            let page = html(service_error(status, message));
            assert_eq!(page.status, status);
            assert!(page.body.contains(message));
            assert!(!page.body.contains("add-secret"));
            assert!(!page.body.contains("list-secret"));
        }
    }
}
