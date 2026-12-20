//! Details pane: excerpt, taxonomy, featured image and the submit checklist.

use super::*;
use crate::article::{canonical_credit_line, check_label, validate_article, Article};
use crate::blocks;
use crate::wp::Term;

pub type DetailsWidgets = (
    Entry,
    Entry,
    Entry,
    Entry,
    Entry,
    Entry,
    Entry,
    Entry,
    Label,
    Box,
);

pub fn build_details_pane() -> (gtk::ScrolledWindow, DetailsWidgets) {
    let column = Box::new(Orientation::Vertical, 10);
    column.set_margin_start(14);
    column.set_margin_end(14);
    column.set_margin_top(6);

    let heading = Label::new(Some(&tr("Beitragsdaten", "Article data")));
    heading.set_xalign(0.0);
    style(&heading, "pica-header-title");
    column.pack_start(&heading, false, false, 0);

    let excerpt_entry = Entry::new();
    column.pack_start(&field(&tr("Auszug", "Excerpt"), &excerpt_entry), false, false, 0);

    let categories_entry = Entry::new();
    categories_entry.set_placeholder_text(Some(&tr("Namen mit Komma", "Names, comma separated")));
    column.pack_start(
        &field(&tr("Kategorien", "Categories"), &categories_entry),
        false,
        false,
        0,
    );

    let tags_entry = Entry::new();
    tags_entry.set_placeholder_text(Some(&tr("Namen mit Komma", "Names, comma separated")));
    column.pack_start(&field(&tr("Schlagwörter", "Tags"), &tags_entry), false, false, 0);

    let authors_entry = Entry::new();
    authors_entry.set_placeholder_text(Some(&tr("Namen mit Komma", "Names, comma separated")));
    column.pack_start(&field(&tr("Autoren", "Authors"), &authors_entry), false, false, 0);

    let featured_entry = Entry::new();
    featured_entry.set_placeholder_text(Some(&tr("Medien-ID", "Media ID")));
    column.pack_start(
        &field(&tr("Beitragsbild (ID)", "Featured image (ID)"), &featured_entry),
        false,
        false,
        0,
    );

    let credit_creator = Entry::new();
    column.pack_start(
        &field(&tr("Bildnachweis: Urheber", "Credit: creator"), &credit_creator),
        false,
        false,
        0,
    );
    let credit_origin = Entry::new();
    column.pack_start(
        &field(&tr("Bildnachweis: Herkunft", "Credit: origin"), &credit_origin),
        false,
        false,
        0,
    );
    let credit_license = Entry::new();
    column.pack_start(
        &field(&tr("Bildnachweis: Lizenz", "Credit: license"), &credit_license),
        false,
        false,
        0,
    );
    let credit_line = Label::new(Some(""));
    credit_line.set_xalign(0.0);
    credit_line.set_line_wrap(true);
    style(&credit_line, "pica-card-meta");
    column.pack_start(&credit_line, false, false, 0);

    let check_title = Label::new(Some(&tr("Prüfung", "Check")));
    check_title.set_xalign(0.0);
    style(&check_title, "pica-header-title");
    column.pack_start(&check_title, false, false, 0);

    let checklist_box = Box::new(Orientation::Vertical, 4);
    column.pack_start(&checklist_box, false, false, 0);

    let scroll = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
    scroll.set_policy(PolicyType::Never, PolicyType::Automatic);
    scroll.add(&column);
    scroll.set_vexpand(true);
    column.show_all();
    scroll.show_all();
    (
        scroll,
        (
            excerpt_entry,
            categories_entry,
            tags_entry,
            authors_entry,
            featured_entry,
            credit_creator,
            credit_origin,
            credit_license,
            credit_line,
            checklist_box,
        ),
    )
}

pub fn ids_to_names_text(terms: &[Term], ids: &[i64]) -> String {
    ids.iter()
        .map(|id| {
            terms
                .iter()
                .find(|t| t.id == *id)
                .map(|t| t.name.clone())
                .unwrap_or_else(|| id.to_string())
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// Turn "Schule, Sport" into term ids. Unknown names are reported back so the
/// status bar can say what was ignored instead of silently dropping it.
pub fn names_to_ids(terms: &[Term], text: &str) -> (Vec<i64>, Vec<String>) {
    let mut ids = Vec::new();
    let mut unknown = Vec::new();
    for part in text.split(',') {
        let name = part.trim();
        if name.is_empty() {
            continue;
        }
        if let Ok(id) = name.parse::<i64>() {
            if !ids.contains(&id) {
                ids.push(id);
            }
            continue;
        }
        if let Some(term) = terms
            .iter()
            .find(|t| t.name.eq_ignore_ascii_case(name))
        {
            if !ids.contains(&term.id) {
                ids.push(term.id);
            }
        } else {
            unknown.push(name.to_string());
        }
    }
    (ids, unknown)
}

pub fn wire_details(app: &App) {
    {
        let app = app.clone();
        app.excerpt_entry.clone().connect_changed(move |entry| {
            if app.suppress.get() {
                return;
            }
            if let Some(record) = app.current.borrow_mut().as_mut() {
                record.article.excerpt = entry.text().to_string();
            }
            app.touch_edit();
            app.refresh_checklist();
        });
    }
    let term_wiring: [(Entry, fn(&mut Article, Vec<i64>), usize); 3] = [
        (app.categories_entry.clone(), |a, ids| a.category_ids = ids, 0),
        (app.tags_entry.clone(), |a, ids| a.tag_ids = ids, 1),
        (app.authors_entry.clone(), |a, ids| a.author_ids = ids, 2),
    ];
    for (entry, setter, which) in term_wiring {
        let app = app.clone();
        entry.connect_changed(move |entry| {
            if app.suppress.get() {
                return;
            }
            let text = entry.text().to_string();
            let (ids, unknown) = {
                let terms = app.terms.borrow();
                let list = match which {
                    0 => &terms.categories,
                    1 => &terms.tags,
                    _ => &terms.authors,
                };
                names_to_ids(list, &text)
            };
            if let Some(record) = app.current.borrow_mut().as_mut() {
                setter(&mut record.article, ids);
            }
            if !unknown.is_empty() {
                app.set_status(&format!(
                    "{}: {}",
                    tr("Unbekannt", "Unknown"),
                    unknown.join(", ")
                ));
            }
            app.touch_edit();
            app.refresh_checklist();
        });
    }
    {
        let app = app.clone();
        app.featured_entry.clone().connect_changed(move |entry| {
            if app.suppress.get() {
                return;
            }
            let value = entry.text().trim().parse::<i64>().unwrap_or(0);
            if let Some(record) = app.current.borrow_mut().as_mut() {
                record.article.featured_media_id = value;
            }
            app.touch_edit();
            app.refresh_checklist();
        });
    }
    for which in 0..3 {
        let entry = match which {
            0 => app.credit_creator.clone(),
            1 => app.credit_origin.clone(),
            _ => app.credit_license.clone(),
        };
        let app = app.clone();
        entry.connect_changed(move |entry| {
            if app.suppress.get() {
                return;
            }
            {
                let mut current = app.current.borrow_mut();
                if let Some(record) = current.as_mut() {
                    let text = entry.text().to_string();
                    match which {
                        0 => record.article.featured_image_credit.creator = text,
                        1 => record.article.featured_image_credit.origin = text,
                        _ => record.article.featured_image_credit.license = text,
                    }
                    let line = canonical_credit_line(&record.article.featured_image_credit);
                    app.credit_line.set_text(&line);
                }
            }
            app.touch_edit();
            app.refresh_checklist();
        });
    }
}

impl App {
    pub fn refresh_details_fields(&self) {
        let (article, terms) = {
            let current = self.current.borrow();
            let Some(record) = current.as_ref() else {
                return;
            };
            (record.article.clone(), self.terms.borrow().clone())
        };
        self.suppress.set(true);
        self.excerpt_entry.set_text(&article.excerpt);
        self.categories_entry
            .set_text(&ids_to_names_text(&terms.categories, &article.category_ids));
        self.tags_entry
            .set_text(&ids_to_names_text(&terms.tags, &article.tag_ids));
        self.authors_entry
            .set_text(&ids_to_names_text(&terms.authors, &article.author_ids));
        self.featured_entry
            .set_text(&article.featured_media_id.to_string());
        self.credit_creator
            .set_text(&article.featured_image_credit.creator);
        self.credit_origin
            .set_text(&article.featured_image_credit.origin);
        self.credit_license
            .set_text(&article.featured_image_credit.license);
        self.credit_line
            .set_text(&canonical_credit_line(&article.featured_image_credit));
        self.suppress.set(false);
        self.refresh_checklist();
    }

    pub fn refresh_checklist(&self) {
        for child in self.checklist_box.children() {
            self.checklist_box.remove(&child);
        }
        let Some(record) = self.current.borrow().clone() else {
            return;
        };
        let mut article = record.article.clone();
        article.content = blocks::serialize_blocks(&self.blocks.borrow());
        let result = validate_article(&article, &Default::default());
        let mut add_row = |text: String, class: &str| {
            let label = Label::new(Some(&text));
            label.set_xalign(0.0);
            label.set_line_wrap(true);
            style(&label, "pica-check-row");
            if !class.is_empty() {
                style(&label, class);
            }
            self.checklist_box.pack_start(&label, false, false, 0);
        };
        for key in &result.missing {
            add_row(
                format!(
                    "{}: {}",
                    tr("Pflicht fehlt", "Required missing"),
                    check_label(key, english())
                ),
                "missing",
            );
        }
        for key in &result.hints {
            add_row(
                format!("{}: {}", tr("Hinweis", "Hint"), check_label(key, english())),
                "hint",
            );
        }
        if result.ok() && result.hints.is_empty() {
            add_row(tr("Alles gesetzt", "Everything set"), "ok");
        }
        self.checklist_box.show_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn terms() -> Vec<Term> {
        vec![
            Term { id: 3, name: "Schule".into() },
            Term { id: 4, name: "Kultur".into() },
        ]
    }

    #[test]
    fn names_to_ids_matches_names_and_numbers() {
        let (ids, unknown) = names_to_ids(&terms(), "Schule, 9, kultur");
        assert_eq!(ids, vec![3, 9, 4]);
        assert!(unknown.is_empty());
    }

    #[test]
    fn unknown_names_are_reported() {
        let (ids, unknown) = names_to_ids(&terms(), "Schule, Sport");
        assert_eq!(ids, vec![3]);
        assert_eq!(unknown, vec!["Sport"]);
    }

    #[test]
    fn ids_to_text_falls_back_to_numbers() {
        assert_eq!(ids_to_names_text(&terms(), &[3, 9]), "Schule, 9");
        assert_eq!(ids_to_names_text(&terms(), &[]), "");
    }
}
