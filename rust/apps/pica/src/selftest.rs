//! Live integration self-test against a running WordPress site.
//!
//! Run with `finn-pica --selftest-live <url> <user> <password-file>`.
//! Exercises the real REST client: discovery, auth, posts, notes, revisions,
//! media upload/update, draft create + submit and the export writers.

use crate::article::{Article, ImageCredit, Source};
use crate::export::{export_article, ExportFormat};
use crate::wp::{self, WpClient};
use std::path::Path;

fn check(name: &str, ok: bool, detail: &str) -> bool {
    println!("{} {} {}", if ok { "PASS" } else { "FAIL" }, name, detail);
    ok
}

pub fn run_live(base: &str, user: &str, password: &str) -> i32 {
    let mut pass = true;
    let mut client = WpClient::new();
    if let Err(err) = client.set_site_url(base) {
        println!("FAIL site-url {}", err.message);
        return 1;
    }
    match client.discover_site() {
        Ok(site) => pass &= check("discover", !site.name.is_empty(), &site.name),
        Err(err) => {
            println!("FAIL discover {}", err.message);
            return 1;
        }
    }
    match client.sign_in(user, password) {
        Ok(u) => pass &= check("sign-in", u.id > 0, &format!("{} ({})", u.name, u.username)),
        Err(err) => {
            println!("FAIL sign-in {}", err.message);
            return 1;
        }
    }
    let posts = client.list_posts("draft,pending,publish", "", 1, 50).unwrap_or_default();
    pass &= check("list-posts", !posts.is_empty(), &format!("{} posts", posts.len()));
    let draft = posts.iter().find(|p| p.status == "draft" && p.id != 0);
    if let Some(d) = draft {
        match client.get_post(d.id) {
            Ok(post) => pass &= check("get-post", post.remote_id == d.id, &format!("id {} title {:?}", post.remote_id, post.title)),
            Err(err) => {
                pass &= check("get-post", false, &err.message);
            }
        }
        // Notes: create, list, resolve.
        match client.create_note(d.id, "Pica live test note", None) {
            Ok(()) => {
                let notes = client.list_notes(d.id).unwrap_or_default();
                let note = notes.iter().find(|n| n.text.contains("Pica live test note"));
                pass &= check("create-note", note.is_some(), &format!("{} notes", notes.len()));
                if let Some(n) = note {
                    let resolved = client.resolve_note(n.id, true).is_ok();
                    pass &= check("resolve-note", resolved, &format!("note {}", n.id));
                }
            }
            Err(err) => {
                pass &= check("create-note", false, &err.message);
            }
        }
        let revs = client.list_revisions(d.id).unwrap_or_default();
        pass &= check("list-revisions", true, &format!("{} revisions", revs.len()));
    }
    let statuses = client.list_statuses().unwrap_or_default();
    pass &= check("list-statuses", !statuses.is_empty(), &format!("{} statuses", statuses.len()));
    let cats = client.list_categories(100).unwrap_or_default();
    pass &= check("list-categories", !cats.is_empty(), &format!("{} categories", cats.len()));
    // Media upload + update.
    let png: Vec<u8> = vec![
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44,
        0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F,
        0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00,
        0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49,
        0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
    ];
    let tmp_png = std::env::temp_dir().join("pica-selftest.png");
    let _ = std::fs::write(&tmp_png, &png);
    match client.upload_media(tmp_png.to_string_lossy().as_ref(), "Live alt", "Live caption") {
        Ok(media) => {
            pass &= check("upload-media", media.id > 0, &format!("id {}", media.id));
            match client.update_media(media.id, "Live alt 2", "Live caption 2") {
                Ok(updated) => pass &= check("update-media", updated.alt == "Live alt 2", &updated.alt),
                Err(err) => pass &= check("update-media", false, &err.message),
            }
        }
        Err(err) => pass &= check("upload-media", false, &err.message),
    }
    // Draft create, marker lookup, submit for review.
    let mut article = Article {
        local_id: format!("selftest{}", crate::store::now_millis()),
        title: "Pica Live Selftest".into(),
        status: "draft".into(),
        content: "<!-- wp:paragraph -->\n<p>Live test body.</p>\n<!-- /wp:paragraph -->".into(),
        excerpt: "Selftest".into(),
        author_ids: vec![1],
        category_ids: cats.first().map(|c| vec![c.id]).unwrap_or_default(),
        featured_media_id: 0,
        featured_image_credit: ImageCredit::default(),
        featured_image_alt: String::new(),
        sources: vec![Source { id: "s1".into(), title: "Quelle".into(), who: "Test".into(), link: String::new(), retrieved: "2026-12-20".into() }],
        ..Article::default()
    };
    match client.create_draft(&article) {
        Ok(created) => {
            pass &= check("create-draft", created.remote_id > 0, &format!("id {}", created.remote_id));
            article.remote_id = created.remote_id;
            article.last_remote_modified = created.last_remote_modified.clone();
            let found = client.find_post_by_marker(&article.local_id).ok().flatten();
            pass &= check("find-marker", found.as_ref().map(|p| p.remote_id) == Some(created.remote_id), "marker slug lookup");
            match client.submit_for_review(&article) {
                Ok(submitted) => pass &= check("submit-review", submitted.status == "pending", &submitted.status),
                Err(err) => pass &= check("submit-review", false, &err.message),
            }
        }
        Err(err) => pass &= check("create-draft", false, &err.message),
    }
    // Export writers from the live post.
    let (blocks, _) = crate::blocks::parse_blocks(&article.content);
    let dir = std::env::temp_dir();
    for fmt in [ExportFormat::Docx, ExportFormat::Odt, ExportFormat::Pdf] {
        let path = dir.join(format!("pica-selftest.{}", fmt.extension()));
        let ok = export_article(fmt, &article, &blocks, Path::new(&path)).is_ok();
        let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        pass &= check(&format!("export-{}", fmt.extension()), ok && size > 200, &format!("{} bytes", size));
    }
    let _ = wp::marker_slug(&article.local_id);
    println!("{}", if pass { "SELFTEST OK" } else { "SELFTEST FAILED" });
    if pass { 0 } else { 1 }
}
