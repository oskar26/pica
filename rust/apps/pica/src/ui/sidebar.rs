//! Sidebar article list with search and status filters.

use super::*;
use crate::article::status_label;

impl App {
    pub fn refresh_sidebar(&self) {
        self.suppress.set(true);
        for child in self.list.children() {
            self.list.remove(&child);
        }
        let query = self.search.text().to_string().to_lowercase();
        let filter = self.filter.get();
        let active = self
            .current
            .borrow()
            .as_ref()
            .map(|c| c.article.local_id.clone());
        let records: Vec<DraftRecord> = self
            .drafts
            .borrow()
            .iter()
            .filter(|r| filter.matches(&r.article))
            .filter(|r| {
                if query.is_empty() {
                    return true;
                }
                let text = format!("{} {}", r.article.title, r.article.excerpt).to_lowercase();
                text.contains(&query)
            })
            .cloned()
            .collect();

        if records.is_empty() {
            let empty = Label::new(Some(&tr(
                "Keine Artikel in dieser Auswahl",
                "No articles in this view",
            )));
            empty.set_xalign(0.0);
            empty.set_margin_start(6);
            empty.set_margin_top(10);
            style(&empty, "pica-card-meta");
            let row = gtk::ListBoxRow::new();
            row.set_selectable(false);
            row.set_activatable(false);
            row.add(&empty);
            row.show_all();
            self.list.add(&row);
            self.suppress.set(false);
            return;
        }

        let mut selected_row = None;
        for record in records {
            let article = &record.article;
            let row = gtk::ListBoxRow::new();
            row.set_widget_name(&article.local_id);
            let card = Box::new(Orientation::Vertical, 3);
            style(&card, "pica-card");

            let title_text = if article.title.trim().is_empty() {
                tr("Ohne Titel", "Untitled")
            } else {
                article.title.clone()
            };
            let title = Label::new(Some(&title_text));
            title.set_xalign(0.0);
            title.set_ellipsize(gtk::pango::EllipsizeMode::End);
            style(&title, "pica-card-title");
            card.pack_start(&title, false, false, 0);

            let line = Box::new(Orientation::Horizontal, 6);
            let status_text = if article.remote_id <= 0 {
                tr("Nur lokal", "Local only")
            } else {
                status_label(&article.status, english())
            };
            let meta = Label::new(Some(&status_text));
            meta.set_xalign(0.0);
            meta.set_ellipsize(gtk::pango::EllipsizeMode::End);
            style(&meta, "pica-card-meta");
            line.pack_start(&meta, true, true, 0);

            if article.pending_upload && article.remote_id > 0 {
                let pending = Label::new(Some(&tr("wartet", "pending")));
                style(&pending, "pica-card-meta");
                line.pack_end(&pending, false, false, 0);
            }
            if article.online_changed {
                let changed = Label::new(Some(&tr("online geändert", "changed online")));
                style(&changed, "pica-card-meta");
                line.pack_end(&changed, false, false, 0);
            }
            card.pack_start(&line, false, false, 0);

            row.add(&card);
            row.show_all();
            self.list.add(&row);
            if active.as_deref() == Some(article.local_id.as_str()) {
                selected_row = Some(row);
            }
        }
        if let Some(row) = selected_row {
            self.list.select_row(Some(&row));
        }
        self.suppress.set(false);
    }
}
