//! Deterministic demo state for `--preview <screen>`.
//!
//! Mirrors the German demo data of the Qt app ("Deine Zeitung", "Die neue
//! Mensa.") so the VM screenshots can be compared with docs/reference/.
//! Preview mode never touches disk or network.

use crate::article::{Article, ImageCredit, Source, StatusOption};
use crate::wp::{MediaItem, Note, Revision, SiteInfo, UserInfo};

pub struct PreviewState {
    pub screen: String,
    pub site: SiteInfo,
    pub user: UserInfo,
    pub article: Article,
    pub list: Vec<Article>,
    pub signed_in: bool,
    pub statuses: Vec<StatusOption>,
    pub revisions: Vec<Revision>,
    pub notes: Vec<Note>,
    pub media: Vec<MediaItem>,
}

pub const PREVIEW_SCREENS: &[&str] = &[
    "editor", "inserter", "image", "imageblock", "imagepick", "details", "offline",
    "login", "conflict", "readonly", "export", "notes", "revisions", "nestedlist",
    "flatlist", "statuses15", "checklistmedia", "search",
];

fn demo_content() -> String {
    [
        "<!-- wp:paragraph -->",
        "<p>Hier steht der Einstieg: warum es geht und warum es alle betrifft.<sup>1</sup></p>",
        "<!-- /wp:paragraph -->",
        "",
        "<!-- wp:paragraph -->",
        "<p>Redaktion: Wer sagt das? Quelle ergänzen.</p>",
        "<!-- /wp:paragraph -->",
        "",
        "<!-- wp:heading {\"level\":2} -->",
        "<h2 class=\"wp-block-heading\">Was sich ändert.</h2>",
        "<!-- /wp:heading -->",
        "",
        "<!-- wp:paragraph -->",
        "<p>Die Eingabetaste macht den nächsten Block. <mark>Markierter Text</mark> bekommt eine kleine Leiste.</p>",
        "<!-- /wp:paragraph -->",
        "",
        "<!-- wp:image {\"id\":42} -->",
        "<figure class=\"wp-block-image\"><img src=\"https://deine-zeitung.de/wp-content/uploads/2026/12/ausgabe.jpg\" alt=\"\"/><figcaption>Die Essensausgabe in der großen Pause.</figcaption></figure>",
        "<!-- /wp:image -->",
        "",
        "<!-- wp:quote {\"citation\":\"Name, Funktion\"} -->",
        "<blockquote class=\"wp-block-quote\"><p>„Ein Zitat bekommt Platz.“</p><cite>Name, Funktion</cite></blockquote>",
        "<!-- /wp:quote -->",
        "",
        "<!-- wp:acme/poll {\"id\":7} -->",
        "<div class=\"poll\">Umfrage aus einem Plugin. Bleibt unverändert.</div>",
        "<!-- /wp:acme/poll -->",
        "",
        "<!-- wp:list -->",
        "<ul class=\"wp-block-list\"><li>Erster Punkt der Liste</li><li>Zweiter Punkt der Liste</li></ul>",
        "<!-- /wp:list -->",
        "",
        "<!-- wp:pullquote -->",
        "<figure class=\"wp-block-pullquote\"><blockquote><p>Ein Zitat als eigener Block.</p></blockquote></figure>",
        "<!-- /wp:pullquote -->",
        "",
        "<!-- wp:footnotes /-->",
    ]
    .join("\n")
}

fn flatlist_content() -> String {
    "<!-- wp:list -->\n<ul class=\"wp-block-list\"><!-- wp:list-item --><li>Erster Punkt</li><!-- /wp:list-item --><!-- wp:list-item --><li>Zweiter Punkt</li><!-- /wp:list-item --></ul>\n<!-- /wp:list -->".into()
}

fn nestedlist_content() -> String {
    "<!-- wp:list -->\n<ul class=\"wp-block-list\"><li>Erster Punkt<ul class=\"wp-block-list\"><li>Unterpunkt mit Beleg</li><li>Zweiter Unterpunkt</li></ul></li><li>Zweiter Punkt</li></ul>\n<!-- /wp:list -->\n\n<!-- wp:list -->\n<ul class=\"wp-block-list\"><li>Flache Liste, bearbeitbar</li><li>Zweiter Eintrag</li></ul>\n<!-- /wp:list -->".into()
}

fn demo_article() -> Article {
    Article {
        local_id: "demo-1".into(),
        remote_id: 118,
        site_url: "https://deine-zeitung.de".into(),
        title: "Die neue Mensa.".into(),
        status: "draft".into(),
        content: demo_content(),
        excerpt: "Ein bis zwei Sätze für die Übersicht".into(),
        author_ids: vec![1, 2],
        category_ids: vec![3],
        tag_ids: vec![7],
        series_ids: vec![2],
        featured_media_id: 42,
        featured_image_credit: ImageCredit {
            caption: "Die neue Mensa.".into(),
            alt: "".into(),
            creator: "Name Eins".into(),
            origin: String::new(),
            license: String::new(),
            link: String::new(),
        },
        featured_image_alt: String::new(),
        last_remote_modified: "2026-12-19T17:12:00".into(),
        link: "https://deine-zeitung.de/?p=118".into(),
        ppma_authors: vec![1, 2],
        sources: vec![Source {
            id: "s1".into(),
            title: "Titel der Quelle".into(),
            who: "Wer".into(),
            link: "https://deine-zeitung.de/quellen".into(),
            retrieved: "Datum".into(),
        }],
        show_source_list: true,
        ..Article::default()
    }
}

fn demo_list() -> Vec<Article> {
    let main = demo_article();
    let mut sv = main.clone();
    sv.local_id = "demo-2".into();
    sv.remote_id = 112;
    sv.title = "Interview mit der SV.".into();
    sv.status = "pending".into();
    sv.pending_upload = true;
    sv.category_ids = vec![5];
    sv.last_remote_modified = "2026-12-18T15:30:00".into();
    sv.content = "<!-- wp:paragraph -->\n<p>Ein Gespräch mit der Schülervertretung.</p>\n<!-- /wp:paragraph -->".into();
    sv.excerpt = "Ein Gespräch über die neue Mensa.".into();

    let mut review = main.clone();
    review.local_id = "demo-3".into();
    review.remote_id = 96;
    review.title = "Rückblick Projektwoche.".into();
    review.status = "publish".into();
    review.read_only = true;
    review.last_remote_modified = "2026-12-17T11:05:00".into();
    review.content = "<!-- wp:paragraph -->\n<p>Projektwoche in Bildern.</p>\n<!-- /wp:paragraph -->".into();

    let mut culture = main.clone();
    culture.local_id = "demo-4".into();
    culture.remote_id = 88;
    culture.title = "Ein Abend in der Mensa.".into();
    culture.status = "draft".into();
    culture.category_ids = vec![4];
    culture.last_remote_modified = "2026-12-15T19:20:00".into();
    culture.excerpt = "Kultur am Abend.".into();

    vec![main, sv, review, culture]
}

pub fn build(screen: &str) -> PreviewState {
    let screen_name = if screen.is_empty() || screen == "=" || screen == "true" {
        "editor".to_string()
    } else {
        screen.trim_start_matches('=').to_string()
    };
    let site = SiteInfo {
        site_url: "https://deine-zeitung.de".into(),
        name: "Deine Zeitung".into(),
        description: "Schülerzeitung".into(),
        home_url: "https://deine-zeitung.de".into(),
        site_icon_url: None,
        application_passwords: true,
        namespaces: vec!["wp/v2".into()],
    };
    let user = UserInfo {
        id: 1,
        username: "name.eins".into(),
        name: "Name Eins".into(),
        roles: vec!["author".into()],
        capabilities: [
            ("edit_posts", true),
            ("upload_files", true),
            ("publish_posts", false),
            ("edit_others_posts", false),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect(),
    };
    let signed_in = screen_name != "login";
    let mut article = demo_article();
    let mut statuses = vec![
        StatusOption { slug: "idea".into(), name: "Idee".into() },
        StatusOption { slug: "draft".into(), name: "In Arbeit".into() },
        StatusOption { slug: "pending".into(), name: "Zur Prüfung".into() },
        StatusOption { slug: "approved".into(), name: "Freigegeben".into() },
        StatusOption { slug: "publish".into(), name: "Veröffentlicht".into() },
    ];
    if screen_name == "statuses15" {
        for (i, name) in [
            "Archiviert", "Geplant", "Korrektur", "Gesperrt", "Layout",
            "Lektorat", "Fototermin", "Druck", "Online", "Sonderseite", "Kurz",
            "Interview", "Rezension", "Wochenrückblick",
        ]
        .iter()
        .enumerate()
        {
            statuses.push(StatusOption { slug: format!("status{}", i + 1), name: name.to_string() });
        }
    }
    match screen_name.as_str() {
        "offline" => {
            article.pending_upload = true;
        }
        "conflict" => {
            article.online_changed = true;
            article.pending_upload = true;
        }
        "nestedlist" => {
            article.title = "Listen".into();
            article.content = nestedlist_content();
            article.status = "draft".into();
        }
        "flatlist" => {
            article.title = "Flache Liste".into();
            article.content = flatlist_content();
            article.status = "draft".into();
        }
        "checklistmedia" => {
            article.featured_media_id = 0;
            article.featured_image_credit = ImageCredit::default();
            article.excerpt.clear();
            article.author_ids.clear();
        }
        "image" | "imageblock" => {
            article.featured_media_id = 42;
        }
        _ => {}
    }
    let list = demo_list();
    let revisions = vec![
        Revision {
            id: 142,
            modified: "2026-12-09T09:12:00".into(),
            title: "Die neue Mensa.".into(),
            content: "<!-- wp:paragraph -->\n<p>Hier steht der Einstieg: worum es geht und warum es alles betrifft.</p>\n<!-- /wp:paragraph -->\n\n<!-- wp:paragraph -->\n<p>Die Mensa öffnet ab Montag um 11:45 Uhr.</p>\n<!-- /wp:paragraph -->\n\n<!-- wp:paragraph -->\n<p>Der Andrang ist in der ersten Pause am größten.</p>\n<!-- /wp:paragraph -->".into(),
            excerpt: "Die Mensa öffnet ab Montag später.".into(),
            author: 3,
        },
        Revision {
            id: 138,
            modified: "2026-12-08T17:40:00".into(),
            title: "Die neue Mensa.".into(),
            content: "<!-- wp:paragraph -->\n<p>Hier steht der Einstieg: worum es geht und warum es alles betrifft.</p>\n<!-- /wp:paragraph -->\n\n<!-- wp:paragraph -->\n<p>Die Mensa öffnet um 11:30 Uhr.</p>\n<!-- /wp:paragraph -->".into(),
            excerpt: "Erster Entwurf der Mensa-Reportage.".into(),
            author: 2,
        },
        Revision {
            id: 131,
            modified: "2026-12-07T11:05:00".into(),
            title: "Mensa (Entwurf)".into(),
            content: "<!-- wp:paragraph -->\n<p>Notizen und erste Gliederung.</p>\n<!-- /wp:paragraph -->".into(),
            excerpt: "Notizen und erste Gliederung.".into(),
            author: 2,
        },
    ];
    let notes = vec![
        Note {
            id: 31,
            parent: 0,
            author: "Redaktion".into(),
            text: "Bitte die Zahl der Essensausgabe prüfen.".into(),
            resolved: false,
            date: "2026-12-19T18:12:00".into(),
        },
        Note {
            id: 32,
            parent: 31,
            author: "Redaktion".into(),
            text: "Danke, die Quelle ist jetzt im Text ergänzt.".into(),
            resolved: false,
            date: "2026-12-19T18:20:00".into(),
        },
    ];
    let media = vec![
        MediaItem {
            id: 41,
            url: "https://deine-zeitung.de/wp-content/uploads/2026/12/mensa.jpg".into(),
            alt: "Der Eingang der Mensa am Morgen.".into(),
            caption: "Der Eingang der Mensa am Morgen.".into(),
            title: "Mensa-Eingang".into(),
            width: 760,
            height: 506,
            mime: "image/jpeg".into(),
        },
        MediaItem {
            id: 42,
            url: "https://deine-zeitung.de/wp-content/uploads/2026/12/ausgabe.jpg".into(),
            alt: "Die Essensausgabe in der großen Pause.".into(),
            caption: "Die Essensausgabe in der großen Pause.".into(),
            title: "Essensausgabe".into(),
            width: 760,
            height: 506,
            mime: "image/jpeg".into(),
        },
        MediaItem {
            id: 43,
            url: "https://deine-zeitung.de/wp-content/uploads/2026/12/mensa.jpg".into(),
            alt: "Der Speiseplan der Woche.".into(),
            caption: "Der Speiseplan der Woche.".into(),
            title: "Speiseplan".into(),
            width: 760,
            height: 506,
            mime: "image/png".into(),
        },
        MediaItem {
            id: 44,
            url: String::new(),
            alt: String::new(),
            caption: String::new(),
            title: "Mensa-Reportage (PDF)".into(),
            width: 0,
            height: 0,
            mime: "application/pdf".into(),
        },
    ];
    PreviewState {
        screen: screen_name,
        site,
        user,
        article,
        list,
        signed_in,
        statuses,
        revisions,
        notes,
        media,
    }
}

pub fn fake_categories() -> Vec<crate::wp::Term> {
    vec![
        crate::wp::Term { id: 3, name: "Schulleben".into() },
        crate::wp::Term { id: 4, name: "Kultur".into() },
        crate::wp::Term { id: 5, name: "Interview".into() },
    ]
}

pub fn fake_tags() -> Vec<crate::wp::Term> {
    vec![crate::wp::Term { id: 7, name: "Mensa".into() }]
}

pub fn fake_authors() -> Vec<crate::wp::Term> {
    vec![
        crate::wp::Term { id: 1, name: "Name Eins".into() },
        crate::wp::Term { id: 2, name: "Name Zwei".into() },
    ]
}

pub fn fake_series() -> Vec<crate::wp::Term> {
    vec![crate::wp::Term { id: 2, name: "Mensa-Serie".into() }]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::{parse_blocks, serialize_blocks};

    #[test]
    fn demo_content_round_trips() {
        let (blocks, error) = parse_blocks(&demo_content());
        assert!(error.is_none());
        assert_eq!(serialize_blocks(&blocks), demo_content());
    }

    #[test]
    fn preview_screens_are_known() {
        for screen in PREVIEW_SCREENS {
            let state = build(screen);
            assert_eq!(&state.screen, screen);
        }
        assert!(!build("login").signed_in);
        assert!(build("conflict").article.online_changed);
        assert!(build("statuses15").statuses.len() > 15);
    }
}
