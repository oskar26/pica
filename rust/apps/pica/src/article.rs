//! Article record, image credits and the submit checklist.

use crate::blocks::{self, Block};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImageCredit {
    #[serde(default)]
    pub caption: String,
    #[serde(default)]
    pub alt: String,
    #[serde(default)]
    pub creator: String,
    #[serde(default)]
    pub origin: String,
    #[serde(default)]
    pub license: String,
    #[serde(default)]
    pub link: String,
}

/// Build the one credit line Pica writes everywhere: "Foto: Name / Herkunft, Lizenz".
pub fn canonical_credit_line(credit: &ImageCredit) -> String {
    let creator = credit.creator.trim();
    let origin = credit.origin.trim();
    let license = credit.license.trim();
    let mut line = String::new();
    if !creator.is_empty() {
        line.push_str("Foto: ");
        line.push_str(creator);
    }
    if !origin.is_empty() {
        if line.is_empty() {
            line.push_str(origin);
        } else {
            line.push_str(" / ");
            line.push_str(origin);
        }
    }
    if !license.is_empty() {
        if line.is_empty() {
            line.push_str(license);
        } else {
            line.push_str(", ");
            line.push_str(license);
        }
    }
    line
}

/// One entry of the WordPress footnotes meta, edited in the Quellen tab.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Source {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub who: String,
    #[serde(default)]
    pub link: String,
    #[serde(default)]
    pub retrieved: String,
}

/// A post status as WordPress reports it (PublishPress statuses included).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StatusOption {
    pub slug: String,
    pub name: String,
}

/// The five workflow groups of the left rail, in rail order.
pub const RAIL_GROUPS: &[&str] = &["idea", "draft", "pending", "approved", "publish"];

pub fn rail_group_label(slug: &str, english: bool) -> String {
    match slug {
        "idea" => if english { "Ideas" } else { "Ideen" }.into(),
        "draft" => if english { "In progress" } else { "In Arbeit" }.into(),
        "pending" => if english { "In review" } else { "Zur Prüfung" }.into(),
        "approved" => if english { "Approved" } else { "Freigegeben" }.into(),
        "publish" => if english { "Published" } else { "Veröffentlicht" }.into(),
        other => other.to_string(),
    }
}

/// Standard WordPress slugs always use the German workflow word; the English
/// names the REST API returns for them ("Draft", "Pending") never leak into
/// the UI. Catalog names are only used for custom statuses.
pub fn status_label_in(slug: &str, catalog: &[StatusOption], english: bool) -> String {
    let lower = slug.to_ascii_lowercase();
    if matches!(lower.as_str(), "draft" | "pending" | "publish" | "future" | "private" | "trash" | "idea" | "approved") {
        return status_label(&lower, english);
    }
    if let Some(found) = catalog.iter().find(|s| s.slug == slug) {
        if !found.name.is_empty() {
            return found.name.clone();
        }
    }
    status_label(slug, english)
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Article {
    #[serde(default)]
    pub local_id: String,
    #[serde(default)]
    pub remote_id: i64,
    #[serde(default)]
    pub site_url: String,
    #[serde(default)]
    pub title: String,
    /// WordPress status: draft, pending, publish, future, private.
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub content: String,
    #[serde(default)]
    pub excerpt: String,
    #[serde(default)]
    pub author_ids: Vec<i64>,
    #[serde(default)]
    pub category_ids: Vec<i64>,
    #[serde(default)]
    pub tag_ids: Vec<i64>,
    #[serde(default)]
    pub featured_media_id: i64,
    #[serde(default)]
    pub featured_image_credit: ImageCredit,
    #[serde(default)]
    pub featured_image_alt: String,
    /// Remote `modified_gmt` at the last successful sync.
    #[serde(default)]
    pub last_remote_modified: String,
    #[serde(default)]
    pub link: String,
    /// True when the article was changed on the server since the baseline.
    #[serde(default)]
    pub online_changed: bool,
    #[serde(default)]
    pub conflict_copy: bool,
    #[serde(default)]
    pub pending_upload: bool,
    /// WordPress footnotes meta, shown and edited in the Quellen tab.
    #[serde(default)]
    pub sources: Vec<Source>,
    /// PublishPress Series term ids.
    #[serde(default)]
    pub series_ids: Vec<i64>,
    /// PublishPress Authors term ids (stored in meta.ppma_author).
    #[serde(default)]
    pub ppma_authors: Vec<i64>,
    /// True when a core/footnotes block sits in the content.
    #[serde(default)]
    pub show_source_list: bool,
    /// Explicit read-only flag for non-block layouts (for example Elementor).
    #[serde(default)]
    pub read_only: bool,
}

impl Article {
    pub fn new_local() -> Self {
        Self {
            local_id: format!("{:x}", crate::store::now_millis()),
            status: "draft".into(),
            ..Self::default()
        }
    }

    /// Published articles are read-only in Pica, as the concept requires.
    pub fn is_read_only(&self) -> bool {
        self.status == "publish" || self.read_only
    }

    /// WordPress block content starts with a block delimiter. Classic editor
    /// and Elementor posts carry no delimiters and stay read-only.
    pub fn is_block_content(&self) -> bool {
        self.content.trim().is_empty() || self.content.contains("<!-- wp:")
    }

    pub fn is_editable_content(&self) -> bool {
        !self.is_read_only() && self.is_block_content()
    }

    pub fn status_label(&self, english: bool) -> String {
        status_label(&self.status, english)
    }

    pub fn blocks(&self) -> Vec<Block> {
        blocks::parse_blocks(&self.content).0
    }
}

pub fn status_label(status: &str, english: bool) -> String {
    match status.to_ascii_lowercase().as_str() {
        "draft" => if english { "Draft" } else { "Entwurf" }.into(),
        "pending" => if english { "Pending review" } else { "Zur Prüfung" }.into(),
        "publish" => if english { "Published" } else { "Veröffentlicht" }.into(),
        "future" => if english { "Scheduled" } else { "Geplant" }.into(),
        "private" => if english { "Private" } else { "Privat" }.into(),
        "" => if english { "Draft" } else { "Entwurf" }.into(),
        other => other.to_string(),
    }
}

pub const WRITABLE_STATUSES: &[&str] = &["draft", "pending"];

#[derive(Clone, Debug)]
pub struct ChecklistRules {
    pub required: Vec<String>,
    pub hints: Vec<String>,
}

impl Default for ChecklistRules {
    fn default() -> Self {
        Self {
            required: ["title", "author", "category", "featured_image", "image_credits"]
                .iter()
                .map(|s| s.to_string())
                .collect(),
            hints: ["alt_text", "excerpt", "sources"]
                .iter()
                .map(|s| s.to_string())
                .collect(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChecklistResult {
    pub missing: Vec<String>,
    pub hints: Vec<String>,
}

impl ChecklistResult {
    pub fn ok(&self) -> bool {
        self.missing.is_empty()
    }
}

pub fn check_label(key: &str, english: bool) -> String {
    let value = match key {
        "title" => if english { "Title" } else { "Titel" },
        "author" => if english { "Author" } else { "Autor" },
        "category" => if english { "Category" } else { "Kategorie" },
        "featured_image" => if english { "Featured image" } else { "Beitragsbild" },
        "image_credits" => if english { "Image credits" } else { "Bildnachweise" },
        "alt_text" => if english { "Alt text" } else { "Alt-Texte" },
        "excerpt" => if english { "Excerpt" } else { "Auszug" },
        "sources" => if english { "Sources" } else { "Quellen" },
        other => other,
    };
    value.to_string()
}

fn normalize_key(key: &str) -> String {
    key.trim().to_lowercase().replace(['-', ' '], "_")
}

fn image_alt(block: &Block) -> String {
    if let Some(alt) = block.attr_str("alt") {
        return alt.to_string();
    }
    extract_img_attr(&block.inner_html, "alt").unwrap_or_default()
}

fn extract_img_attr(html: &str, attr: &str) -> Option<String> {
    let lower = html.to_ascii_lowercase();
    let needle = format!("{attr}=");
    let pos = lower.find(&needle)?;
    let rest = &html[pos + needle.len()..];
    let quote = rest.chars().next()?;
    if quote != '"' && quote != '\'' {
        return None;
    }
    rest[1..].split(quote).next().map(str::to_string)
}

fn image_has_credit(block: &Block) -> bool {
    let text = format!(
        "{}\n{}",
        block.inner_html,
        block.attr_str("caption").unwrap_or("")
    )
    .to_ascii_lowercase();
    text.contains("bildnachweis") || text.contains("foto:")
}

fn collect_images(blocks: &[Block], images: &mut Vec<Block>) {
    for block in blocks {
        if block.name == "core/image" {
            images.push(block.clone());
            continue;
        }
        if block.name == "core/gallery" {
            let before = images.len();
            collect_images(&block.inner_blocks, images);
            if images.len() == before && block.inner_html.to_ascii_lowercase().contains("<img") {
                images.push(block.clone());
            }
            continue;
        }
        if !block.inner_blocks.is_empty() {
            collect_images(&block.inner_blocks, images);
        }
    }
}

fn satisfied(article: &Article, blocks: &[Block], images: &[Block], key: &str) -> bool {
    match key {
        "title" | "titel" => !article.title.trim().is_empty(),
        "author" | "authors" | "autor" | "autoren" => !article.author_ids.is_empty(),
        "category" | "categories" | "kategorie" | "kategorien" => !article.category_ids.is_empty(),
        "tag" | "tags" | "schlagwort" | "schlagwoerter" | "schlagworter" => !article.tag_ids.is_empty(),
        "featured_image" | "featuredimage" | "beitragsbild" => article.featured_media_id > 0,
        "image_credit" | "image_credits" | "credits" | "bildnachweis" | "bildnachweise" => {
            if article.featured_media_id > 0
                && canonical_credit_line(&article.featured_image_credit).is_empty()
            {
                return false;
            }
            images.iter().all(image_has_credit)
        }
        "alt_text" | "alttext" | "alt" => {
            if article.featured_media_id > 0 && article.featured_image_alt.trim().is_empty() {
                return false;
            }
            images.iter().all(|img| !image_alt(img).trim().is_empty())
        }
        "excerpt" | "auszug" => !article.excerpt.trim().is_empty(),
        "sources" | "quellen" => blocks::has_footnotes(blocks),
        "content" | "inhalt" => !article.content.trim().is_empty(),
        _ => false,
    }
}

pub fn validate_article(article: &Article, rules: &ChecklistRules) -> ChecklistResult {
    let blocks = article.blocks();
    let mut images = Vec::new();
    collect_images(&blocks, &mut images);

    let mut result = ChecklistResult::default();
    let mut required_seen = HashSet::new();
    for raw in &rules.required {
        let key = normalize_key(raw);
        if key.is_empty() || !required_seen.insert(key.clone()) {
            continue;
        }
        if !satisfied(article, &blocks, &images, &key) {
            result.missing.push(key);
        }
    }
    let mut hint_seen = HashSet::new();
    for raw in &rules.hints {
        let key = normalize_key(raw);
        if key.is_empty() || required_seen.contains(&key) || !hint_seen.insert(key.clone()) {
            continue;
        }
        if !satisfied(article, &blocks, &images, &key) {
            result.hints.push(key);
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_article() -> Article {
        Article {
            title: "Titel".into(),
            author_ids: vec![1],
            category_ids: vec![2],
            featured_media_id: 9,
            featured_image_alt: "Bild".into(),
            featured_image_credit: ImageCredit {
                creator: "Mara Klein".into(),
                origin: "Wikimedia Commons".into(),
                license: "CC BY-SA 4.0".into(),
                ..ImageCredit::default()
            },
            content: "<!-- wp:paragraph -->\n<p>Text</p>\n<!-- /wp:paragraph -->".into(),
            ..Article::default()
        }
    }

    #[test]
    fn credit_line_matches_the_concept() {
        let credit = ImageCredit {
            creator: "Name".into(),
            origin: "Wikimedia Commons".into(),
            license: "CC BY-SA 4.0".into(),
            ..ImageCredit::default()
        };
        assert_eq!(
            canonical_credit_line(&credit),
            "Foto: Name / Wikimedia Commons, CC BY-SA 4.0"
        );
        assert_eq!(canonical_credit_line(&ImageCredit::default()), "");
        assert_eq!(
            canonical_credit_line(&ImageCredit { origin: "Archiv".into(), ..ImageCredit::default() }),
            "Archiv"
        );
    }

    #[test]
    fn required_fields_pass_for_complete_article() {
        let article = sample_article();
        let result = validate_article(&article, &ChecklistRules::default());
        assert!(result.ok(), "{:?}", result.missing);
        assert_eq!(result.hints, vec!["excerpt", "sources"]);
    }

    #[test]
    fn missing_featured_image_and_credit_are_required() {
        let mut article = sample_article();
        article.featured_media_id = 0;
        article.featured_image_credit = ImageCredit::default();
        let result = validate_article(&article, &ChecklistRules::default());
        assert!(result.missing.contains(&"featured_image".to_string()));
    }

    #[test]
    fn inline_image_without_credit_is_reported() {
        let mut article = sample_article();
        article.content.push_str(
            "\n\n<!-- wp:image -->\n<figure class=\"wp-block-image\"><img src=\"a.png\" alt=\"\"/></figure>\n<!-- /wp:image -->",
        );
        let result = validate_article(&article, &ChecklistRules::default());
        assert!(result.missing.contains(&"image_credits".to_string()));
        assert!(result.hints.contains(&"alt_text".to_string()));
    }

    #[test]
    fn image_with_credit_and_alt_passes() {
        let mut article = sample_article();
        article.content.push_str(
            "\n\n<!-- wp:image -->\n<figure class=\"wp-block-image\"><img src=\"a.png\" alt=\"Szene\"/><figcaption>Text<span class=\"bildnachweis\">Foto: A / B, CC0</span></figcaption></figure>\n<!-- /wp:image -->",
        );
        let result = validate_article(&article, &ChecklistRules::default());
        assert!(result.ok(), "{:?}", result.missing);
        assert!(!result.hints.contains(&"alt_text".to_string()));
    }

    #[test]
    fn published_and_classic_articles_are_read_only() {
        let mut article = sample_article();
        assert!(article.is_editable_content());
        article.status = "publish".into();
        assert!(article.is_read_only());
        assert!(!article.is_editable_content());
        article.status = "draft".into();
        article.content = "<div class=\"elementor\">Alt</div>".into();
        assert!(!article.is_block_content());
        assert!(!article.is_editable_content());
    }

    #[test]
    fn rail_groups_have_labels() {
        for slug in RAIL_GROUPS {
            assert!(!rail_group_label(slug, false).is_empty());
            assert!(!rail_group_label(slug, true).is_empty());
        }
        assert_eq!(rail_group_label("draft", false), "In Arbeit");
        let catalog = vec![StatusOption { slug: "pending".into(), name: "Wartet auf Redaktion".into() }];
        assert_eq!(status_label_in("pending", &catalog, false), "Zur Prüfung", "standard slugs stay German");
        assert_eq!(status_label_in("custom_status", &[StatusOption { slug: "custom_status".into(), name: "Sonderstatus".into() }], false), "Sonderstatus");
        assert_eq!(status_label_in("publish", &catalog, false), "Veröffentlicht");
    }

    #[test]
    fn rules_can_be_changed() {
        let article = sample_article();
        let rules = ChecklistRules {
            required: vec!["title".into(), "excerpt".into()],
            hints: vec!["sources".into()],
        };
        let result = validate_article(&article, &rules);
        assert_eq!(result.missing, vec!["excerpt"]);
    }
}
