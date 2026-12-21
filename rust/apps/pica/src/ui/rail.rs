//! Left rail (status groups, article cards) and right rail tabs.

use super::{btn, lbl, link_btn, spawn_result, text_entry, App};
use crate::article::{canonical_credit_line, check_label, rail_group_label, status_label_in, validate_article, Source, RAIL_GROUPS};
use crate::blocks;
use crate::diff;
use crate::i18n::{english, tr};
use crate::wp::{MediaItem, Term, WpClient};
use finn_ui::gtk::{
    self, glib, prelude::*, Align, Box, CheckButton, Entry, Label, ListBoxRow, Orientation, TextView,
};
use finn_ui::style;
use std::cell::RefCell;
use std::rc::Rc;

impl App {
    pub fn group_articles(&self, group: &str) -> Vec<crate::article::Article> {
        self.drafts
            .borrow()
            .iter()
            .map(|d| d.article.clone())
            .filter(|a| a.status == group)
            .collect()
    }

    pub fn refresh_sidebar(&self) {
        self.suppress.set(true);
        // Header identity
        let site = self.site_name();
        self.site_lbl.set_text(&site);
        let host = if self.preview {
            "deine-zeitung.de".to_string()
        } else {
            self.client.borrow().site_url().to_string()
        };
        self.host_lbl.set_text(&host.replace("https://", "").replace("http://", ""));
        let acc = self.account_name();
        self.account_name.set_text(&acc);
        self.account_role.set_text(&self.account_role());
        let initials: String = acc
            .split_whitespace()
            .filter_map(|w| w.chars().next())
            .take(2)
            .collect::<String>()
            .to_uppercase();
        self.avatar_lbl.set_text(if initials.is_empty() { "P" } else { &initials });
        self.signout_btn.set_visible(!self.preview);

        // Status groups with counts
        for child in self.status_box.children() {
            self.status_box.remove(&child);
        }
        let selected_group = self.group.borrow().clone();
        let all: Vec<crate::article::Article> =
            self.drafts.borrow().iter().map(|d| d.article.clone()).collect();
        for slug in RAIL_GROUPS.iter() {
            let count = all.iter().filter(|a| a.status == *slug).count();
            let row = Box::new(Orientation::Horizontal, 6);
            row.set_margin_start(2);
            row.set_margin_end(2);
            let name = lbl(&rail_group_label(slug, english()), "pica-status-name");
            let count_lbl = lbl(&count.to_string(), "pica-status-count");
            row.pack_start(&name, true, true, 0);
            row.pack_end(&count_lbl, false, false, 0);
            let b = gtk::Button::new();
            b.add(&row);
            b.set_focus_on_click(false);
            style(&b, "pica-status-btn");
            if selected_group == *slug {
                b.style_context().add_class("active");
            }
            let app = self.clone();
            let slug = slug.to_string();
            b.connect_clicked(move |_| {
                *app.group.borrow_mut() = slug.clone();
                app.refresh_sidebar();
            });
            b.show_all();
            self.status_box.pack_start(&b, false, false, 0);
        }

        // Article cards for the selected group and search text.
        for child in self.article_list.children() {
            self.article_list.remove(&child);
        }
        let raw_query = self.search.text().to_string();
        let needle = if raw_query == tr("Artikel suchen", "Search articles") {
            String::new()
        } else {
            raw_query.to_lowercase()
        };
        let articles: Vec<crate::article::Article> = all
            .iter()
            .filter(|a| self.preview || a.status == selected_group)
            .filter(|a| {
                needle.is_empty()
                    || format!("{} {}", a.title, a.excerpt).to_lowercase().contains(&needle)
            })
            .cloned()
            .collect();
        if articles.is_empty() {
            let empty = lbl(
                &tr("Keine Artikel in diesem Status", "No articles in this status"),
                "pica-empty",
            );
            empty.set_margin_start(6);
            empty.set_margin_top(8);
            let row = ListBoxRow::new();
            row.set_selectable(false);
            row.set_activatable(false);
            row.add(&empty);
            row.show_all();
            self.article_list.add(&row);
            self.suppress.set(false);
            return;
        }
        let current_id = self
            .current
            .borrow()
            .as_ref()
            .map(|r| r.article.local_id.clone());
        let mut selected_row = None;
        for article in articles {
            let row = ListBoxRow::new();
            row.set_widget_name(&article.local_id);
            let card = Box::new(Orientation::Vertical, 3);
            style(&card, "pica-acard");
            let top = Box::new(Orientation::Horizontal, 6);
            let title_text = if article.title.trim().is_empty() {
                tr("Ohne Titel", "Untitled").to_string()
            } else {
                article.title.clone()
            };
            let title = lbl(&title_text, "pica-acard-title");
            title.set_ellipsize(gtk::pango::EllipsizeMode::End);
            let (chip_text, chip_class) = if article.is_read_only() || !article.is_block_content() {
                (tr("Nur lesen", "Read only"), "neutral")
            } else if article.pending_upload && article.remote_id > 0 {
                (tr("Wartet", "Waiting"), "orange")
            } else if article.remote_id <= 0 {
                (tr("Entwurf", "Draft"), "neutral")
            } else {
                (status_label_in(&article.status, &self.cat.borrow().statuses, english()), "neutral")
            };
            let chip = lbl(&chip_text, "pica-badge");
            style(&chip, chip_class);
            top.pack_start(&title, true, true, 0);
            card.pack_start(&top, false, false, 0);
            let category = self.category_name(&article);
            let local_save = self
                .drafts
                .borrow()
                .iter()
                .find(|d| d.article.local_id == article.local_id)
                .map(|d| d.last_local_save)
                .unwrap_or(0);
            let time = crate::ui::time_hhmm(&article.last_remote_modified, local_save);
            let meta = match (category.is_empty(), time.is_empty()) {
                (true, true) => String::new(),
                (true, false) => time,
                (false, true) => category,
                (false, false) => format!("{category} · {time}"),
            };
            let meta_row = Box::new(Orientation::Horizontal, 8);
            let meta_lbl = lbl(&meta, "pica-acard-meta");
            meta_lbl.set_ellipsize(gtk::pango::EllipsizeMode::End);
            meta_lbl.set_hexpand(true);
            let chip = chip;
            meta_row.pack_start(&meta_lbl, true, true, 0);
            meta_row.pack_end(&chip, false, false, 0);
            if article.is_read_only() || !article.is_block_content() {
                let lock = crate::ui::lock_icon();
                meta_row.pack_end(&lock, false, false, 0);
            }
            card.pack_start(&meta_row, false, false, 0);
            if !article.is_block_content() || article.read_only {
                let note = lbl(
                    &tr(
                        "Layout aus Elementor. Bitte im Browser bearbeiten.",
                        "Elementor layout. Edit in the browser.",
                    ),
                    "pica-acard-note",
                );
                note.set_line_wrap(true);
                note.set_max_width_chars(28);
                note.set_lines(2);
                note.set_ellipsize(gtk::pango::EllipsizeMode::End);
                card.pack_start(&note, false, false, 0);
            }
            row.add(&card);
            row.show_all();
            self.article_list.add(&row);
            if current_id.as_deref() == Some(article.local_id.as_str()) {
                selected_row = Some(row);
            }
        }
        if let Some(row) = selected_row {
            self.article_list.select_row(Some(&row));
        }
        self.suppress.set(false);
    }

    fn category_name(&self, article: &crate::article::Article) -> String {
        article
            .category_ids
            .iter()
            .find_map(|id| {
                self.cat
                    .borrow()
                    .categories
                    .iter()
                    .find(|t| t.id == *id)
                    .map(|t| t.name.clone())
            })
            .unwrap_or_default()
    }

    pub fn refresh_tab(&self) {
        let missing = self
            .current_article()
            .map(|a| {
                let mut a = a;
                a.content = blocks::serialize_blocks(&self.blocks.borrow());
                validate_article(&a, &Default::default()).missing.len()
            })
            .unwrap_or(0);
        let labels = [
            tr("Beitrag", "Post"),
            tr("Quellen", "Sources"),
            tr("Prüfen", "Check"),
            tr("Notizen", "Notes"),
            tr("Versionen", "Revisions"),
        ];
        for (i, label) in labels.iter().enumerate() {
            if let Some(l) = self.tab_labels.get(i) {
                l.set_text(label);
            }
            if let Some(badge) = self.tab_badges.get(i) {
                if i == 2 {
                    badge.set_text(&missing.to_string());
                    badge.set_visible(missing > 0);
                } else {
                    badge.set_visible(false);
                }
            }
        }
        for child in self.tab_box.children() {
            self.tab_box.remove(&child);
        }
        match self.tab.get() {
            0 => self.build_beitrag_tab(),
            1 => self.build_quellen_tab(),
            2 => self.build_pruefen_tab(),
            3 => self.build_notizen_tab(),
            _ => self.build_versionen_tab(),
        }
        self.tab_box.show_all();
    }

    fn section(&self, title: &str) -> Box {
        let col = Box::new(Orientation::Vertical, 8);
        col.pack_start(&lbl(title, "pica-rail-heading"), false, false, 0);
        col
    }

    fn rail_divider(&self) -> Box {
        let line = Box::new(Orientation::Vertical, 0);
        style(&line, "pica-rail-divider");
        line.set_size_request(-1, 1);
        line
    }

    fn build_beitrag_tab(&self) {
        let Some(article) = self.current_article() else { return };
        let editable = article.is_editable_content();
        // Beitragsbild
        let img = self.section(&tr("Beitragsbild", "Featured image"));
        let media = self
            .cat
            .borrow()
            .media
            .iter()
            .find(|m| m.id == article.featured_media_id)
            .cloned();
        let has_image = article.featured_media_id > 0;
        let frame = Box::new(Orientation::Vertical, 0);
        style(&frame, "pica-imageframe");
        frame.set_size_request(-1, 132);
        frame.set_hexpand(true);
        frame.set_halign(Align::Fill);
        if has_image {
            if let Some(m) = media.as_ref() {
                let frame_ref = frame.clone();
                let url = m.url.clone();
                let app_thumb = self.clone();
                glib::idle_add_local_once(move || {
                    app_thumb.attach_thumbnail_cover(&frame_ref, &url, 266, 130);
                });
            }
        } else {
            let ph_box = Box::new(Orientation::Vertical, 4);
            ph_box.set_halign(Align::Center);
            ph_box.set_valign(Align::Center);
            let icon = lbl("▣", "pica-imageframe-icon");
            icon.set_halign(Align::Center);
            let ph = lbl(&tr("Kein Beitragsbild", "No featured image"), "pica-hint");
            ph.set_halign(Align::Center);
            ph_box.pack_start(&icon, false, false, 0);
            ph_box.pack_start(&ph, false, false, 0);
            frame.pack_start(&ph_box, true, true, 0);
        }
        img.pack_start(&frame, false, false, 0);
        let credit = canonical_credit_line(&article.featured_image_credit);
        let credit_row = Box::new(Orientation::Horizontal, 10);
        let credit_text = if credit.is_empty() {
            tr("Kein Bildnachweis", "No image credit")
        } else {
            credit.clone()
        };
        let credit_lbl = lbl(&credit_text, "pica-hint");
        credit_lbl.set_ellipsize(gtk::pango::EllipsizeMode::End);
        credit_lbl.set_hexpand(true);
        credit_row.pack_start(&credit_lbl, true, true, 0);
        if editable {
            if has_image {
                let edit = btn(&tr("Ändern", "Change"), "pica-link");
                let app = self.clone();
                edit.connect_clicked(move |_| app.open_image_dialog(None));
                credit_row.pack_end(&edit, false, false, 0);
            }
            let pick = btn(&tr("Bild wählen", "Choose image"), "pica-link");
            let app = self.clone();
            pick.connect_clicked(move |_| app.open_media_picker(None));
            credit_row.pack_end(&pick, false, false, 0);
        }
        img.pack_start(&credit_row, false, false, 0);
        if !credit.is_empty() && article.featured_media_id > 0 {
            img.pack_start(
                &lbl(
                    &tr(
                        "Bildnachweis in der Mediathek gespeichert.",
                        "Image credit saved in the media library.",
                    ),
                    "pica-ok-text",
                ),
                false,
                false,
                0,
            );
        } else if article.featured_image_credit.creator.is_empty() && article.featured_media_id > 0 {
            img.pack_start(
                &lbl(&tr("Bildnachweis fehlt (Pflicht).", "Image credit missing (required)."), "pica-warn-text"),
                false,
                false,
                0,
            );
        }
        self.tab_box.pack_start(&img, false, false, 0);
        self.tab_box.pack_start(&self.rail_divider(), false, false, 0);

        // Autoren
        let authors = self.section(&tr("Autoren", "Authors"));
        let ids: Vec<i64> = if article.ppma_authors.is_empty() {
            article.author_ids.clone()
        } else {
            article.ppma_authors.clone()
        };
        for author_id in ids.iter().copied() {
            let row = Box::new(Orientation::Horizontal, 4);
            style(&row, "pica-author-row");
            row.set_hexpand(true);
            if editable {
                let handle = btn("◇", "pica-handle-btn");
                handle.set_tooltip_text(Some(&tr("Verschieben", "Move")));
                let pop = gtk::Popover::new(Some(&handle));
                style(&pop, "pica-popover");
                let pbox = Box::new(Orientation::Vertical, 2);
                pbox.set_margin_start(6);
                pbox.set_margin_end(6);
                pbox.set_margin_top(6);
                pbox.set_margin_bottom(6);
                let up = btn(&tr("Nach oben", "Move up"), "pica-toolbar-btn");
                up.set_halign(Align::Fill);
                let app = self.clone();
                let pop_up = pop.clone();
                up.connect_clicked(move |_| {
                    pop_up.popdown();
                    app.move_author(author_id, true);
                });
                let down = btn(&tr("Nach unten", "Move down"), "pica-toolbar-btn");
                down.set_halign(Align::Fill);
                let app = self.clone();
                let pop_down = pop.clone();
                down.connect_clicked(move |_| {
                    pop_down.popdown();
                    app.move_author(author_id, false);
                });
                pbox.pack_start(&up, false, false, 0);
                pbox.pack_start(&down, false, false, 0);
                pop.add(&pbox);
                let pop_ref = pop.clone();
                handle.connect_clicked(move |_| pop_ref.popup());
                row.pack_start(&handle, false, false, 0);
            } else {
                row.pack_start(&lbl("◇", "pica-handle-btn"), false, false, 0);
            }
            let name = self
                .cat
                .borrow()
                .authors
                .iter()
                .find(|t| t.id == author_id)
                .map(|t| t.name.clone())
                .unwrap_or_else(|| format!("Autor {author_id}"));
            let label = lbl(&name, "pica-author-name");
            label.set_hexpand(true);
            label.set_ellipsize(gtk::pango::EllipsizeMode::End);
            row.pack_start(&label, true, true, 0);
            if editable {
                let remove = btn("✕", "pica-x-btn");
                let app = self.clone();
                remove.connect_clicked(move |_| app.remove_author(author_id));
                row.pack_end(&remove, false, false, 0);
                let self_id = if self.preview {
                    self.cat
                        .borrow()
                        .authors
                        .iter()
                        .find(|a| a.name == "Name Eins")
                        .map(|a| a.id)
                } else {
                    self.client.borrow().user().map(|u| u.id)
                };
                if self_id == Some(author_id) {
                    row.pack_end(&lbl(&tr("du", "you"), "pica-du"), false, false, 0);
                }
            }
            authors.pack_start(&row, false, false, 0);
        }
        if editable {
            let add = link_btn(&format!("+ {}", tr("Autor hinzufügen", "Add author")), "pica-link");
            add.set_halign(Align::Start);
            let app = self.clone();
            add.connect_clicked(move |_| app.pick_author());
            authors.pack_start(&add, false, false, 0);
        }
        self.tab_box.pack_start(&authors, false, false, 0);
        self.tab_box.pack_start(&self.rail_divider(), false, false, 0);

        // Kategorien
        self.taxonomy_section(
            &tr("Kategorien", "Categories"),
            &article.category_ids,
            &self.cat.borrow().categories.clone(),
            editable,
            "Kategorie",
            |app, id| app.remove_taxonomy(0, id),
            |app| app.pick_taxonomy(0),
            "",
        );
        self.tab_box.pack_start(&self.rail_divider(), false, false, 0);
        // Serie
        let series_hint = if article.series_ids.is_empty() {
            String::new()
        } else {
            tr("Teilnummer: nur im Browser bearbeitbar.", "Part number: edit in the browser.")
        };
        self.taxonomy_section(
            &tr("Serie", "Series"),
            &article.series_ids,
            &self.cat.borrow().series.clone(),
            editable,
            "Serie",
            |app, id| app.remove_taxonomy(2, id),
            |app| app.pick_taxonomy(2),
            &series_hint.as_str(),
        );
        self.tab_box.pack_start(&self.rail_divider(), false, false, 0);
        // Schlagwörter
        self.taxonomy_section(
            &tr("Schlagwörter", "Tags"),
            &article.tag_ids,
            &self.cat.borrow().tags.clone(),
            editable,
            "Schlagwort",
            |app, id| app.remove_taxonomy(1, id),
            |app| app.pick_taxonomy(1),
            "",
        );
        self.tab_box.pack_start(&self.rail_divider(), false, false, 0);

        // Auszug
        let excerpt = self.section(&tr("Auszug", "Excerpt"));
        let (overlay, view) = crate::ui::text_area_with_placeholder(
            &tr("Ein bis zwei Sätze für die Übersicht", "One or two sentences for the overview"),
            "pica-textarea",
            240,
            84,
        );
        overlay.set_hexpand(true);
        view.set_sensitive(editable);
        if let Some(buffer) = view.buffer() {
            buffer.set_text(&article.excerpt);
            let app = self.clone();
            buffer.connect_changed(move |b| {
                if app.suppress.get() {
                    return;
                }
                let (s, e) = b.bounds();
                let text = b.text(&s, &e, true).map(|g| g.to_string()).unwrap_or_default();
                if let Some(mut a) = app.current_article() {
                    a.excerpt = text;
                    app.set_article(a);
                }
                app.touch_edit();
            });
        }
        excerpt.pack_start(&overlay, false, false, 0);
        self.tab_box.pack_start(&excerpt, false, false, 0);
    }

    #[allow(clippy::too_many_arguments)]
    fn taxonomy_section(
        &self,
        title: &str,
        ids: &[i64],
        catalog: &[Term],
        editable: bool,
        add_label: &str,
        remove: fn(&App, i64),
        pick: fn(&App),
        hint: &str,
    ) {
        let sec = Box::new(Orientation::Vertical, 6);
        let head = Box::new(Orientation::Horizontal, 8);
        head.pack_start(&lbl(title, "pica-rail-heading"), true, true, 0);
        if editable {
            let add = link_btn(&format!("+ {add_label}"), "pica-link");
            let app = self.clone();
            add.connect_clicked(move |_| pick(&app));
            head.pack_end(&add, false, false, 0);
        }
        sec.pack_start(&head, false, false, 0);
        for id in ids {
            let chip = Box::new(Orientation::Horizontal, 2);
            style(&chip, "pica-chip");
            chip.set_halign(Align::Start);
            let name = catalog
                .iter()
                .find(|t| t.id == *id)
                .map(|t| t.name.clone())
                .unwrap_or_else(|| format!("Eintrag {id}"));
            let label = lbl(&name, "pica-chip-label");
            chip.pack_start(&label, false, false, 0);
            if editable {
                let rm = btn("✕", "pica-chip-x");
                let app = self.clone();
                let id = *id;
                rm.connect_clicked(move |_| remove(&app, id));
                chip.pack_end(&rm, false, false, 0);
            }
            sec.pack_start(&chip, false, false, 0);
        }
        if !hint.is_empty() {
            let h = lbl(hint, "pica-hint");
            h.set_line_wrap(true);
            sec.pack_start(&h, false, false, 0);
        }
        self.tab_box.pack_start(&sec, false, false, 0);
    }

    fn build_quellen_tab(&self) {
        let Some(article) = self.current_article() else { return };
        let editable = article.is_editable_content();
        let toggle = CheckButton::with_label(&tr(
            "Quellenliste im Artikel anzeigen",
            "Show source list in the article",
        ));
        toggle.set_active(article.show_source_list);
        let app = self.clone();
        toggle.connect_toggled(move |c| {
            if !app.suppress.get() {
                app.toggle_source_list(c.is_active());
            }
        });
        self.tab_box.pack_start(&toggle, false, false, 0);
        if article.sources.is_empty() {
            self.tab_box.pack_start(
                &lbl(
                    &tr("Noch keine Quellen angelegt.", "No sources yet."),
                    "pica-empty",
                ),
                false,
                false,
                0,
            );
        }
        for (index, source) in article.sources.iter().enumerate() {
            let card = Box::new(Orientation::Vertical, 3);
            style(&card, "pica-row-box");
            card.pack_start(&lbl(&source.title, "pica-acard-title"), false, false, 0);
            let mut meta = String::new();
            if !source.who.is_empty() {
                meta.push_str(&source.who);
            }
            if !source.retrieved.is_empty() {
                if !meta.is_empty() {
                    meta.push_str(", ");
                }
                meta.push_str(&format!("{} {}", tr("abgerufen am", "retrieved"), source.retrieved));
            }
            if !source.link.is_empty() {
                if !meta.is_empty() {
                    meta.push_str(", ");
                }
                meta.push_str(&source.link);
            }
            if !meta.is_empty() {
                let ml = lbl(&meta, "pica-acard-meta");
                ml.set_line_wrap(true);
                card.pack_start(&ml, false, false, 0);
            }
            let row = Box::new(Orientation::Horizontal, 6);
            if editable {
                let edit = btn(&tr("Bearbeiten", "Edit"), "pica-link");
                let app = self.clone();
                edit.connect_clicked(move |_| app.open_source_dialog(Some(index)));
                let foot = btn(&tr("Als Fußnote", "As footnote"), "pica-link");
                let app = self.clone();
                foot.connect_clicked(move |_| {
                    let block = app.active_block.get();
                    app.insert_superscript(block, &format!("{}", index + 1));
                    app.set_status(&tr("Fußnote eingefügt", "Footnote inserted"));
                });
                row.pack_start(&edit, false, false, 0);
                row.pack_start(&foot, false, false, 0);
            }
            card.pack_start(&row, false, false, 0);
            self.tab_box.pack_start(&card, false, false, 0);
        }
        if editable {
            let add = link_btn(&format!("+ {}", tr("Quelle", "Source")), "pica-link");
            let app = self.clone();
            add.connect_clicked(move |_| app.open_source_dialog(None));
            self.tab_box.pack_start(&add, false, false, 0);
        }
    }

    fn build_pruefen_tab(&self) {
        let Some(mut article) = self.current_article() else { return };
        article.content = blocks::serialize_blocks(&self.blocks.borrow());
        let result = validate_article(&article, &Default::default());
        let required_ok = [
            ("title", !article.title.trim().is_empty()),
            ("author", !article.author_ids.is_empty() || !article.ppma_authors.is_empty()),
            ("category", !article.category_ids.is_empty()),
            ("featured_image", article.featured_media_id > 0),
            ("image_credits", !result.missing.contains(&"image_credits".to_string())),
        ];
        for (key, ok) in required_ok {
            let text = format!(
                "{}: {}",
                check_label(key, english()),
                if ok { tr("gesetzt", "set") } else { tr("fehlt (Pflicht)", "missing (required)") }
            );
            if ok {
                let item = lbl(&format!("✓ {text}"), "pica-check ok");
                self.tab_box.pack_start(&item, false, false, 0);
            } else {
                let b = gtk::Button::new();
                b.set_focus_on_click(false);
                let l = Label::new(Some(&format!("• {text}")));
                l.set_xalign(0.0);
                l.set_line_wrap(true);
                style(&l, "pica-check missing");
                b.add(&l);
                style(&b, "pica-listitem");
                style(&b, "pica-check-btn");
                let app = self.clone();
                let key = key.to_string();
                b.connect_clicked(move |_| match key.as_str() {
                    "featured_image" | "image_credits" => app.open_image_dialog(None),
                    "category" => {
                        app.set_tab(0);
                        app.pick_taxonomy(0);
                    }
                    "author" => {
                        app.set_tab(0);
                        app.pick_author();
                    }
                    _ => app.set_tab(0),
                });
                self.tab_box.pack_start(&b, false, false, 0);
            }
        }
        for key in &result.hints {
            let item = lbl(
                &format!("• {}: {}", check_label(key, english()), tr("offen (Hinweis)", "open (hint)")),
                "pica-check hint",
            );
            item.set_line_wrap(true);
            self.tab_box.pack_start(&item, false, false, 0);
        }
        let recheck = btn(&tr("Jetzt prüfen", "Check now"), "pica-ghost");
        let app = self.clone();
        recheck.connect_clicked(move |_| app.check_and_submit(false));
        self.tab_box.pack_start(&recheck, false, false, 0);
    }

    fn build_notizen_tab(&self) {
        let Some(article) = self.current_article() else { return };
        if !self.signed_in() {
            self.tab_box.pack_start(
                &lbl(
                    &tr("Notizen brauchen eine Verbindung zu WordPress.", "Notes need a WordPress connection."),
                    "pica-empty",
                ),
                false,
                false,
                0,
            );
            return;
        }
        let notes = self.notes.borrow().clone();
        if notes.is_empty() {
            self.tab_box.pack_start(
                &lbl(&tr("Noch keine Notizen.", "No notes yet."), "pica-empty"),
                false,
                false,
                0,
            );
        }
        let mut root_ids: Vec<i64> = notes.iter().filter(|n| n.parent == 0).map(|n| n.id).collect();
        for note in notes.iter().filter(|n| n.parent != 0) {
            if !root_ids.contains(&note.parent) {
                root_ids.push(note.id);
            }
        }
        let mut opened_one = false;
        for root_id in root_ids {
            let Some(note) = notes.iter().find(|n| n.id == root_id) else { continue };
            let replies: Vec<_> = notes.iter().filter(|n| n.parent == root_id).cloned().collect();
            let card = Box::new(Orientation::Vertical, 6);
            style(&card, "pica-note-card");
            let mut text_value = note.text.clone();
            if !note.author.trim().is_empty()
                && !text_value.starts_with(&format!("{}:", note.author))
                && note.parent == 0
            {
                text_value = format!("{}: {}", note.author, text_value);
            }
            let text = lbl(&text_value, "pica-note-text");
            text.set_line_wrap(true);
            card.pack_start(&text, false, false, 0);
            let meta_row = Box::new(Orientation::Horizontal, 8);
            meta_row.pack_start(
                &lbl(&tr("Absatz 2", "Paragraph 2"), "pica-hit"),
                true,
                true,
                0,
            );
            if note.resolved {
                meta_row.pack_end(
                    &lbl(&tr("Erledigt", "Resolved"), "pica-badge green"),
                    false,
                    false,
                    0,
                );
            }
            card.pack_start(&meta_row, false, false, 0);
            for reply in &replies {
                let rep_box = Box::new(Orientation::Vertical, 1);
                rep_box.pack_start(&lbl(&reply.author, "pica-hint"), false, false, 0);
                let rtext = lbl(&reply.text, "pica-acard-meta");
                rtext.set_line_wrap(true);
                rep_box.pack_start(&rtext, false, false, 0);
                card.pack_start(&rep_box, false, false, 0);
            }
            let links = Box::new(Orientation::Horizontal, 12);
            let reply_link = btn(&tr("Antworten", "Reply"), "pica-link");
            let resolve_label = if note.resolved {
                tr("Wieder öffnen", "Reopen")
            } else {
                tr("Erledigt", "Resolve")
            };
            let resolve = btn(&resolve_label, "pica-link");
            links.pack_start(&reply_link, false, false, 0);
            links.pack_start(&resolve, false, false, 0);
            card.pack_start(&links, false, false, 0);

            let revealer = gtk::Revealer::new();
            revealer.set_transition_type(gtk::RevealerTransitionType::None);
            let auto_open = self.preview && !opened_one;
            revealer.set_reveal_child(auto_open);
            if auto_open {
                opened_one = true;
            }
            let composer = Box::new(Orientation::Vertical, 6);
            let (overlay, view) = crate::ui::text_area_with_placeholder(
                &tr("Antwort an die Redaktion", "Reply to the editors"),
                "pica-textarea",
                238,
                64,
            );
            composer.pack_start(&overlay, false, false, 0);
            let btn_row = Box::new(Orientation::Horizontal, 8);
            let send = btn(&tr("Antwort senden", "Send reply"), "pica-ghost");
            send.set_size_request(-1, 28);
            send.set_sensitive(false);
            let cancel = btn(&tr("Abbrechen", "Cancel"), "pica-ghost");
            cancel.set_size_request(-1, 28);
            btn_row.pack_start(&send, false, false, 0);
            btn_row.pack_start(&cancel, false, false, 0);
            composer.pack_start(&btn_row, false, false, 0);
            let hint = lbl(
                &tr("Eine Antwort braucht einen Text.", "A reply needs some text."),
                "pica-hint",
            );
            composer.pack_start(&hint, false, false, 0);
            revealer.add(&composer);
            card.pack_start(&revealer, false, false, 0);

            {
                let revealer = revealer.clone();
                let view_ref = view.clone();
                reply_link.connect_clicked(move |_| {
                    let open = !revealer.reveals_child();
                    revealer.set_reveal_child(open);
                    if open {
                        view_ref.grab_focus();
                    }
                });
            }
            {
                let revealer = revealer.clone();
                cancel.connect_clicked(move |_| revealer.set_reveal_child(false));
            }
            {
                let send_ref = send.clone();
                let hint_ref = hint.clone();
                if let Some(buffer) = view.buffer() {
                    buffer.connect_changed(move |b| {
                        let (s, e) = b.bounds();
                        let text = b.text(&s, &e, false).map(|g| g.to_string()).unwrap_or_default();
                        let empty = text.trim().is_empty();
                        send_ref.set_sensitive(!empty);
                        hint_ref.set_visible(empty);
                    });
                }
            }
            {
                let app = self.clone();
                let post_id = article.remote_id;
                let note_id = note.id;
                let view_ref = view.clone();
                send.connect_clicked(move |_| {
                    let Some(buffer) = view_ref.buffer() else { return };
                    let (s, e) = buffer.bounds();
                    let text = buffer.text(&s, &e, true).map(|g| g.to_string()).unwrap_or_default();
                    if text.trim().is_empty() {
                        return;
                    }
                    buffer.set_text("");
                    app.send_note_async(post_id, Some(note_id), text.trim());
                });
            }
            if article.remote_id > 0 {
                let app = self.clone();
                let note_id = note.id;
                let resolved_now = note.resolved;
                resolve.connect_clicked(move |_| {
                    app.set_note_resolved_async(note_id, !resolved_now);
                });
            } else {
                resolve.set_sensitive(false);
            }
            self.tab_box.pack_start(&card, false, false, 0);
        }
        if article.remote_id > 0 {
            let sep = gtk::Separator::new(Orientation::Horizontal);
            style(&sep, "pica-hairline");
            self.tab_box.pack_start(&sep, false, false, 0);
            self.tab_box.pack_start(&lbl(&tr("Neue Notiz", "New note"), "pica-rail-heading"), false, false, 0);
            let active_row = self.active_block.get() + 1;
            self.tab_box.pack_start(
                &lbl(&format!("{} {}", tr("Block", "Block"), active_row), "pica-block-kind"),
                false,
                false,
                0,
            );
            let (overlay, view) = crate::ui::text_area_with_placeholder(
                &tr("Notiz an die Redaktion", "Note to the editors"),
                "pica-textarea",
                238,
                74,
            );
            self.tab_box.pack_start(&overlay, false, false, 0);
            let create = btn(&tr("Notiz anlegen", "Create note"), "pica-ghost");
            create.set_hexpand(true);
            create.set_size_request(-1, 28);
            create.set_sensitive(false);
            let app = self.clone();
            let post_id = article.remote_id;
            let view_ref = view.clone();
            create.connect_clicked(move |_| {
                let Some(buffer) = view_ref.buffer() else { return };
                let (s, e) = buffer.bounds();
                let text = buffer.text(&s, &e, true).map(|g| g.to_string()).unwrap_or_default();
                if text.trim().is_empty() {
                    return;
                }
                buffer.set_text("");
                app.send_note_async(post_id, None, text.trim());
            });
            if let Some(buffer) = view.buffer() {
                let create_ref = create.clone();
                buffer.connect_changed(move |b| {
                    let (s, e) = b.bounds();
                    let text = b.text(&s, &e, false).map(|g| g.to_string()).unwrap_or_default();
                    create_ref.set_sensitive(!text.trim().is_empty());
                });
            }
            self.tab_box.pack_start(&create, false, false, 0);
        }
    }

    fn build_versionen_tab(&self) {
        let Some(article) = self.current_article() else { return };
        let revisions = self.revisions.borrow().clone();
        self.tab_box.pack_start(
            &lbl(&tr("Versionen", "Revisions"), "pica-rail-heading"),
            false,
            false,
            0,
        );
        let status_line = if revisions.is_empty() {
            tr("Keine Revisionen geladen.", "No revisions loaded.")
        } else {
            format!(
                "{} {}.",
                revisions.len(),
                tr("Revisionen geladen", "revisions loaded")
            )
        };
        self.tab_box.pack_start(&lbl(&status_line, "pica-hint"), false, false, 0);
        if revisions.is_empty() {
            self.tab_box.pack_start(
                &lbl(
                    &tr(
                        "Sobald WordPress eine ältere Fassung kennt, erscheint sie hier.",
                        "As soon as WordPress knows an earlier version, it appears here.",
                    ),
                    "pica-empty",
                ),
                false,
                false,
                0,
            );
            return;
        }
        let mut selected_id = self.compare_rev.get();
        if selected_id == 0 && self.preview {
            if let Some(first) = revisions.first() {
                selected_id = first.id;
                self.compare_rev.set(first.id);
            }
        }
        let selected = revisions.iter().find(|r| r.id == selected_id).cloned();
        if article.is_editable_content() && article.remote_id > 0 {
            if let Some(sel) = selected.as_ref() {
                let restore = btn(&tr("Wiederherstellen", "Restore"), "pica-danger-btn");
                restore.set_hexpand(true);
                restore.set_size_request(-1, 32);
                let app = self.clone();
                let rev_clone = sel.clone();
                restore.connect_clicked(move |_| app.restore_revision(&rev_clone));
                self.tab_box.pack_start(&restore, false, false, 0);
            }
        } else {
            self.tab_box.pack_start(
                &lbl(
                    &tr(
                        "Wiederherstellen braucht einen bearbeitbaren Artikel mit WordPress-Verbindung.",
                        "Restoring needs an editable article with a WordPress connection.",
                    ),
                    "pica-hint",
                ),
                false,
                false,
                0,
            );
        }
        for rev in revisions.iter() {
            let card_btn = gtk::Button::new();
            card_btn.set_focus_on_click(false);
            style(&card_btn, "pica-revision-row");
            if rev.id == selected_id {
                card_btn.style_context().add_class("selected");
            }
            let inner = Box::new(Orientation::Vertical, 1);
            inner.set_margin_start(10);
            inner.set_margin_end(10);
            inner.set_margin_top(6);
            inner.set_margin_bottom(6);
            let title = if rev.title.trim().is_empty() {
                format!("Revision {}", rev.id)
            } else {
                rev.title.clone()
            };
            let title_lbl = lbl(&title, "pica-acard-title");
            title_lbl.set_ellipsize(gtk::pango::EllipsizeMode::End);
            title_lbl.set_max_width_chars(34);
            inner.pack_start(&title_lbl, false, false, 0);
            let author_name = self
                .cat
                .borrow()
                .authors
                .iter()
                .find(|a| a.id == rev.author)
                .map(|a| a.name.clone())
                .unwrap_or_else(|| format!("{} {}", tr("Autor", "Author"), rev.author));
            let when = if rev.modified.is_empty() {
                format!("Revision {}", rev.id)
            } else {
                format!(
                    "{}, {} {}",
                    crate::ui::time_day_hhmm(&rev.modified, 0),
                    tr("Uhr", ""),
                    ""
                )
                .trim()
                .to_string()
            };
            let by_lbl = lbl(&format!("{} · {}", author_name, when), "pica-hint");
            by_lbl.set_ellipsize(gtk::pango::EllipsizeMode::End);
            by_lbl.set_max_width_chars(38);
            inner.pack_start(&by_lbl, false, false, 0);
            if !rev.excerpt.trim().is_empty() {
                let ex = lbl(&rev.excerpt, "pica-acard-meta");
                ex.set_ellipsize(gtk::pango::EllipsizeMode::End);
                ex.set_max_width_chars(34);
                inner.pack_start(&ex, false, false, 0);
            }
            card_btn.add(&inner);
            let app = self.clone();
            let rev_id = rev.id;
            card_btn.connect_clicked(move |_| {
                app.compare_rev.set(rev_id);
                app.refresh_tab();
            });
            self.tab_box.pack_start(&card_btn, false, false, 0);
        }
        let sep = gtk::Separator::new(Orientation::Horizontal);
        style(&sep, "pica-hairline");
        self.tab_box.pack_start(&sep, false, false, 0);
        let heading = if selected_id > 0 {
            format!(
                "{} {} {}",
                tr("Vergleich: Revision", "Compare: revision"),
                selected_id,
                tr("mit dem aktuellen Entwurf", "with the current draft")
            )
        } else {
            tr("Wähle eine Revision für den Vergleich.", "Choose a revision for the comparison.").to_string()
        };
        let heading_lbl = lbl(&heading, "pica-rail-heading");
        heading_lbl.set_line_wrap(true);
        heading_lbl.set_max_width_chars(34);
        self.tab_box.pack_start(&heading_lbl, false, false, 0);
        if let Some(sel) = selected {
            let legend = Box::new(Orientation::Horizontal, 12);
            legend.pack_start(
                &lbl(&format!("+ {}", tr("hinzugefügt", "added")), "pica-diff-added-label"),
                false,
                false,
                0,
            );
            legend.pack_start(
                &lbl(&format!("− {}", tr("entfernt", "removed")), "pica-diff-removed-label"),
                false,
                false,
                0,
            );
            self.tab_box.pack_start(&legend, false, false, 0);
            let spaced = |html: &str| -> String {
                html.replace("</p>", "</p>\n")
                    .replace("</li>", "</li>\n")
                    .replace("</blockquote>", "</blockquote>\n")
                    .replace("</pre>", "</pre>\n")
                    .replace("</h1>", "</h1>\n")
                    .replace("</h2>", "</h2>\n")
                    .replace("</h3>", "</h3>\n")
                    .replace("</h4>", "</h4>\n")
            };
            let current_text = blocks::plain_text(&spaced(&blocks::serialize_blocks(&self.blocks.borrow())));
            let old_text = blocks::plain_text(&spaced(&sel.content));
            let new_lines: Vec<&str> = current_text
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .collect();
            let old_lines: Vec<&str> = old_text
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .collect();
            // Simple LCS line diff so each changed paragraph gets its own row.
            let n = old_lines.len();
            let m = new_lines.len();
            let mut lcs = vec![vec![0usize; m + 1]; n + 1];
            for i in (0..n).rev() {
                for j in (0..m).rev() {
                    lcs[i][j] = if old_lines[i] == new_lines[j] {
                        lcs[i + 1][j + 1] + 1
                    } else {
                        lcs[i + 1][j].max(lcs[i][j + 1])
                    };
                }
            }
            let diff_box = Box::new(Orientation::Vertical, 3);
            style(&diff_box, "pica-diff-box");
            let mut add_row = |prefix: &str, text: &str, class: &str| {
                let row = Box::new(Orientation::Horizontal, 0);
                style(&row, "pica-diff-line");
                if !class.is_empty() {
                    style(&row, class);
                }
                let label = lbl(&format!("{} {}", prefix, text), "pica-diff-text");
                label.set_line_wrap(true);
                label.set_max_width_chars(32);
                label.set_hexpand(true);
                row.pack_start(&label, true, true, 0);
                diff_box.pack_start(&row, false, false, 0);
            };
            let (mut i, mut j) = (0usize, 0usize);
            while i < n && j < m {
                if old_lines[i] == new_lines[j] {
                    add_row(" ", old_lines[i], "context");
                    i += 1;
                    j += 1;
                } else if lcs[i + 1][j] >= lcs[i][j + 1] {
                    add_row("−", old_lines[i], "removed");
                    i += 1;
                } else {
                    add_row("+", new_lines[j], "added");
                    j += 1;
                }
            }
            while i < n {
                add_row("−", old_lines[i], "removed");
                i += 1;
            }
            while j < m {
                add_row("+", new_lines[j], "added");
                j += 1;
            }
            self.tab_box.pack_start(&diff_box, false, false, 0);
        } else {
            self.tab_box.pack_start(
                &lbl(
                    &tr("Noch keine Revision ausgewählt.", "No revision selected yet."),
                    "pica-empty",
                ),
                false,
                false,
                0,
            );
        }
    }
}

impl App {
    pub fn remove_taxonomy(&self, kind: usize, id: i64) {
        let Some(mut article) = self.current_article() else { return };
        match kind {
            0 => article.category_ids.retain(|x| *x != id),
            1 => article.tag_ids.retain(|x| *x != id),
            _ => article.series_ids.retain(|x| *x != id),
        }
        self.set_article(article);
        self.touch_edit();
        self.refresh_editor_meta();
        self.refresh_tab();
        self.refresh_sidebar();
    }

    pub fn add_taxonomy(&self, kind: usize, id: i64) {
        let Some(mut article) = self.current_article() else { return };
        let target = match kind {
            0 => &mut article.category_ids,
            1 => &mut article.tag_ids,
            _ => &mut article.series_ids,
        };
        if !target.contains(&id) {
            target.push(id);
        }
        self.set_article(article);
        self.touch_edit();
        self.refresh_editor_meta();
        self.refresh_tab();
        self.refresh_sidebar();
    }

    pub fn remove_author(&self, id: i64) {
        let Some(mut article) = self.current_article() else { return };
        article.author_ids.retain(|x| *x != id);
        article.ppma_authors.retain(|x| *x != id);
        self.set_article(article);
        self.touch_edit();
        self.refresh_editor_meta();
        self.refresh_tab();
    }

    pub fn move_author(&self, id: i64, up: bool) {
        let Some(mut article) = self.current_article() else { return };
        let list = if article.ppma_authors.is_empty() {
            &mut article.author_ids
        } else {
            &mut article.ppma_authors
        };
        if let Some(pos) = list.iter().position(|x| *x == id) {
            let target = if up {
                pos.checked_sub(1)
            } else if pos + 1 < list.len() {
                Some(pos + 1)
            } else {
                None
            };
            if let Some(target) = target {
                list.swap(pos, target);
            }
        }
        self.set_article(article);
        self.touch_edit();
        self.refresh_editor_meta();
        self.refresh_tab();
    }

    pub fn set_source_list(&self, sources: Vec<Source>) {
        if let Some(mut article) = self.current_article() {
            article.sources = sources;
            self.set_article(article);
        }
        self.touch_edit();
        self.refresh_tab();
    }

    pub fn send_note_async(&self, post_id: i64, parent: Option<i64>, text: &str) {
        if self.preview {
            let mut notes = self.notes.borrow_mut();
            let id = notes.iter().map(|n| n.id).max().unwrap_or(30) + 1;
            notes.push(crate::wp::Note {
                id,
                parent: parent.unwrap_or(0),
                author: "Name Eins".into(),
                text: text.to_string(),
                resolved: false,
                date: String::new(),
            });
            drop(notes);
            self.refresh_tab();
            return;
        }
        let client = WpClient::clone(&self.client.borrow());
        let app = self.clone();
        let text = text.to_string();
        spawn_result(
            move || client.create_note(post_id, &text, parent),
            move |result| {
                match result {
                    Ok(()) => app.set_status(&tr("Notiz gesendet", "Note sent")),
                    Err(err) => app.set_status(&err.user_message(english())),
                }
                app.reload_notes_async();
            },
        );
    }

    pub fn resolve_note_async(&self, note_id: i64) {
        self.set_note_resolved_async(note_id, true);
    }

    pub fn set_note_resolved_async(&self, note_id: i64, resolved: bool) {
        if self.preview {
            for n in self.notes.borrow_mut().iter_mut() {
                if n.id == note_id {
                    n.resolved = resolved;
                }
            }
            self.refresh_tab();
            return;
        }
        let client = WpClient::clone(&self.client.borrow());
        let app = self.clone();
        spawn_result(
            move || client.resolve_note(note_id, resolved),
            move |result| {
                match result {
                    Ok(()) => app.set_status(&if resolved {
                        tr("Notiz erledigt", "Note resolved")
                    } else {
                        tr("Notiz wieder geöffnet", "Note reopened")
                    }),
                    Err(err) => app.set_status(&err.user_message(english())),
                }
                app.reload_notes_async();
            },
        );
    }

    pub fn reload_notes_async(&self) {
        if self.preview {
            return;
        }
        let Some(article) = self.current_article() else { return };
        if article.remote_id <= 0 {
            return;
        }
        let client = WpClient::clone(&self.client.borrow());
        let app = self.clone();
        spawn_result(
            move || client.list_notes(article.remote_id).unwrap_or_default(),
            move |notes| {
                *app.notes.borrow_mut() = notes;
                if app.tab.get() == 3 {
                    app.refresh_tab();
                }
            },
        );
    }

    pub fn restore_revision(&self, rev: &crate::wp::Revision) {
        if self.preview {
            self.set_status(&tr("Vorschau: Wiederherstellen ist hier nicht aktiv", "Preview: restore is not active here"));
            return;
        }
        let Some(mut article) = self.current_article() else { return };
        article.title = rev.title.clone();
        article.content = rev.content.clone();
        article.excerpt = rev.excerpt.clone();
        article.pending_upload = true;
        self.set_article(article.clone());
        let (blocks, _) = blocks::parse_blocks(&article.content);
        *self.blocks.borrow_mut() = blocks;
        self.title_entry.set_text(&article.title);
        self.rebuild_editor();
        self.touch_edit();
        self.upload_async(false);
        self.set_status(&tr("Fassung wiederhergestellt", "Revision restored"));
    }
}
