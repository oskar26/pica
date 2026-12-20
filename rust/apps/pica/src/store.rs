//! Local draft storage.
//!
//! One JSON file per draft under `$XDG_DATA_HOME/finn/pica/drafts` (mode 0600,
//! atomic write through a temporary file and rename). There are no credentials
//! in this format and no field for an application password.

use crate::article::Article;
use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static TMP_SEQ: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct DraftRecord {
    #[serde(flatten)]
    pub article: Article,
    /// Local edits not uploaded yet. The record file itself always mirrors
    /// the editor, dirty only says whether remote and local agree.
    #[serde(default)]
    pub dirty: bool,
    #[serde(default)]
    pub last_local_save: u64,
}

impl DraftRecord {
    pub fn new(article: Article) -> Self {
        Self {
            article,
            dirty: true,
            last_local_save: now_millis(),
        }
    }
}

pub fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn data_root() -> PathBuf {
    if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
        if !xdg.is_empty() {
            return PathBuf::from(xdg).join("finn/pica");
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        if !home.is_empty() {
            return PathBuf::from(home).join(".local/share/finn/pica");
        }
    }
    PathBuf::from("/tmp/finn-pica")
}

pub fn drafts_dir() -> PathBuf {
    data_root().join("drafts")
}

pub fn fnv1a_64_hex(bytes: &[u8]) -> String {
    let mut hash: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{hash:016x}")
}

pub fn content_hash(content: &str) -> String {
    fnv1a_64_hex(content.as_bytes())
}

fn slug(local_id: &str) -> String {
    let cleaned: String = local_id
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' })
        .collect();
    let cleaned = cleaned.trim_matches('-').to_string();
    if cleaned.is_empty() {
        "draft".to_string()
    } else {
        cleaned
    }
}

#[derive(Clone)]
pub struct DraftStore {
    root: PathBuf,
}

impl Default for DraftStore {
    fn default() -> Self {
        Self::new(drafts_dir())
    }
}

impl DraftStore {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    fn draft_path(&self, local_id: &str) -> PathBuf {
        self.root.join(format!("{}.json", slug(local_id)))
    }

    pub fn save(&self, record: &DraftRecord) -> io::Result<()> {
        fs::create_dir_all(&self.root)?;
        let local_id = if record.article.local_id.is_empty() {
            "draft".to_string()
        } else {
            record.article.local_id.clone()
        };
        let path = self.draft_path(&local_id);
        let mut data = record.clone();
        if data.article.local_id.is_empty() {
            data.article.local_id = local_id;
        }
        let json = serde_json::to_vec_pretty(&data)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        let tmp = self.root.join(format!(
            ".{}.{}.{}.tmp",
            slug(&data.article.local_id),
            std::process::id(),
            TMP_SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        {
            let mut file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&tmp)?;
            file.write_all(&json)?;
            file.write_all(b"\n")?;
            file.sync_all()?;
        }
        fs::rename(&tmp, &path)?;
        Ok(())
    }

    pub fn load(&self, local_id: &str) -> io::Result<Option<DraftRecord>> {
        let path = self.draft_path(local_id);
        match fs::read(&path) {
            Ok(bytes) => {
                let record: DraftRecord = serde_json::from_slice(&bytes)
                    .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
                Ok(Some(record))
            }
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(err) => Err(err),
        }
    }

    pub fn list(&self) -> Vec<DraftRecord> {
        let mut out = Vec::new();
        let Ok(entries) = fs::read_dir(&self.root) else {
            return out;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let is_json = path.extension().and_then(|e| e.to_str()) == Some("json");
            if !is_json || !path.is_file() {
                continue;
            }
            if let Ok(bytes) = fs::read(&path) {
                if let Ok(record) = serde_json::from_slice::<DraftRecord>(&bytes) {
                    out.push(record);
                }
            }
        }
        out.sort_by(|a, b| b.last_local_save.cmp(&a.last_local_save));
        out
    }

    pub fn remove(&self, local_id: &str) -> io::Result<()> {
        let path = self.draft_path(local_id);
        match fs::remove_file(&path) {
            Ok(()) => Ok(()),
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(err) => Err(err),
        }
    }
}

/// Normalized site key for draft binding: scheme, host, port and base path.
fn site_key(input: &str) -> Option<String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return None;
    }
    let url = url::Url::parse(trimmed).ok()?;
    let host = url.host_str()?.to_lowercase();
    let mut key = format!("{}://{}", url.scheme(), host);
    if let Some(port) = url.port() {
        key.push_str(&format!(":{port}"));
    }
    let mut path = url.path().trim_end_matches('/').to_string();
    if let Some(stripped) = path.strip_suffix("/wp-json") {
        path = stripped.to_string();
    }
    key.push_str(&path);
    Some(key)
}

/// True when both URLs name the same WordPress install.
pub fn site_urls_match(a: &str, b: &str) -> bool {
    match (site_key(a), site_key(b)) {
        (Some(left), Some(right)) => left == right,
        _ => false,
    }
}

/// A draft with no site binding belongs to whichever site is selected.
pub fn draft_matches_site(article: &Article, site_url: &str) -> bool {
    if article.site_url.trim().is_empty() || site_url.trim().is_empty() {
        return true;
    }
    site_urls_match(&article.site_url, site_url)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "pica-store-{tag}-{}-{}",
            std::process::id(),
            now_millis()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn save_load_list_remove_round_trip() {
        let dir = temp_dir("round");
        let store = DraftStore::new(dir.clone());
        let mut article = Article::new_local();
        article.title = "Entwurf eins".into();
        article.content = "<!-- wp:paragraph -->\n<p>Hallo</p>\n<!-- /wp:paragraph -->".into();
        let record = DraftRecord::new(article.clone());
        store.save(&record).unwrap();

        let loaded = store.load(&article.local_id).unwrap().unwrap();
        assert_eq!(loaded.article.title, "Entwurf eins");
        assert!(loaded.dirty);
        assert_eq!(loaded.article.local_id, article.local_id);

        let list = store.list();
        assert_eq!(list.len(), 1);

        // No temporary files remain.
        let leftovers: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(leftovers.is_empty());

        store.remove(&article.local_id).unwrap();
        assert!(store.load(&article.local_id).unwrap().is_none());
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn file_mode_is_private() {
        use std::os::unix::fs::PermissionsExt;
        let dir = temp_dir("mode");
        let store = DraftStore::new(dir.clone());
        let article = Article::new_local();
        store.save(&DraftRecord::new(article.clone())).unwrap();
        let path = dir.join(format!("{}.json", slug(&article.local_id)));
        let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn record_has_no_password_field() {
        let dir = temp_dir("secret");
        let store = DraftStore::new(dir.clone());
        let article = Article::new_local();
        store.save(&DraftRecord::new(article)).unwrap();
        for entry in fs::read_dir(&dir).unwrap().flatten() {
            let text = fs::read_to_string(entry.path()).unwrap();
            assert!(!text.contains("password"));
        }
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn site_matching_ignores_trailing_slash_and_wp_json() {
        assert!(site_urls_match("https://paper.example/", "https://paper.example"));
        assert!(site_urls_match(
            "https://paper.example/wp-json",
            "https://paper.example"
        ));
        assert!(!site_urls_match("https://paper.example", "https://other.example"));
        assert!(!site_urls_match("http://paper.example", "https://paper.example"));
        assert!(!site_urls_match("", "https://paper.example"));
    }

    #[test]
    fn draft_without_site_matches_everything() {
        let article = Article::new_local();
        assert!(draft_matches_site(&article, "https://paper.example"));
        let mut bound = article.clone();
        bound.site_url = "https://paper.example".into();
        assert!(draft_matches_site(&bound, "https://paper.example/"));
        assert!(!draft_matches_site(&bound, "https://other.example"));
    }

    #[test]
    fn content_hash_is_stable() {
        assert_eq!(content_hash("abc"), content_hash("abc"));
        assert_ne!(content_hash("abc"), content_hash("abd"));
        assert_eq!(content_hash("abc").len(), 16);
    }
}
