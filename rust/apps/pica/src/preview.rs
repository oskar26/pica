//! Deterministic demo state for `--preview <screen>`.
//!
//! Preview mode never touches the disk or the network. It feeds the same UI
//! with a fixed article, site and user so README screenshots and CI checks
//! show the real widgets.

use crate::article::{Article, ImageCredit};
use crate::wp::{SiteInfo, UserInfo};

pub struct PreviewState {
    pub screen: String,
    pub site: SiteInfo,
    pub user: UserInfo,
    pub article: Article,
    pub list: Vec<Article>,
    pub signed_in: bool,
}

pub const PREVIEW_SCREENS: &[&str] = &[
    "editor", "details", "check", "offline", "conflict", "login",
];

fn demo_content() -> String {
    [
        "<!-- wp:heading {\"level\":2} -->",
        "<h2 class=\"wp-block-heading\">Die Zeitung kehrt auf Papier zurück</h2>",
        "<!-- /wp:heading -->",
        "",
        "<!-- wp:paragraph -->",
        "<p>Nach zwei Jahren im Netz probiert die Redaktion ein gedrucktes Heft aus. <strong>Vier Seiten</strong>, schwarz auf weiß, verteilt in der Pause.</p>",
        "<!-- /wp:paragraph -->",
        "",
        "<!-- wp:image {\"id\":42} -->",
        "<figure class=\"wp-block-image\"><img src=\"https://vox-icari.example/wp-content/uploads/2026/12/druck.jpg\" alt=\"Frisch gedruckte Seiten liegen auf einem Tisch\"/><figcaption>Die erste Auflage liegt im Sekretariat.<span class=\"bildnachweis\">Foto: Mara Klein / Wikimedia Commons, CC BY-SA 4.0</span></figcaption></figure>",
        "<!-- /wp:image -->",
        "",
        "<!-- wp:paragraph -->",
        "<p>Die Idee entstand im November, als der Kopierer im Lehrerzimmer zum ersten Mal ohne Störung lief.</p>",
        "<!-- /wp:paragraph -->",
        "",
        "<!-- wp:quote {\"citation\":\"Redaktionssitzung, 3. Dezember\"} -->",
        "<blockquote class=\"wp-block-quote\"><p>Wir wollen sehen, ob unsere Texte auf Papier anders wirken.</p><cite>Redaktionssitzung, 3. Dezember</cite></blockquote>",
        "<!-- /wp:quote -->",
        "",
        "<!-- wp:list -->",
        "<ul class=\"wp-block-list\"><li>Acht Artikel aus dem laufenden Halbjahr</li><li>Ein Interview mit der Schulleitung</li><li>Eine Seite mit Leserbriefen</li></ul>",
        "<!-- /wp:list -->",
        "",
        "<!-- wp:paragraph -->",
        "<p>Die Auflage bleibt klein. Wenn das Heft ankommt, entscheidet die Redaktion über die nächste Ausgabe.</p>",
        "<!-- /wp:paragraph -->",
        "",
        "<!-- wp:separator -->",
        "<hr class=\"wp-block-separator has-alpha-channel-opacity\"/>",
        "<!-- /wp:separator -->",
        "",
        "<!-- wp:footnotes /-->",
    ]
    .join("\n")
}

fn demo_article() -> Article {
    Article {
        local_id: "demo-1".into(),
        remote_id: 118,
        site_url: "https://vox-icari.example".into(),
        title: "Warum unsere Zeitung wieder gedruckt wird".into(),
        status: "draft".into(),
        content: demo_content(),
        excerpt: "Die Redaktion probiert ein gedrucktes Heft auf vier Seiten aus.".into(),
        author_ids: vec![1, 2],
        category_ids: vec![3],
        tag_ids: vec![7, 8],
        featured_media_id: 42,
        featured_image_credit: ImageCredit {
            caption: "Die erste Auflage liegt im Sekretariat.".into(),
            alt: "Frisch gedruckte Seiten liegen auf einem Tisch".into(),
            creator: "Mara Klein".into(),
            origin: "Wikimedia Commons".into(),
            license: "CC BY-SA 4.0".into(),
            link: "https://commons.wikimedia.org/wiki/File:Druck.jpg".into(),
        },
        featured_image_alt: "Frisch gedruckte Seiten liegen auf einem Tisch".into(),
        last_remote_modified: "2026-12-19T18:20:00".into(),
        link: "https://vox-icari.example/?p=118".into(),
        ..Article::default()
    }
}

fn demo_list() -> Vec<Article> {
    let main = demo_article();
    let mut review = main.clone();
    review.local_id = "demo-2".into();
    review.remote_id = 112;
    review.title = "Interview: Was die Bibliothek in Zukunft öffnet".into();
    review.status = "pending".into();
    review.content = "<!-- wp:paragraph -->\n<p>Ein Gespräch über Öffnungszeiten.</p>\n<!-- /wp:paragraph -->".into();

    let mut published = main.clone();
    published.local_id = "demo-3".into();
    published.remote_id = 96;
    published.title = "Projektwoche in Bildern".into();
    published.status = "publish".into();

    let mut local = main.clone();
    local.local_id = "demo-4".into();
    local.remote_id = 0;
    local.title = "Notiz: Themenliste für Januar".into();
    local.status = "draft".into();
    local.pending_upload = true;
    local.last_remote_modified.clear();
    local.content = "<!-- wp:list -->\n<ul class=\"wp-block-list\"><li>Schulfest</li><li>Umfrage zur Mensa</li><li>Bücherflohmarkt</li></ul>\n<!-- /wp:list -->".into();

    vec![main, review, published, local]
}

pub fn build(screen: &str) -> PreviewState {
    let screen_name = if screen.is_empty() || screen == "=" || screen == "true" {
        "editor".to_string()
    } else {
        screen.trim_start_matches('=').to_string()
    };
    let site = SiteInfo {
        site_url: "https://vox-icari.example".into(),
        name: "VOX ICARI".into(),
        description: "Unabhängige Schülerzeitung".into(),
        home_url: "https://vox-icari.example".into(),
        site_icon_url: None,
        application_passwords: true,
        namespaces: vec!["wp/v2".into()],
    };
    let user = UserInfo {
        id: 1,
        username: "oskar".into(),
        name: "Oskar".into(),
        roles: vec!["editor".into()],
        capabilities: [
            ("edit_posts", true),
            ("upload_files", true),
            ("publish_posts", false),
            ("edit_others_posts", true),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect(),
    };
    let signed_in = screen_name != "login";
    let mut article = demo_article();
    match screen_name.as_str() {
        "offline" => {
            article.pending_upload = true;
        }
        "conflict" => {
            article.online_changed = true;
            article.pending_upload = true;
        }
        "check" => {
            article.author_ids.clear();
            article.category_ids.clear();
            article.featured_media_id = 0;
            article.excerpt.clear();
        }
        _ => {}
    }
    PreviewState {
        screen: screen_name,
        site,
        user,
        article,
        list: demo_list(),
        signed_in,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::article::{validate_article, ChecklistRules};
    use crate::blocks::{parse_blocks, serialize_blocks};

    #[test]
    fn demo_content_round_trips() {
        let (blocks, error) = parse_blocks(&demo_content());
        assert!(error.is_none());
        assert_eq!(serialize_blocks(&blocks), demo_content());
    }

    #[test]
    fn demo_article_passes_the_checklist() {
        let article = demo_article();
        let result = validate_article(&article, &ChecklistRules::default());
        assert!(result.ok(), "{:?}", result.missing);
        assert!(result.hints.is_empty(), "{:?}", result.hints);
    }

    #[test]
    fn preview_screens_are_known() {
        for screen in PREVIEW_SCREENS {
            let state = build(screen);
            assert_eq!(&state.screen, screen);
        }
        assert!(!build("login").signed_in);
        assert!(build("editor").signed_in);
        assert!(build("conflict").article.online_changed);
        assert!(build("check").article.author_ids.is_empty());
    }
}
