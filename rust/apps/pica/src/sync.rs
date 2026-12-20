//! Upload decisions and conflict handling.
//!
//! Timers live in the UI; this module decides what a save or upload should do
//! given the local record and the remote state the last request reported.

use crate::article::Article;
use crate::store::now_millis;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SyncState {
    /// Only on this computer, never uploaded.
    LocalOnly,
    /// Remote copy matches the baseline.
    Synced,
    /// Local edits are waiting for the upload timer.
    PendingUpload,
    /// Somebody changed the online article.
    OnlineChanged,
    /// Published or not block content: read-only.
    ReadOnly,
}

impl SyncState {
    pub fn label(self, english: bool) -> &'static str {
        match self {
            SyncState::LocalOnly => if english { "Local draft" } else { "Nur auf diesem Rechner" },
            SyncState::Synced => if english { "Saved in WordPress" } else { "In WordPress gespeichert" },
            SyncState::PendingUpload => if english { "Waiting for upload" } else { "Wartet auf Upload" },
            SyncState::OnlineChanged => if english { "Changed online" } else { "Online geändert" },
            SyncState::ReadOnly => if english { "Read only" } else { "Nur lesen" },
        }
    }
}

pub fn sync_state(article: &Article) -> SyncState {
    if article.is_read_only() || !article.is_block_content() {
        return SyncState::ReadOnly;
    }
    if article.online_changed {
        return SyncState::OnlineChanged;
    }
    if article.remote_id <= 0 {
        return SyncState::LocalOnly;
    }
    if article.pending_upload {
        return SyncState::PendingUpload;
    }
    SyncState::Synced
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UploadDecision {
    /// Create a new post on the site. Look up the marker slug first.
    Create,
    /// Patch the existing post.
    Update,
    /// Nothing to send.
    NoChange,
    /// Remote changed since the baseline; ask the writer.
    Conflict,
    /// Do not upload a read-only article.
    ReadOnly,
}

/// Decide what an upload does. `remote_modified` is the `modified_gmt` value
/// the server reported for the post, if it was just read.
pub fn decide_upload(article: &Article, remote_modified: Option<&str>) -> UploadDecision {
    if article.is_read_only() || !article.is_block_content() {
        return UploadDecision::ReadOnly;
    }
    if article.remote_id <= 0 {
        return UploadDecision::Create;
    }
    if let Some(remote) = remote_modified {
        let baseline = article.last_remote_modified.as_str();
        if !baseline.is_empty() && remote != baseline {
            return UploadDecision::Conflict;
        }
    }
    if article.pending_upload {
        UploadDecision::Update
    } else {
        UploadDecision::NoChange
    }
}

/// A remote post changed since the baseline. The default choice in the
/// concept: keep the own version as a new draft and leave the online post.
pub fn make_conflict_copy(article: &Article, english: bool) -> Article {
    let mut copy = article.clone();
    copy.remote_id = 0;
    copy.local_id = format!("{:x}", now_millis());
    copy.site_url = article.site_url.clone();
    copy.title = format!(
        "{} {}",
        article.title.trim_end(),
        if english { "(copy)" } else { "(Kopie)" }
    );
    copy.last_remote_modified.clear();
    copy.link.clear();
    copy.status = "draft".into();
    copy.pending_upload = true;
    copy.online_changed = false;
    copy.conflict_copy = true;
    copy
}

/// Record a successful create or update: the remote answer becomes the new
/// baseline, and the local id stays.
pub fn note_synced(article: &mut Article, remote: &Article) {
    article.remote_id = remote.remote_id;
    article.last_remote_modified = remote.last_remote_modified.clone();
    article.link = remote.link.clone();
    article.status = remote.status.clone();
    if !remote.title.is_empty() {
        article.title = remote.title.clone();
    }
    article.pending_upload = false;
    article.online_changed = false;
}

/// Replace the local article with the online version, keeping the local id.
pub fn apply_remote(article: &mut Article, remote: &Article) {
    let local_id = article.local_id.clone();
    let site_url = article.site_url.clone();
    *article = remote.clone();
    article.local_id = local_id;
    article.site_url = site_url;
    article.pending_upload = false;
    article.online_changed = false;
}

/// True when the remote post differs from the stored baseline in fields the
/// baseline covers (modified timestamp, title, excerpt or content hash).
pub fn remote_differs(
    article: &Article,
    remote_modified: &str,
    remote_title: &str,
    remote_excerpt: &str,
    remote_content_hash: &str,
) -> bool {
    if !article.last_remote_modified.is_empty() && article.last_remote_modified != remote_modified {
        return true;
    }
    false
        || remote_title != article.title
        || remote_excerpt != article.excerpt
        || remote_content_hash != crate::store::content_hash(&article.content)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draft() -> Article {
        Article {
            local_id: "local1".into(),
            title: "Titel".into(),
            status: "draft".into(),
            content: "<!-- wp:paragraph -->\n<p>x</p>\n<!-- /wp:paragraph -->".into(),
            ..Article::default()
        }
    }

    #[test]
    fn local_draft_is_create() {
        let article = draft();
        assert_eq!(decide_upload(&article, None), UploadDecision::Create);
        assert_eq!(sync_state(&article), SyncState::LocalOnly);
    }

    #[test]
    fn pending_draft_with_same_baseline_is_update() {
        let mut article = draft();
        article.remote_id = 12;
        article.last_remote_modified = "2026-12-20T10:00:00".into();
        article.pending_upload = true;
        assert_eq!(
            decide_upload(&article, Some("2026-12-20T10:00:00")),
            UploadDecision::Update
        );
        assert_eq!(sync_state(&article), SyncState::PendingUpload);
    }

    #[test]
    fn changed_remote_is_conflict() {
        let mut article = draft();
        article.remote_id = 12;
        article.last_remote_modified = "2026-12-20T10:00:00".into();
        article.pending_upload = true;
        assert_eq!(
            decide_upload(&article, Some("2026-12-20T11:30:00")),
            UploadDecision::Conflict
        );
    }

    #[test]
    fn published_and_classic_are_read_only() {
        let mut article = draft();
        article.remote_id = 4;
        article.status = "publish".into();
        article.pending_upload = true;
        assert_eq!(decide_upload(&article, None), UploadDecision::ReadOnly);
        assert_eq!(sync_state(&article), SyncState::ReadOnly);

        let mut classic = draft();
        classic.content = "<div class=\"elementor\">x</div>".into();
        classic.pending_upload = true;
        assert_eq!(decide_upload(&classic, None), UploadDecision::ReadOnly);
    }

    #[test]
    fn conflict_copy_keeps_text_and_clears_remote_id() {
        let mut article = draft();
        article.remote_id = 9;
        article.online_changed = true;
        let copy = make_conflict_copy(&article, false);
        assert_eq!(copy.remote_id, 0);
        assert_eq!(copy.title, "Titel (Kopie)");
        assert!(copy.conflict_copy);
        assert!(copy.pending_upload);
        assert_ne!(copy.local_id, article.local_id);
        assert_eq!(copy.content, article.content);
        assert_eq!(make_conflict_copy(&article, true).title, "Titel (copy)");
    }

    #[test]
    fn synced_note_updates_baseline() {
        let mut article = draft();
        article.pending_upload = true;
        let remote = Article {
            remote_id: 55,
            status: "draft".into(),
            title: "Titel".into(),
            last_remote_modified: "2026-12-20T12:00:00".into(),
            link: "https://paper.example/?p=55".into(),
            ..Article::default()
        };
        note_synced(&mut article, &remote);
        assert_eq!(article.remote_id, 55);
        assert_eq!(article.last_remote_modified, "2026-12-20T12:00:00");
        assert!(!article.pending_upload);
        assert_eq!(sync_state(&article), SyncState::Synced);
    }

    #[test]
    fn applying_remote_keeps_local_identity() {
        let mut article = draft();
        article.remote_id = 5;
        article.pending_upload = true;
        let remote = Article {
            remote_id: 5,
            local_id: "".into(),
            title: "Online".into(),
            status: "draft".into(),
            content: "<!-- wp:paragraph -->\n<p>online</p>\n<!-- /wp:paragraph -->".into(),
            site_url: String::new(),
            last_remote_modified: "2026-12-20T13:00:00".into(),
            ..Article::default()
        };
        apply_remote(&mut article, &remote);
        assert_eq!(article.local_id, "local1");
        assert_eq!(article.title, "Online");
        assert!(!article.online_changed);
        assert_eq!(sync_state(&article), SyncState::Synced);
    }
}
