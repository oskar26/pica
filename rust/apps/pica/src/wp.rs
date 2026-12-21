//! WordPress REST client for Pica.
//!
//! Credentials live in this struct's memory for the session only. They are
//! never written to disk, a URL, a query string or a log line. The HTTP layer
//! is thin; everything that can be checked without a server is a pure
//! function so the unit tests cover it.

use crate::article::{Article, ImageCredit, Source, StatusOption};
use base64::Engine;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WpErrorKind {
    Network,
    InsecureUrl,
    InvalidUrl,
    BadRequest,
    Unauthorized,
    Forbidden,
    NotFound,
    Conflict,
    Server,
    NotSupported,
    Parse,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WpError {
    pub kind: WpErrorKind,
    pub status: Option<u16>,
    pub wp_code: Option<String>,
    pub message: String,
}

impl WpError {
    pub fn new(kind: WpErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            status: None,
            wp_code: None,
            message: message.into(),
        }
    }

    /// Short message for the UI. Never includes credentials.
    pub fn user_message(&self, english: bool) -> String {
        match self.kind {
            WpErrorKind::Network => if english {
                "No connection to the website".into()
            } else {
                "Keine Verbindung zur Website".into()
            },
            WpErrorKind::InsecureUrl => if english {
                "Only https addresses are allowed (http only for localhost)".into()
            } else {
                "Nur https-Adressen sind erlaubt (http nur für localhost)".into()
            },
            WpErrorKind::InvalidUrl => if english {
                "That is not a valid address".into()
            } else {
                "Das ist keine gültige Adresse".into()
            },
            WpErrorKind::Unauthorized => if english {
                "Login rejected. Check username and application password.".into()
            } else {
                "Anmeldung abgelehnt. Benutzername und Anwendungspasswort prüfen.".into()
            },
            WpErrorKind::Forbidden => if english {
                format!("Not allowed: {}", self.message)
            } else {
                format!("Nicht erlaubt: {}", self.message)
            },
            WpErrorKind::NotFound => if english {
                "Not found on this website".into()
            } else {
                "Auf dieser Website nicht gefunden".into()
            },
            WpErrorKind::Conflict => if english {
                "Changed on the website".into()
            } else {
                "Auf der Website geändert".into()
            },
            WpErrorKind::Server => if english {
                "The website reported a server error".into()
            } else {
                "Die Website meldet einen Serverfehler".into()
            },
            WpErrorKind::NotSupported => if english {
                format!("Not supported: {}", self.message)
            } else {
                format!("Nicht unterstützt: {}", self.message)
            },
            WpErrorKind::BadRequest | WpErrorKind::Parse => if english {
                format!("Unexpected answer: {}", self.message)
            } else {
                format!("Unerwartete Antwort: {}", self.message)
            },
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct SiteInfo {
    pub site_url: String,
    pub name: String,
    pub description: String,
    pub home_url: String,
    pub site_icon_url: Option<String>,
    pub application_passwords: bool,
    pub namespaces: Vec<String>,
}

#[derive(Clone, Debug, Default)]
pub struct UserInfo {
    pub id: i64,
    pub username: String,
    pub name: String,
    pub roles: Vec<String>,
    pub capabilities: BTreeMap<String, bool>,
}

impl UserInfo {
    pub fn can(&self, capability: &str) -> bool {
        self.capabilities.get(capability).copied().unwrap_or(false)
    }

    pub fn can_upload_files(&self) -> bool {
        self.can("upload_files")
    }

    pub fn can_edit_posts(&self) -> bool {
        self.can("edit_posts")
    }

    pub fn can_publish_posts(&self) -> bool {
        self.can("publish_posts")
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Term {
    pub id: i64,
    pub name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MediaItem {
    pub id: i64,
    pub url: String,
    pub alt: String,
    pub caption: String,
    pub title: String,
    pub width: i64,
    pub height: i64,
    pub mime: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Revision {
    pub id: i64,
    pub modified: String,
    pub title: String,
    pub content: String,
    pub excerpt: String,
    pub author: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Note {
    pub id: i64,
    pub parent: i64,
    pub author: String,
    pub text: String,
    pub resolved: bool,
    pub date: String,
}

#[derive(Clone, Debug, Default)]
pub struct PostSummary {
    pub id: i64,
    pub title: String,
    pub status: String,
    pub modified: String,
    pub author: i64,
    pub pending_upload: bool,
    pub online_changed: bool,
}

/// Normalize user input to the site root. https everywhere; http only for
/// loopback addresses, so the local WordPress test bed still works.
pub fn normalize_site_url(input: &str) -> Result<String, WpError> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(WpError::new(WpErrorKind::InvalidUrl, "empty address"));
    }
    let with_scheme = if trimmed.contains("://") {
        trimmed.to_string()
    } else {
        format!("https://{trimmed}")
    };
    let url = url::Url::parse(&with_scheme)
        .map_err(|e| WpError::new(WpErrorKind::InvalidUrl, e.to_string()))?;
    let scheme = url.scheme();
    let host = url.host_str().unwrap_or("");
    let loopback = matches!(host, "localhost" | "127.0.0.1" | "::1" | "[::1]");
    if scheme != "https" && !(scheme == "http" && loopback) {
        return Err(WpError::new(
            WpErrorKind::InsecureUrl,
            "unencrypted address",
        ));
    }
    if host.is_empty() {
        return Err(WpError::new(WpErrorKind::InvalidUrl, "missing host"));
    }
    let mut path = url.path().trim_end_matches('/').to_string();
    if let Some(stripped) = path.strip_suffix("/wp-json") {
        path = stripped.to_string();
    }
    let mut out = format!("{scheme}://{host}");
    if let Some(port) = url.port() {
        out.push_str(&format!(":{port}"));
    }
    out.push_str(&path);
    Ok(out)
}

pub fn basic_auth_header(username: &str, password: &str) -> String {
    let raw = format!("{username}:{password}");
    format!(
        "Basic {}",
        base64::engine::general_purpose::STANDARD.encode(raw.as_bytes())
    )
}

fn json_str<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value.get(key).and_then(Value::as_str)
}

fn title_text(value: &Value) -> String {
    match value.get("title") {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Object(o)) => o
            .get("raw")
            .and_then(Value::as_str)
            .or_else(|| o.get("rendered").and_then(Value::as_str))
            .unwrap_or("")
            .to_string(),
        _ => String::new(),
    }
}

fn field_text(value: &Value, key: &str) -> String {
    match value.get(key) {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Object(o)) => o
            .get("raw")
            .and_then(Value::as_str)
            .or_else(|| o.get("rendered").and_then(Value::as_str))
            .unwrap_or("")
            .to_string(),
        _ => String::new(),
    }
}

fn id_list(value: &Value, key: &str) -> Vec<i64> {
    value
        .get(key)
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|v| v.as_i64().or_else(|| v.as_str().and_then(|s| s.parse().ok())))
                .collect()
        })
        .unwrap_or_default()
}

pub fn parse_site_info(site_url: &str, value: &Value) -> SiteInfo {
    let namespaces: Vec<String> = value
        .get("namespaces")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    let authentication = value.get("authentication");
    let application_passwords = authentication
        .and_then(|a| a.get("application-passwords"))
        .map(|ap| ap.get("endpoints").map(|e| !e.is_null()).unwrap_or(true))
        .unwrap_or(false)
        || namespaces.iter().any(|n| n == "wp/v2");
    let site_icon_url = value
        .pointer("/site_icon_url")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or_else(|| {
            value
                .get("site_logo")
                .and_then(Value::as_object)
                .and_then(|logo| logo.get("url").and_then(Value::as_str))
                .filter(|s| !s.is_empty())
                .map(str::to_string)
        });
    SiteInfo {
        site_url: site_url.to_string(),
        name: json_str(value, "name").unwrap_or("").to_string(),
        description: json_str(value, "description").unwrap_or("").to_string(),
        home_url: json_str(value, "url").unwrap_or(site_url).to_string(),
        site_icon_url,
        application_passwords,
        namespaces,
    }
}

pub fn parse_user(value: &Value) -> UserInfo {
    let mut capabilities = BTreeMap::new();
    if let Some(caps) = value.pointer("/capabilities").and_then(Value::as_object) {
        for (key, val) in caps {
            capabilities.insert(key.clone(), val.as_bool().unwrap_or(false));
        }
    }
    let roles = value
        .get("roles")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    UserInfo {
        id: value.get("id").and_then(Value::as_i64).unwrap_or(0),
        username: json_str(value, "username").unwrap_or("").to_string(),
        name: json_str(value, "name").unwrap_or("").to_string(),
        roles,
        capabilities,
    }
}

fn id_list_flexible(value: &Value) -> Vec<i64> {
    let items: Vec<&Value> = match value {
        Value::Array(list) => list.iter().collect(),
        other => vec![other],
    };
    items
        .into_iter()
        .filter_map(|v| {
            v.as_i64()
                .or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()))
        })
        .collect()
}

fn parse_sources(meta_value: &Value) -> Vec<Source> {
    let parsed = match meta_value {
        Value::String(text) if !text.trim().is_empty() => {
            serde_json::from_str::<Value>(text).ok().unwrap_or(Value::Null)
        }
        other => other.clone(),
    };
    let Value::Array(items) = parsed else { return Vec::new(); };
    items
        .iter()
        .enumerate()
        .filter_map(|(index, item)| match item {
            Value::String(text) => Some(Source {
                id: format!("s{}", index + 1),
                title: crate::blocks::plain_text(text),
                ..Source::default()
            }),
            Value::Object(obj) => Some(Source {
                id: obj
                    .get("id")
                    .and_then(Value::as_str)
                    .map(str::to_string)
                    .unwrap_or_else(|| format!("s{}", index + 1)),
                title: crate::blocks::plain_text(
                    obj.get("content")
                        .or_else(|| obj.get("title"))
                        .or_else(|| obj.get("name"))
                        .and_then(Value::as_str)
                        .unwrap_or(""),
                ),
                who: obj.get("who").and_then(Value::as_str).unwrap_or("").to_string(),
                link: obj
                    .get("link")
                    .or_else(|| obj.get("url"))
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
                retrieved: obj
                    .get("retrieved")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
            }),
            _ => None,
        })
        .collect()
}

pub fn sources_to_meta(sources: &[Source]) -> String {
    let array: Vec<Value> = sources
        .iter()
        .map(|s| {
            json!({
                "id": s.id,
                "content": s.title,
                "who": s.who,
                "retrieved": s.retrieved,
                "link": s.link,
            })
        })
        .collect();
    Value::Array(array).to_string()
}

fn credit_from_meta(value: &Value) -> ImageCredit {
    ImageCredit {
        caption: value.get("caption").and_then(Value::as_str).unwrap_or("").to_string(),
        alt: value.get("alt").and_then(Value::as_str).unwrap_or("").to_string(),
        creator: value.get("creator").and_then(Value::as_str).unwrap_or("").to_string(),
        origin: value.get("origin").and_then(Value::as_str).unwrap_or("").to_string(),
        license: value.get("license").and_then(Value::as_str).unwrap_or("").to_string(),
        link: value.get("link").and_then(Value::as_str).unwrap_or("").to_string(),
    }
}

fn credit_to_json(credit: &ImageCredit) -> Value {
    json!({
        "caption": credit.caption,
        "alt": credit.alt,
        "creator": credit.creator,
        "origin": credit.origin,
        "license": credit.license,
        "link": credit.link,
    })
}

pub fn parse_post(value: &Value) -> Article {
    let mut article = Article {
        remote_id: value.get("id").and_then(Value::as_i64).unwrap_or(0),
        title: title_text(value),
        status: json_str(value, "status").unwrap_or("draft").to_string(),
        content: field_text(value, "content"),
        excerpt: field_text(value, "excerpt"),
        author_ids: value
            .get("author")
            .and_then(Value::as_i64)
            .map(|id| vec![id])
            .unwrap_or_default(),
        category_ids: id_list(value, "categories"),
        tag_ids: id_list(value, "tags"),
        featured_media_id: value.get("featured_media").and_then(Value::as_i64).unwrap_or(0),
        last_remote_modified: json_str(value, "modified_gmt").unwrap_or("").to_string(),
        link: json_str(value, "link").unwrap_or("").to_string(),
        ..Article::default()
    };
    if let Some(meta) = value.get("meta").and_then(Value::as_object) {
        if let Some(footnotes) = meta.get("footnotes") {
            article.sources = parse_sources(footnotes);
        }
        if let Some(credit) = meta.get("pica_featured_credit") {
            article.featured_image_credit = credit_from_meta(credit);
        }
        if let Some(alt) = meta.get("pica_featured_alt").and_then(Value::as_str) {
            article.featured_image_alt = alt.to_string();
        }
        if let Some(series) = meta.get("series") {
            article.series_ids = id_list_flexible(series);
        }
        if let Some(ppma) = meta.get("ppma_author") {
            article.ppma_authors = id_list_flexible(ppma);
        }
    }
    if let Some(series) = value.get("series") {
        article.series_ids = id_list_flexible(series);
    }
    article.show_source_list = article.content.contains("<!-- wp:footnotes");
    article
}

pub fn parse_post_summary(value: &Value) -> PostSummary {
    PostSummary {
        id: value.get("id").and_then(Value::as_i64).unwrap_or(0),
        title: crate::blocks::plain_text(&title_text(value)),
        status: json_str(value, "status").unwrap_or("draft").to_string(),
        modified: json_str(value, "modified_gmt").unwrap_or("").to_string(),
        author: value.get("author").and_then(Value::as_i64).unwrap_or(0),
        pending_upload: false,
        online_changed: false,
    }
}

pub fn parse_media(value: &Value) -> MediaItem {
    MediaItem {
        id: value.get("id").and_then(Value::as_i64).unwrap_or(0),
        url: value
            .pointer("/source_url")
            .and_then(Value::as_str)
            .or_else(|| value.pointer("/guid/rendered").and_then(Value::as_str))
            .unwrap_or("")
            .to_string(),
        alt: value
            .pointer("/alt_text")
            .and_then(Value::as_str)
            .or_else(|| value.pointer("/meta/alt").and_then(Value::as_str))
            .unwrap_or("")
            .to_string(),
        caption: value
            .pointer("/caption/raw")
            .and_then(Value::as_str)
            .or_else(|| value.pointer("/caption/rendered").and_then(Value::as_str))
            .unwrap_or("")
            .to_string(),
        title: value
            .pointer("/title/raw")
            .and_then(Value::as_str)
            .or_else(|| value.pointer("/title/rendered").and_then(Value::as_str))
            .unwrap_or("")
            .to_string(),
        width: value.pointer("/media_details/width").and_then(Value::as_i64).unwrap_or(0),
        height: value.pointer("/media_details/height").and_then(Value::as_i64).unwrap_or(0),
        mime: value.get("mime_type").and_then(Value::as_str).unwrap_or("").to_string(),
    }
}

pub fn parse_revision(value: &Value) -> Revision {
    let prune = |key: &str| -> String {
        value
            .pointer(&format!("/{key}/raw"))
            .and_then(Value::as_str)
            .or_else(|| value.pointer(&format!("/{key}/rendered")).and_then(Value::as_str))
            .unwrap_or("")
            .to_string()
    };
    Revision {
        id: value.get("id").and_then(Value::as_i64).unwrap_or(0),
        modified: json_str(value, "modified_gmt").unwrap_or("").to_string(),
        title: title_text(value),
        content: prune("content"),
        excerpt: prune("excerpt"),
        author: value.get("author").and_then(Value::as_i64).unwrap_or(0),
    }
}

pub fn parse_note(value: &Value) -> Note {
    let text = value
        .pointer("/content/rendered")
        .and_then(Value::as_str)
        .or_else(|| value.pointer("/content/raw").and_then(Value::as_str))
        .unwrap_or("")
        .to_string();
    let resolved = value
        .pointer("/meta/_wp_note_status")
        .and_then(Value::as_str)
        .is_some_and(|s| s.eq_ignore_ascii_case("resolved"));
    Note {
        id: value.get("id").and_then(Value::as_i64).unwrap_or(0),
        parent: value.get("parent").and_then(Value::as_i64).unwrap_or(0),
        author: value
            .get("author_name")
            .and_then(Value::as_str)
            .map(str::to_string)
            .unwrap_or_else(|| {
                value
                    .get("author")
                    .and_then(Value::as_i64)
                    .map(|a| format!("Redaktion #{a}"))
                    .unwrap_or_default()
            }),
        text: crate::blocks::plain_text(&text).trim().to_string(),
        resolved,
        date: json_str(value, "date_gmt").unwrap_or("").to_string(),
    }
}

pub fn parse_terms(value: &Value) -> Vec<Term> {
    value
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    let id = item.get("id").and_then(Value::as_i64)?;
                    let name = json_str(item, "name").unwrap_or("").to_string();
                    Some(Term { id, name })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Request body for create and update. Only fields the user can see or set
/// travel; nothing is invented for values the article does not carry.
pub fn post_payload(article: &Article, for_create: bool) -> Value {
    let mut body = serde_json::Map::new();
    body.insert("title".into(), json!(article.title));
    body.insert("content".into(), json!(article.content));
    body.insert("excerpt".into(), json!(article.excerpt));
    if !article.category_ids.is_empty() {
        body.insert("categories".into(), json!(article.category_ids));
    }
    if !article.tag_ids.is_empty() {
        body.insert("tags".into(), json!(article.tag_ids));
    }
    if article.featured_media_id > 0 {
        body.insert("featured_media".into(), json!(article.featured_media_id));
    }
    if for_create {
        let status = if crate::article::WRITABLE_STATUSES.contains(&article.status.as_str()) {
            article.status.as_str()
        } else {
            "draft"
        };
        body.insert("status".into(), json!(status));
        if !article.local_id.is_empty() {
            body.insert("slug".into(), json!(marker_slug(&article.local_id)));
        }
    } else {
        let status = if crate::article::WRITABLE_STATUSES.contains(&article.status.as_str()) {
            article.status.as_str()
        } else {
            "draft"
        };
        body.insert("status".into(), json!(status));
    }
    let mut meta = serde_json::Map::new();
    meta.insert("footnotes".into(), json!(sources_to_meta(&article.sources)));
    meta.insert(
        "pica_featured_credit".into(),
        credit_to_json(&article.featured_image_credit),
    );
    meta.insert(
        "pica_featured_alt".into(),
        json!(article.featured_image_alt),
    );
    meta.insert("series".into(), json!(article.series_ids));
    if !article.ppma_authors.is_empty() {
        meta.insert("ppma_author".into(), json!(article.ppma_authors));
    }
    body.insert("meta".into(), Value::Object(meta));
    if !article.series_ids.is_empty() {
        body.insert("series".into(), json!(article.series_ids));
    }
    Value::Object(body)
}

/// Stable marker slug used to recover a draft whose create response was lost.
pub fn marker_slug(local_id: &str) -> String {
    let cleaned: String = local_id
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' })
        .collect();
    format!("pica-{}", cleaned.trim_matches('-'))
}

pub fn error_from_body(status: u16, body: &str) -> WpError {
    let parsed: Option<Value> = serde_json::from_str(body).ok();
    let wp_code = parsed
        .as_ref()
        .and_then(|v| json_str(v, "code"))
        .map(str::to_string);
    let message = parsed
        .as_ref()
        .and_then(|v| json_str(v, "message"))
        .map(str::to_string)
        .unwrap_or_else(|| body.chars().take(200).collect());
    let kind = match status {
        400 => WpErrorKind::BadRequest,
        401 => WpErrorKind::Unauthorized,
        403 => WpErrorKind::Forbidden,
        404 => WpErrorKind::NotFound,
        409 => WpErrorKind::Conflict,
        500..=599 => WpErrorKind::Server,
        _ => WpErrorKind::BadRequest,
    };
    WpError {
        kind,
        status: Some(status),
        wp_code,
        message,
    }
}

#[derive(Clone)]
pub struct WpClient {
    site_url: String,
    username: String,
    password: String,
    user: Option<UserInfo>,
    site: Option<SiteInfo>,
    agent: ureq::Agent,
}

impl Default for WpClient {
    fn default() -> Self {
        Self::new()
    }
}

impl WpClient {
    pub fn new() -> Self {
        let config = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(30)))
            .http_status_as_error(false)
            .build();
        Self {
            site_url: String::new(),
            username: String::new(),
            password: String::new(),
            user: None,
            site: None,
            agent: ureq::Agent::new_with_config(config),
        }
    }

    pub fn site_url(&self) -> &str {
        &self.site_url
    }

    pub fn is_signed_in(&self) -> bool {
        !self.password.is_empty() && self.user.is_some()
    }

    pub fn username(&self) -> &str {
        &self.username
    }

    pub fn user(&self) -> Option<&UserInfo> {
        self.user.as_ref()
    }

    pub fn site(&self) -> Option<&SiteInfo> {
        self.site.as_ref()
    }

    pub fn set_site_url(&mut self, input: &str) -> Result<(), WpError> {
        let normalized = normalize_site_url(input)?;
        self.site_url = normalized;
        self.site = None;
        Ok(())
    }

    pub fn sign_out(&mut self) {
        // Overwrite the password buffer before dropping it.
        let mut bytes = self.password.clone().into_bytes();
        for b in &mut bytes {
            *b = 0;
        }
        self.password.clear();
        self.username.clear();
        self.user = None;
    }

    fn auth_header(&self) -> Option<String> {
        if self.username.is_empty() || self.password.is_empty() {
            None
        } else {
            Some(basic_auth_header(&self.username, &self.password))
        }
    }

    fn url(&self, path: &str, query: &[(&str, String)]) -> String {
        let mut url = format!("{}/wp-json{}", self.site_url, path);
        if !query.is_empty() {
            let mut serializer = url::form_urlencoded::Serializer::new(String::new());
            for (k, v) in query {
                serializer.append_pair(k, v);
            }
            url.push('?');
            url.push_str(&serializer.finish());
        }
        url
    }

    fn request(
        &self,
        method: &str,
        url: &str,
        body: Option<&Value>,
        use_auth: bool,
    ) -> Result<Value, WpError> {
        let auth = if use_auth { self.auth_header() } else { None };
        let result = match method {
            "GET" => {
                let mut req = self.agent.get(url).header("Accept", "application/json");
                if let Some(auth) = &auth {
                    req = req.header("Authorization", auth);
                }
                req.call()
            }
            "POST" | "PATCH" => {
                let mut req = if method == "POST" {
                    self.agent.post(url)
                } else {
                    self.agent.patch(url)
                };
                req = req.header("Accept", "application/json");
                if let Some(auth) = &auth {
                    req = req.header("Authorization", auth);
                }
                req.send_json(body.unwrap_or(&Value::Null))
            }
            other => {
                return Err(WpError::new(
                    WpErrorKind::BadRequest,
                    format!("method {other}"),
                ))
            }
        };
        let mut response = match result {
            Ok(response) => response,
            Err(err) => {
                return Err(WpError::new(WpErrorKind::Network, err.to_string()));
            }
        };
        let status = response.status().as_u16();
        let text = response
            .body_mut()
            .read_to_string()
            .map_err(|e| WpError::new(WpErrorKind::Network, e.to_string()))?;
        if !(200..300).contains(&status) {
            return Err(error_from_body(status, &text));
        }
        if text.trim().is_empty() {
            return Ok(Value::Null);
        }
        serde_json::from_str(&text).map_err(|e| WpError::new(WpErrorKind::Parse, e.to_string()))
    }

    pub fn discover_site(&mut self) -> Result<SiteInfo, WpError> {
        let url = format!("{}/wp-json/", self.site_url);
        let value = self.request("GET", &url, None, false)?;
        let info = parse_site_info(&self.site_url, &value);
        self.site = Some(info.clone());
        Ok(info)
    }

    pub fn sign_in(&mut self, username: &str, application_password: &str) -> Result<UserInfo, WpError> {
        let password: String = application_password
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect();
        if username.trim().is_empty() || password.is_empty() {
            return Err(WpError::new(
                WpErrorKind::Unauthorized,
                "username or application password missing",
            ));
        }
        self.username = username.trim().to_string();
        self.password = password;
        let url = self.url("/wp/v2/users/me", &[("context", "edit".into())]);
        match self.request("GET", &url, None, true) {
            Ok(value) => {
                let user = parse_user(&value);
                self.user = Some(user.clone());
                Ok(user)
            }
            Err(err) => {
                if err.kind == WpErrorKind::Unauthorized || err.kind == WpErrorKind::Forbidden {
                    self.password.clear();
                }
                Err(err)
            }
        }
    }

    pub fn list_posts(
        &self,
        statuses: &str,
        search: &str,
        page: u32,
        per_page: u32,
    ) -> Result<Vec<PostSummary>, WpError> {
        let status_filter = if statuses.trim().is_empty() {
            "draft,pending".to_string()
        } else {
            statuses.to_string()
        };
        let mut query = vec![
            ("context", "edit".to_string()),
            ("status", status_filter),
            ("page", page.to_string()),
            ("per_page", per_page.to_string()),
            ("orderby", "modified".to_string()),
            ("order", "desc".to_string()),
        ];
        if !search.trim().is_empty() {
            query.push(("search", search.trim().to_string()));
        }
        let url = self.url("/wp/v2/posts", &query);
        let value = self.request("GET", &url, None, true)?;
        Ok(value
            .as_array()
            .map(|items| items.iter().map(parse_post_summary).collect())
            .unwrap_or_default())
    }

    pub fn get_post(&self, id: i64) -> Result<Article, WpError> {
        let url = self.url(&format!("/wp/v2/posts/{id}"), &[("context", "edit".into())]);
        let value = self.request("GET", &url, None, true)?;
        Ok(parse_post(&value))
    }

    pub fn find_post_by_marker(&self, local_id: &str) -> Result<Option<Article>, WpError> {
        let slug = marker_slug(local_id);
        let url = self.url(
            "/wp/v2/posts",
            &[
                ("context", "edit".into()),
                ("status", "draft,pending,publish".into()),
                ("slug", slug),
            ],
        );
        let value = self.request("GET", &url, None, true)?;
        let list = value.as_array().cloned().unwrap_or_default();
        Ok(list.first().map(parse_post))
    }

    pub fn create_draft(&self, article: &Article) -> Result<Article, WpError> {
        let url = self.url("/wp/v2/posts", &[("context", "edit".into())]);
        let body = post_payload(article, true);
        let value = self.request("POST", &url, Some(&body), true)?;
        Ok(parse_post(&value))
    }

    pub fn update_post(&self, article: &Article) -> Result<Article, WpError> {
        if article.remote_id <= 0 {
            return Err(WpError::new(WpErrorKind::BadRequest, "missing post id"));
        }
        let url = self.url(
            &format!("/wp/v2/posts/{}", article.remote_id),
            &[("context", "edit".into())],
        );
        let body = post_payload(article, false);
        let value = self.request("PATCH", &url, Some(&body), true)?;
        Ok(parse_post(&value))
    }

    pub fn submit_for_review(&self, article: &Article) -> Result<Article, WpError> {
        let mut pending = article.clone();
        pending.status = "pending".into();
        if pending.remote_id <= 0 {
            let url = self.url("/wp/v2/posts", &[("context", "edit".into())]);
            let body = post_payload(&pending, true);
            let value = self.request("POST", &url, Some(&body), true)?;
            return Ok(parse_post(&value));
        }
        let url = self.url(
            &format!("/wp/v2/posts/{}", pending.remote_id),
            &[("context", "edit".into())],
        );
        let body = post_payload(&pending, false);
        let value = self.request("PATCH", &url, Some(&body), true)?;
        Ok(parse_post(&value))
    }

    pub fn list_media(&self, search: &str) -> Result<Vec<MediaItem>, WpError> {
        let mut query = vec![
            ("context", "edit".to_string()),
            ("per_page", "40".to_string()),
        ];
        if !search.trim().is_empty() {
            query.push(("search", search.trim().to_string()));
        }
        let url = self.url("/wp/v2/media", &query);
        let value = self.request("GET", &url, None, true)?;
        Ok(value
            .as_array()
            .map(|items| items.iter().map(parse_media).collect())
            .unwrap_or_default())
    }

    pub fn upload_media(&self, file_path: &str, alt: &str, caption: &str) -> Result<MediaItem, WpError> {
        let bytes = std::fs::read(file_path)
            .map_err(|e| WpError::new(WpErrorKind::NotFound, e.to_string()))?;
        let name = std::path::Path::new(file_path)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("upload.bin");
        let mime = match std::path::Path::new(file_path)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase()
            .as_str()
        {
            "png" => "image/png",
            "gif" => "image/gif",
            "webp" => "image/webp",
            "svg" => "image/svg+xml",
            "pdf" => "application/pdf",
            "jpg" | "jpeg" => "image/jpeg",
            _ => "application/octet-stream",
        };
        let boundary = format!("----pica{}", crate::store::now_millis());
        let mut body: Vec<u8> = Vec::new();
        let mut push_field = |name: &str, value: &str| {
            body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
            body.extend_from_slice(
                format!("Content-Disposition: form-data; name=\"{name}\"\r\n\r\n").as_bytes(),
            );
            body.extend_from_slice(value.as_bytes());
            body.extend_from_slice(b"\r\n");
        };
        push_field("alt_text", alt);
        push_field("caption", caption);
        body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
        body.extend_from_slice(
            format!("Content-Disposition: form-data; name=\"file\"; filename=\"{name}\"\r\n").as_bytes(),
        );
        body.extend_from_slice(format!("Content-Type: {mime}\r\n\r\n").as_bytes());
        body.extend_from_slice(&bytes);
        body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
        let url = self.url("/wp/v2/media", &[("context", "edit".into())]);
        let auth = self.auth_header();
        let mut req = self
            .agent
            .post(&url)
            .header("Accept", "application/json")
            .header("Content-Type", &format!("multipart/form-data; boundary={boundary}"));
        if let Some(auth) = &auth {
            req = req.header("Authorization", auth);
        }
        let mut response = req
            .send(body.as_slice())
            .map_err(|e| WpError::new(WpErrorKind::Network, e.to_string()))?;
        let status = response.status().as_u16();
        let text = response
            .body_mut()
            .read_to_string()
            .map_err(|e| WpError::new(WpErrorKind::Network, e.to_string()))?;
        if !(200..300).contains(&status) {
            return Err(error_from_body(status, &text));
        }
        let value: Value = serde_json::from_str(&text)
            .map_err(|e| WpError::new(WpErrorKind::Parse, e.to_string()))?;
        Ok(parse_media(&value))
    }

    pub fn update_media(&self, id: i64, alt: &str, caption: &str) -> Result<MediaItem, WpError> {
        let url = self.url(&format!("/wp/v2/media/{id}"), &[("context", "edit".into())]);
        let body = json!({"alt_text": alt, "caption": caption});
        let value = self.request("POST", &url, Some(&body), true)
            .or_else(|_| self.request("PATCH", &url, Some(&body), true))?;
        Ok(parse_media(&value))
    }

    pub fn list_revisions(&self, post_id: i64) -> Result<Vec<Revision>, WpError> {
        let url = self.url(
            &format!("/wp/v2/posts/{post_id}/revisions"),
            &[
                ("context", "edit".into()),
                ("per_page", "100".into()),
            ],
        );
        let value = self.request("GET", &url, None, true)?;
        Ok(value
            .as_array()
            .map(|items| items.iter().map(parse_revision).collect())
            .unwrap_or_default())
    }

    pub fn list_notes(&self, post_id: i64) -> Result<Vec<Note>, WpError> {
        let url = self.url(
            "/wp/v2/comments",
            &[
                ("post", post_id.to_string()),
                ("type", "note".into()),
                ("status", "any".into()),
                ("context", "edit".into()),
                ("per_page", "100".into()),
            ],
        );
        let value = self.request("GET", &url, None, true)?;
        Ok(value
            .as_array()
            .map(|items| items.iter().map(parse_note).collect())
            .unwrap_or_default())
    }

    pub fn create_note(&self, post_id: i64, text: &str, parent: Option<i64>) -> Result<(), WpError> {
        let url = self.url("/wp/v2/comments", &[]);
        let mut body = json!({
            "post": post_id,
            "content": text,
            "type": "note",
            "status": "hold",
        });
        if let Some(parent) = parent {
            body["parent"] = json!(parent);
        }
        self.request("POST", &url, Some(&body), true)?;
        Ok(())
    }

    pub fn resolve_note(&self, note_id: i64, resolved: bool) -> Result<(), WpError> {
        let url = self.url(&format!("/wp/v2/comments/{note_id}"), &[]);
        let value = if resolved { json!("resolved") } else { Value::Null };
        let body = json!({"meta": {"_wp_note_status": value}});
        self.request("PATCH", &url, Some(&body), true)?;
        Ok(())
    }

    pub fn list_statuses(&self) -> Result<Vec<StatusOption>, WpError> {
        let url = self.url("/wp/v2/statuses", &[("context", "edit".into())]);
        let value = self.request("GET", &url, None, true)?;
        let mut out = Vec::new();
        if let Value::Object(map) = value {
            for (slug, item) in map {
                let name = item
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or(&slug)
                    .to_string();
                out.push(StatusOption { slug, name });
            }
        }
        Ok(out)
    }

    pub fn list_series(&self, per_page: u32) -> Result<Vec<Term>, WpError> {
        let url = self.url(
            "/wp/v2/series",
            &[
                ("context", "edit".into()),
                ("per_page", per_page.to_string()),
            ],
        );
        let value = self.request("GET", &url, None, true)?;
        Ok(parse_terms(&value))
    }

    pub fn list_categories(&self, per_page: u32) -> Result<Vec<Term>, WpError> {
        let url = self.url(
            "/wp/v2/categories",
            &[
                ("context", "edit".into()),
                ("per_page", per_page.to_string()),
            ],
        );
        let value = self.request("GET", &url, None, true)?;
        Ok(parse_terms(&value))
    }

    pub fn list_tags(&self, per_page: u32) -> Result<Vec<Term>, WpError> {
        let url = self.url(
            "/wp/v2/tags",
            &[
                ("context", "edit".into()),
                ("per_page", per_page.to_string()),
            ],
        );
        let value = self.request("GET", &url, None, true)?;
        Ok(parse_terms(&value))
    }

    pub fn list_authors(&self, per_page: u32) -> Result<Vec<Term>, WpError> {
        let url = self.url(
            "/wp/v2/users",
            &[
                ("context", "edit".into()),
                ("per_page", per_page.to_string()),
            ],
        );
        let value = self.request("GET", &url, None, true)?;
        Ok(parse_terms(&value))
    }
}

/// Outcome of an upload attempt. Conflict carries the online version that
/// the writer has to look at before anything is overwritten.
#[derive(Debug)]
pub enum UploadResult {
    Synced(Article),
    Conflict(Article),
}

/// Upload one article: create with marker recovery, or patch after checking
/// the remote modified timestamp against the baseline.
pub fn upload_article(client: &WpClient, article: &Article) -> Result<UploadResult, WpError> {
    use crate::sync::{decide_upload, UploadDecision};
    if !article.is_editable_content() {
        return Err(WpError::new(
            WpErrorKind::NotSupported,
            "article is read only",
        ));
    }
    if article.remote_id <= 0 {
        if let Some(existing) = client.find_post_by_marker(&article.local_id)? {
            let mut merged = article.clone();
            merged.remote_id = existing.remote_id;
            merged.last_remote_modified = existing.last_remote_modified.clone();
            let remote = client.update_post(&merged)?;
            return Ok(UploadResult::Synced(remote));
        }
        let remote = client.create_draft(article)?;
        return Ok(UploadResult::Synced(remote));
    }
    let remote = client.get_post(article.remote_id)?;
    match decide_upload(article, Some(&remote.last_remote_modified)) {
        UploadDecision::Conflict => Ok(UploadResult::Conflict(remote)),
        UploadDecision::Update | UploadDecision::Create => {
            let answer = if article.status == "pending" {
                client.submit_for_review(article)?
            } else {
                client.update_post(article)?
            };
            Ok(UploadResult::Synced(answer))
        }
        UploadDecision::NoChange => Ok(UploadResult::Synced(remote)),
        UploadDecision::ReadOnly => Err(WpError::new(
            WpErrorKind::NotSupported,
            "article is read only",
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn site_url_rules() {
        assert_eq!(
            normalize_site_url("https://paper.example/").unwrap(),
            "https://paper.example"
        );
        assert_eq!(
            normalize_site_url("paper.example/wp-json/").unwrap(),
            "https://paper.example"
        );
        assert_eq!(
            normalize_site_url("http://127.0.0.1:8080").unwrap(),
            "http://127.0.0.1:8080"
        );
        assert_eq!(
            normalize_site_url("https://paper.example/redaktion").unwrap(),
            "https://paper.example/redaktion"
        );
        assert_eq!(
            normalize_site_url("http://paper.example").unwrap_err().kind,
            WpErrorKind::InsecureUrl
        );
        assert_eq!(
            normalize_site_url("").unwrap_err().kind,
            WpErrorKind::InvalidUrl
        );
    }

    #[test]
    fn auth_header_is_basic_base64() {
        let header = basic_auth_header("oskar", "abcd efgh");
        assert_eq!(header, "Basic b3NrYXI6YWJjZCBlZmdo");
    }

    #[test]
    fn site_info_reads_name_icon_and_namespaces() {
        let json: Value = serde_json::from_str(
            r#"{"name":"Schulzeitung","description":"Test","url":"https://paper.example","namespaces":["wp/v2","wp/v2/users"],"site_icon_url":"https://paper.example/icon.png","authentication":{"application-passwords":{"endpoints":{"authorization":"https://paper.example/x"}}}}"#,
        )
        .unwrap();
        let info = parse_site_info("https://paper.example", &json);
        assert_eq!(info.name, "Schulzeitung");
        assert_eq!(info.site_icon_url.as_deref(), Some("https://paper.example/icon.png"));
        assert!(info.application_passwords);
    }

    #[test]
    fn user_capabilities_parse() {
        let json: Value = serde_json::from_str(
            r#"{"id":3,"username":"mara","name":"Mara","roles":["author"],"capabilities":{"edit_posts":true,"upload_files":true,"publish_posts":false}}"#,
        )
        .unwrap();
        let user = parse_user(&json);
        assert_eq!(user.id, 3);
        assert!(user.can_upload_files());
        assert!(user.can_edit_posts());
        assert!(!user.can_publish_posts());
    }

    #[test]
    fn post_parses_raw_fields() {
        let json: Value = serde_json::from_str(
            r#"{"id":41,"status":"draft","title":{"raw":"Erster Entwurf"},"content":{"raw":"<!-- wp:paragraph -->\n<p>Hallo</p>\n<!-- /wp:paragraph -->","rendered":"<p>Hallo</p>"},"excerpt":{"raw":"Kurz"},"author":3,"categories":[2,5],"tags":[9],"featured_media":12,"modified_gmt":"2026-12-11T10:00:00","link":"https://paper.example/?p=41"}"#,
        )
        .unwrap();
        let article = parse_post(&json);
        assert_eq!(article.remote_id, 41);
        assert_eq!(article.title, "Erster Entwurf");
        assert!(article.content.contains("Hallo"));
        assert_eq!(article.excerpt, "Kurz");
        assert_eq!(article.category_ids, vec![2, 5]);
        assert_eq!(article.tag_ids, vec![9]);
        assert_eq!(article.featured_media_id, 12);
        assert_eq!(article.last_remote_modified, "2026-12-11T10:00:00");
    }

    #[test]
    fn create_payload_carries_marker_slug() {
        let article = Article {
            local_id: "abc123".into(),
            title: "Titel".into(),
            content: "<!-- wp:paragraph -->\n<p>x</p>\n<!-- /wp:paragraph -->".into(),
            status: "pending".into(),
            ..Article::default()
        };
        let body = post_payload(&article, true);
        assert_eq!(body["slug"], "pica-abc123");
        assert_eq!(body["status"], "pending", "a pending draft stays pending on retry");
        assert_eq!(marker_slug("abc123"), "pica-abc123");
        let mut published = article.clone();
        published.status = "publish".into();
        assert_eq!(post_payload(&published, true)["status"], "draft");
    }

    #[test]
    fn update_payload_never_publishes() {
        let article = Article {
            remote_id: 5,
            local_id: "x".into(),
            status: "publish".into(),
            ..Article::default()
        };
        let body = post_payload(&article, false);
        assert_eq!(body["status"], "draft");
        assert!(body.get("slug").is_none());
    }

    #[test]
    fn error_body_maps_to_kind() {
        let err = error_from_body(401, r#"{"code":"rest_cookie_invalid_nonce","message":"bad"}"#);
        assert_eq!(err.kind, WpErrorKind::Unauthorized);
        assert_eq!(err.wp_code.as_deref(), Some("rest_cookie_invalid_nonce"));
        let err = error_from_body(403, r#"{"code":"rest_cannot_edit","message":"denied"}"#);
        assert_eq!(err.kind, WpErrorKind::Forbidden);
        assert!(err.user_message(false).contains("Nicht erlaubt"));
        let err = error_from_body(502, "<html>bad gateway</html>");
        assert_eq!(err.kind, WpErrorKind::Server);
    }

    #[test]
    fn terms_parse() {
        let json: Value = serde_json::from_str(r#"[{"id":1,"name":"Schule"},{"id":2,"name":"Sport"}]"#).unwrap();
        let terms = parse_terms(&json);
        assert_eq!(terms.len(), 2);
        assert_eq!(terms[1].name, "Sport");
    }

    #[test]
    fn post_meta_round_trips_sources_and_credit() {
        let json: Value = serde_json::from_str(
            r#"{"id":7,"status":"draft","title":{"raw":"T"},"content":{"raw":"<!-- wp:footnotes /-->"},"meta":{"footnotes":"[{\"id\":\"s1\",\"content\":\"Quelle eins\",\"who\":\"Amt\",\"retrieved\":\"2026-12-01\",\"link\":\"https://x.example\"}]","pica_featured_credit":{"creator":"Mara","origin":"Archiv","license":"CC0"},"pica_featured_alt":"Bild","series":[3]}}"#,
        )
        .unwrap();
        let article = parse_post(&json);
        assert_eq!(article.sources.len(), 1);
        assert_eq!(article.sources[0].title, "Quelle eins");
        assert_eq!(article.sources[0].who, "Amt");
        assert_eq!(article.featured_image_credit.creator, "Mara");
        assert_eq!(article.featured_image_alt, "Bild");
        assert_eq!(article.series_ids, vec![3]);
        assert!(article.show_source_list);
        let body = post_payload(&article, false);
        let footnotes = body["meta"]["footnotes"].as_str().unwrap();
        assert!(footnotes.contains("Quelle eins"), "{footnotes}");
        assert_eq!(body["meta"]["pica_featured_credit"]["license"], "CC0");
    }

    #[test]
    fn media_revision_and_note_parse() {
        let media: Value = serde_json::from_str(
            r#"{"id":42,"source_url":"https://x.example/a.jpg","alt_text":"Szene","caption":{"raw":"Mensa"},"title":{"rendered":"ausgabe.jpg"}}"#,
        )
        .unwrap();
        let m = parse_media(&media);
        assert_eq!(m.id, 42);
        assert_eq!(m.alt, "Szene");
        assert_eq!(m.caption, "Mensa");
        let rev: Value = serde_json::from_str(
            r#"{"id":9,"modified_gmt":"2026-12-19T10:00:00","title":{"raw":"Alt"},"content":{"raw":"<p>x</p>"},"excerpt":{"raw":"kurz"},"author":2}"#,
        )
        .unwrap();
        let r = parse_revision(&rev);
        assert_eq!(r.id, 9);
        assert_eq!(r.content, "<p>x</p>");
        let note: Value = serde_json::from_str(
            r#"{"id":8,"parent":0,"author_name":"Redaktion","content":{"rendered":"<p>Bitte prüfen</p>"},"meta":{"_wp_note_status":null},"date_gmt":"2026-12-19T11:00:00"}"#,
        )
        .unwrap();
        let n = parse_note(&note);
        assert_eq!(n.text, "Bitte prüfen");
        assert!(!n.resolved);
    }

    #[test]
    fn translation_keys_cover_all_rules() {
        for key in [
            "title", "author", "category", "featured_image", "image_credits", "alt_text",
            "excerpt", "sources",
        ] {
            let de = crate::article::check_label(key, false);
            let en = crate::article::check_label(key, true);
            assert!(!de.is_empty() && !en.is_empty());
        }
    }
}
