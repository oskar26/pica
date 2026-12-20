//! Modals, pickers, login page, offline overview and preview entry.

use super::{btn, lbl, link_btn, spawn_result, text_entry, App};
use crate::article::{ImageCredit, Source};
use crate::blocks::{self, image_fields, set_image_fields, ImageFields};
use crate::diff;
use crate::export::{export_article, ExportFormat};
use crate::i18n::{english, tr};
use crate::preview::{self, PreviewState};
use crate::store::DraftRecord;
use crate::wp::{MediaItem, Term, WpClient};
use finn_ui::glass::{GlassWindow, WindowControlsPill};
use finn_ui::gtk::{
    self, glib, prelude::*, Align, Box, Button, Entry, FileChooserAction, FileChooserDialog, Label,
    Orientation, PolicyType, ScrolledWindow, TextView,
};
use finn_ui::style;
use std::cell::Cell;
use std::rc::Rc;

pub fn build_login_page(
    win: &gtk::Window,
) -> (gtk::Box, Entry, Entry, Entry, Label, Button) {
    let page = Box::new(Orientation::Vertical, 0);
    page.set_hexpand(true);
    page.set_vexpand(true);
    style(&page, "pica-root");
    style(&page, "pica-editor-pane");
    let header = Box::new(Orientation::Horizontal, 8);
    header.set_margin_start(16);
    header.set_margin_end(12);
    header.set_margin_top(10);
    let title = lbl("Pica", "pica-header-title");
    style(&title, "pica-save-state");
    header.pack_start(&title, false, false, 0);
    header.pack_start(&Box::new(Orientation::Horizontal, 0), true, true, 0);
    let controls = WindowControlsPill::new(win);
    header.pack_start(controls.widget(), false, false, 0);
    GlassWindow::attach_drag_handle(win, &header);
    page.pack_start(&header, false, false, 0);

    let card = Box::new(Orientation::Vertical, 10);
    card.set_halign(Align::Center);
    card.set_valign(Align::Center);
    card.set_vexpand(true);
    card.set_size_request(380, -1);
    style(&card, "pica-login-card");
    let logo = lbl("P", "pica-logo");
    logo.set_size_request(40, 40);
    logo.set_halign(Align::Center);
    logo.set_valign(Align::Center);
    logo.set_xalign(0.5);
    logo.set_justify(gtk::Justification::Center);
    card.pack_start(&logo, false, false, 0);
    let title = lbl(&tr("Bei deiner Redaktion anmelden", "Sign in to your newsroom"), "pica-login-title");
    title.set_halign(Align::Center);
    card.pack_start(&title, false, false, 0);
    let sub = lbl(
        &tr(
            "Mit deinem WordPress-Konto. Das Anwendungspasswort bleibt nur im Arbeitsspeicher.",
            "With your WordPress account. The application password stays in memory only.",
        ),
        "pica-login-text",
    );
    sub.set_line_wrap(true);
    sub.set_halign(Align::Center);
    sub.set_justify(gtk::Justification::Center);
    card.pack_start(&sub, false, false, 0);

    let site = text_entry("https://eure-zeitung.de", "pica-entry");
    let user = text_entry(&tr("Benutzername oder E-Mail-Adresse", "Username or email"), "pica-entry");
    let pass = text_entry("xxxx xxxx xxxx xxxx", "pica-entry");
    pass.set_visibility(false);
    for (label, entry) in [
        (tr("Adresse der Website", "Website address"), &site),
        (tr("Benutzername oder E-Mail-Adresse", "Username or email"), &user),
        (tr("Anwendungspasswort", "Application password"), &pass),
    ] {
        let l = lbl(&label, "pica-field-label");
        card.pack_start(&l, false, false, 0);
        card.pack_start(entry, false, false, 0);
    }
    let status = lbl("", "pica-error");
    status.set_line_wrap(true);
    card.pack_start(&status, false, false, 0);
    let helper = lbl(
        &tr(
            "Anwendungspasswort in WordPress unter Benutzer → Profil erstellen.",
            "Create the application password in WordPress under Users → Profile.",
        ),
        "pica-hint",
    );
    helper.set_line_wrap(true);
    card.pack_start(&helper, false, false, 0);
    let show_pw = gtk::CheckButton::with_label(&tr("Passwort anzeigen", "Show password"));
    let pass_toggle = pass.clone();
    show_pw.connect_toggled(move |c| pass_toggle.set_visibility(c.is_active()));
    card.pack_start(&show_pw, false, false, 0);
    let login_btn = btn(&tr("Anmelden", "Sign in"), "pica-primary");
    login_btn.set_size_request(-1, 38);
    card.pack_start(&login_btn, false, false, 0);

    page.pack_start(&card, true, true, 0);
    (page, site, user, pass, status, login_btn)
}

pub fn build_offline_page(win: &gtk::Window) -> (gtk::Box, Box, Label) {
    let page = Box::new(Orientation::Vertical, 0);
    page.set_hexpand(true);
    page.set_vexpand(true);
    style(&page, "pica-root");
    style(&page, "pica-editor-pane");
    let header = Box::new(Orientation::Horizontal, 8);
    header.set_margin_start(16);
    header.set_margin_end(12);
    header.set_margin_top(10);
    let title = lbl(&tr("Meine Entwürfe", "My drafts"), "pica-login-title");
    header.pack_start(&title, true, true, 0);
    let controls = WindowControlsPill::new(win);
    header.pack_start(controls.widget(), false, false, 0);
    GlassWindow::attach_drag_handle(win, &header);
    page.pack_start(&header, false, false, 0);

    let banner = lbl("", "pica-banner");
    banner.set_margin_start(16);
    banner.set_margin_end(16);
    banner.set_margin_top(8);
    banner.set_line_wrap(true);
    page.pack_start(&banner, false, false, 0);

    let list = Box::new(Orientation::Vertical, 8);
    list.set_margin_start(16);
    list.set_margin_end(16);
    list.set_margin_top(10);
    let scroll = ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
    scroll.set_policy(PolicyType::Never, PolicyType::Automatic);
    scroll.add(&list);
    page.pack_start(&scroll, true, true, 0);
    (page, list, banner)
}

impl App {
    pub fn open_modal(&self, title: &str, width: i32) -> Box {
        self.close_modal();
        let scrim = gtk::EventBox::new();
        scrim.set_visible_window(true);
        style(&scrim, "pica-modal-scrim");
        scrim.set_hexpand(true);
        scrim.set_vexpand(true);
        let outer = Box::new(Orientation::Vertical, 0);
        outer.set_halign(Align::Center);
        outer.set_valign(Align::Center);
        outer.set_margin_start(40);
        outer.set_margin_end(40);
        outer.set_margin_top(24);
        outer.set_margin_bottom(24);
        let card = Box::new(Orientation::Vertical, 10);
        card.set_size_request(width.clamp(320, 920), -1);
        style(&card, "pica-modal");
        let title_row = Box::new(Orientation::Horizontal, 8);
        title_row.pack_start(&lbl(title, "pica-modal-title"), true, true, 0);
        let close_x = btn("✕", "pica-modal-close");
        close_x.set_tooltip_text(Some(&tr("Schließen", "Close")));
        let app_close = self.clone();
        close_x.connect_clicked(move |_| app_close.close_modal());
        title_row.pack_end(&close_x, false, false, 0);
        card.pack_start(&title_row, false, false, 0);
        outer.pack_start(&card, false, false, 0);
        scrim.add(&outer);
        scrim.show_all();
        // The scrim covers the window; clicks on the card still work.
        self.overlay.add_overlay(&scrim);
        self.modal_holder
            .borrow_mut()
            .replace(scrim.upcast::<gtk::Widget>());
        self.modal_open.set(true);
        card
    }

    pub fn open_inserter_dialog(&self) {
        let card = self.open_modal(&tr("Block hinzufügen", "Add block"), 600);
        let search = text_entry(&tr("Alle Blöcke durchsuchen", "Search all blocks"), "pica-entry");
        card.pack_start(&search, false, false, 0);
        let scroll = ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
        scroll.set_policy(PolicyType::Never, PolicyType::Automatic);
        scroll.set_max_content_height(300);
        scroll.set_propagate_natural_height(true);
        scroll.set_policy(PolicyType::Never, PolicyType::Automatic);
        let list = Box::new(Orientation::Vertical, 6);
        let mut buttons: Vec<(String, Button)> = Vec::new();
        use blocks::NewBlockKind as K;
        let sections: [(&str, &[K]); 2] = [
            (
                "Text",
                &[
                    K::Paragraph, K::Heading2, K::Heading3, K::Heading4, K::List,
                    K::OrderedList, K::Quote, K::Pullquote, K::Verse, K::Preformatted, K::Code,
                ],
            ),
            ("Medien & Gestaltung", &[K::Image, K::Separator, K::Spacer]),
        ];
        for (section, kinds) in sections {
            list.pack_start(&lbl(section, "pica-field-label"), false, false, 0);
            for kind in kinds {
                let label = kind.label(english());
                let b = list_item(label);
                let app = self.clone();
                let kind = *kind;
                b.connect_clicked(move |_| {
                    app.close_modal();
                    app.insert_block(kind);
                });
                list.pack_start(&b, false, false, 0);
                buttons.push((label.to_lowercase(), b));
            }
        }
        scroll.add(&list);
        card.pack_start(&scroll, true, true, 0);
        let buttons = Rc::new(buttons);
        search.connect_changed(move |entry| {
            let needle = entry.text().to_lowercase();
            for (label, b) in buttons.iter() {
                b.set_visible(needle.is_empty() || label.contains(&needle));
            }
        });
        let cancel = btn(&tr("Abbrechen", "Cancel"), "pica-ghost");
        let app = self.clone();
        cancel.connect_clicked(move |_| app.close_modal());
        card.pack_start(&cancel, false, false, 0);
        card.show_all();
    }

    pub fn open_image_dialog(&self, block_index: Option<usize>) {
        let Some(article) = self.current_article() else { return };
        let heading = if block_index.is_some() {
            tr("Bild und Nachweis", "Image and credit")
        } else {
            tr("Beitragsbild und Nachweis", "Featured image and credit")
        };
        let card = self.open_modal(&heading, 560);
        let fields = if let Some(idx) = block_index {
            self.blocks
                .borrow()
                .get(idx)
                .map(image_fields)
                .unwrap_or_default()
        } else {
            ImageFields {
                id: article.featured_media_id,
                url: String::new(),
                alt: article.featured_image_credit.alt.clone(),
                caption: article.featured_image_credit.caption.clone(),
                credit_creator: article.featured_image_credit.creator.clone(),
                credit_origin: article.featured_image_credit.origin.clone(),
                credit_license: article.featured_image_credit.license.clone(),
                credit_link: article.featured_image_credit.link.clone(),
            }
        };
        let mut entries = Vec::new();
        let preview_box = Box::new(Orientation::Vertical, 0);
        style(&preview_box, "pica-imageframe");
        preview_box.set_size_request(-1, 120);
        if !fields.url.is_empty() {
            self.attach_thumbnail(&preview_box, &fields.url, 480, 120);
        } else {
            let ph = lbl(&tr("Keine Bildvorschau", "No image preview"), "pica-hint");
            ph.set_halign(Align::Center);
            ph.set_valign(Align::Center);
            preview_box.pack_start(&ph, true, true, 0);
        }
        card.pack_start(&preview_box, false, false, 0);
        let labels = [
            if block_index.is_some() { tr("Bildadresse", "Image URL") } else { tr("Bildadresse (nur Anzeige)", "Image URL (display only)") },
            tr("Bildunterschrift", "Caption"),
            tr("Alternativtext (Alt-Text)", "Alt text"),
            tr("Bildnachweis: Urheber *", "Credit: creator *"),
            tr("Bildnachweis: Herkunft *", "Credit: origin *"),
            tr("Bildnachweis: Lizenz *", "Credit: license *"),
            tr("Link zum Nachweis", "Credit link"),
        ];
        let values = [
            fields.url.clone(),
            fields.caption.clone(),
            fields.alt.clone(),
            fields.credit_creator.clone(),
            fields.credit_origin.clone(),
            fields.credit_license.clone(),
            fields.credit_link.clone(),
        ];
        let hints = [
            "https://…/bild.jpg",
            "Text unter dem Bild",
            "Beschreibt das Bild für blinde Leser",
            "Name der Person oder Redaktion",
            "Woher stammt das Bild?",
            "z. B. CC BY-SA 4.0",
            "https://… (zur Quelle des Nachweises)",
        ];
        let required_hint = lbl(
            &tr(
                "* Pflicht für den Bildnachweis (mindestens Urheber, Herkunft oder Lizenz).",
                "* Required for the image credit (creator, origin or license at least).",
            ),
            "pica-hint",
        );
        required_hint.set_line_wrap(true);
        card.pack_start(&required_hint, false, false, 0);
        for ((label, value), hint) in labels.iter().zip(values.iter()).zip(hints.iter()) {
            card.pack_start(&lbl(label, "pica-field-label"), false, false, 0);
            let e = text_entry(hint, "pica-entry");
            e.set_text(value);
            card.pack_start(&e, false, false, 0);
            entries.push(e);
        }
        let row = Box::new(Orientation::Horizontal, 8);
        row.set_halign(Align::End);
        let cancel = btn(&tr("Abbrechen", "Cancel"), "pica-ghost");
        let app = self.clone();
        cancel.connect_clicked(move |_| app.close_modal());
        let save_label = if block_index.is_some() {
            tr("Übernehmen", "Apply")
        } else {
            tr("Speichern", "Save")
        };
        let save = btn(&save_label, "pica-primary");
        let app = self.clone();
        let entries_clone: Vec<Entry> = entries.iter().cloned().collect();
        let original_url = fields.url.clone();
        save.connect_clicked(move |_| {
            let mut updated = ImageFields {
                id: if block_index.is_some() {
                    app.blocks
                        .borrow()
                        .get(block_index.unwrap())
                        .and_then(|b| b.attr_i64("id"))
                        .unwrap_or(0)
                } else {
                    app.current_article().map(|a| a.featured_media_id).unwrap_or(0)
                },
                url: entries_clone[0].text().to_string(),
                caption: entries_clone[1].text().to_string(),
                alt: entries_clone[2].text().to_string(),
                credit_creator: entries_clone[3].text().to_string(),
                credit_origin: entries_clone[4].text().to_string(),
                credit_license: entries_clone[5].text().to_string(),
                credit_link: entries_clone[6].text().to_string(),
            };
            if block_index.is_none() && updated.url.trim().is_empty() {
                updated.url = original_url.clone();
            }
            if let Some(idx) = block_index {
                {
                    let mut blocks = app.blocks.borrow_mut();
                    if let Some(block) = blocks.get_mut(idx) {
                        set_image_fields(block, &updated);
                    }
                }
                app.commit_blocks();
                app.rebuild_editor();
            } else {
                if let Some(mut article) = app.current_article() {
                    article.featured_image_credit = ImageCredit {
                        caption: updated.caption.clone(),
                        alt: updated.alt.clone(),
                        creator: updated.credit_creator.clone(),
                        origin: updated.credit_origin.clone(),
                        license: updated.credit_license.clone(),
                        link: updated.credit_link.clone(),
                    };
                    article.featured_image_alt = updated.alt.clone();
                    app.set_article(article);
                }
                app.touch_edit();
                app.refresh_tab();
            }
            app.close_modal();
        });
        row.pack_start(&cancel, false, false, 0);
        row.pack_start(&save, false, false, 0);
        card.pack_start(&row, false, false, 0);
        card.show_all();
    }

    pub fn open_media_picker(&self, block_index: Option<usize>) {
        let title = if block_index.is_some() {
            tr("Bild im Block wählen", "Choose image for block")
        } else {
            tr("Beitragsbild wählen", "Choose featured image")
        };
        let card = self.open_modal(&title, 560);
        let top = Box::new(Orientation::Horizontal, 6);
        let search = text_entry(&tr("Mediathek durchsuchen", "Search media library"), "pica-entry");
        search.set_hexpand(true);
        let upload = btn(&tr("Bild hochladen", "Upload image"), "pica-link");
        let app = self.clone();
        upload.connect_clicked(move |_| app.upload_media_dialog());
        top.pack_start(&search, true, true, 0);
        top.pack_start(&upload, false, false, 0);
        card.pack_start(&top, false, false, 0);

        let scroll = ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
        scroll.set_policy(PolicyType::Never, PolicyType::Automatic);
        scroll.set_max_content_height(300);
        scroll.set_propagate_natural_height(true);
        let list = Box::new(Orientation::Vertical, 6);
        let selected: Rc<Cell<i64>> = Rc::new(Cell::new(0));
        let media = self.cat.borrow().media.clone();
        let media_list: Rc<Vec<MediaItem>> = Rc::new(media);
        let tiles: Rc<std::cell::RefCell<Vec<(String, Button)>>> =
            Rc::new(std::cell::RefCell::new(Vec::new()));
        let sel_label = lbl(&tr("Kein Bild ausgewählt", "No image selected"), "pica-acard-meta");
        for (mi, item) in media_list.iter().enumerate() {
            let tile = gtk::Button::new();
            tile.set_focus_on_click(false);
            style(&tile, "pica-media-tile");
            let inner = Box::new(Orientation::Horizontal, 10);
            inner.set_margin_end(6);
            let thumb = Box::new(Orientation::Vertical, 0);
            style(&thumb, "pica-media-thumb");
            thumb.set_size_request(72, 48);
            let app_thumb = self.clone();
            let thumb_ref = thumb.clone();
            let thumb_url = item.url.clone();
            glib::idle_add_local_once(move || {
                app_thumb.attach_thumbnail_cover(&thumb_ref, &thumb_url, 72, 48);
            });
            inner.pack_start(&thumb, false, false, 0);
            let col = Box::new(Orientation::Vertical, 2);
            col.set_hexpand(true);
            col.pack_start(&lbl(&item.title, "pica-media-title"), false, false, 0);
            let mut meta_line = String::new();
            if item.width > 0 && item.height > 0 {
                meta_line = format!("{}×{} px", item.width, item.height);
            }
            if !item.alt.is_empty() {
                if !meta_line.is_empty() {
                    meta_line.push_str(" · ");
                }
                meta_line.push_str(&item.alt);
            }
            if !meta_line.is_empty() {
                let ml = lbl(&meta_line, "pica-media-alt");
                ml.set_ellipsize(gtk::pango::EllipsizeMode::End);
                col.pack_start(&ml, false, false, 0);
            }
            inner.pack_start(&col, true, true, 0);
            let id = item.id;
            let title = item.title.clone();
            let selected = selected.clone();
            let tiles_ref = tiles.clone();
            let sel_label_ref = sel_label.clone();
            if mi == 0 {
                selected.set(id);
                tile.style_context().add_class("selected");
                inner.pack_end(&lbl(&tr("✓ Ausgewählt", "✓ Selected"), "pica-selected-note"), false, false, 0);
                sel_label_ref.set_text(&format!("{}: {}", tr("Ausgewählt", "Selected"), title));
            }
            tile.add(&inner);
            let col_holder = inner.clone();
            tile.connect_clicked(move |b| {
                selected.set(id);
                for (_, other) in tiles_ref.borrow().iter() {
                    other.style_context().remove_class("selected");
                }
                b.style_context().add_class("selected");
                sel_label_ref.set_text(&format!("{}: {}", tr("Ausgewählt", "Selected"), title));
                let _ = &col_holder;
            });
            list.pack_start(&tile, false, false, 0);
            tiles.borrow_mut().push((item.title.to_lowercase(), tile));
        }
        if media_list.is_empty() {
            list.pack_start(&lbl(&tr("Keine Bilder in der Mediathek.", "No images in the media library."), "pica-empty"), false, false, 0);
        }
        scroll.add(&list);
        card.pack_start(&scroll, true, true, 0);
        let _ = &sel_label;
        let tiles_filter = tiles.clone();
        search.connect_changed(move |entry| {
            let needle = entry.text().to_lowercase();
            for (title, b) in tiles_filter.borrow().iter() {
                b.set_visible(needle.is_empty() || title.contains(&needle));
            }
        });

        let row = Box::new(Orientation::Horizontal, 8);
        row.set_halign(Align::End);
        let cancel = btn(&tr("Abbrechen", "Cancel"), "pica-ghost");
        let app = self.clone();
        cancel.connect_clicked(move |_| app.close_modal());
        let accept_label = if block_index.is_some() {
            tr("Bild übernehmen", "Use image")
        } else {
            tr("Als Beitragsbild auswählen", "Use as featured image")
        };
        let accept = btn(&accept_label, "pica-primary");
        let app = self.clone();
        let media_for_apply = media_list.clone();
        accept.connect_clicked(move |_| {
            let id = selected.get();
            if id <= 0 {
                return;
            }
            if let Some(item) = media_for_apply.iter().find(|m| m.id == id) {
                if let Some(idx) = block_index {
                    {
                        let mut blocks = app.blocks.borrow_mut();
                        if let Some(block) = blocks.get_mut(idx) {
                            let mut fields = image_fields(block);
                            fields.id = item.id;
                            fields.url = item.url.clone();
                            fields.alt = item.alt.clone();
                            fields.caption = item.caption.clone();
                            set_image_fields(block, &fields);
                        }
                    }
                    app.commit_blocks();
                    app.rebuild_editor();
                } else if let Some(mut article) = app.current_article() {
                    article.featured_media_id = item.id;
                    article.featured_image_credit.caption = item.caption.clone();
                    article.featured_image_credit.alt = item.alt.clone();
                    article.featured_image_alt = item.alt.clone();
                    app.set_article(article);
                    app.touch_edit();
                    app.refresh_tab();
                }
            }
            app.close_modal();
        });
        row.pack_start(&cancel, false, false, 0);
        row.pack_start(&accept, false, false, 0);
        card.pack_start(&row, false, false, 0);
        card.show_all();
    }

    pub fn upload_media_dialog(&self) {
        let dialog = FileChooserDialog::with_buttons(
            Some(&tr("Bild hochladen", "Upload image")),
            Some(&self.win),
            FileChooserAction::Open,
            &[("Abbrechen", gtk::ResponseType::Cancel), ("Hochladen", gtk::ResponseType::Accept)],
        );
        let accepted = dialog.run() == gtk::ResponseType::Accept;
        let path = dialog.filename().map(|f| f.to_string_lossy().to_string());
        dialog.close();
        let Some(path) = path.filter(|_| accepted) else { return };
        if self.preview {
            self.set_status(&tr("Vorschau: Upload nicht aktiv", "Preview: upload disabled"));
            return;
        }
        if !self.signed_in() {
            return;
        }
        let client = WpClient::clone(&self.client.borrow());
        let app = self.clone();
        spawn_result(
            move || client.upload_media(&path, "", ""),
            move |result| match result {
                Ok(item) => {
                    app.cat.borrow_mut().media.insert(0, item);
                    app.set_status(&tr("Bild hochgeladen", "Image uploaded"));
                    app.refresh_tab();
                }
                Err(err) => app.set_status(&err.user_message(english())),
            },
        );
    }

    pub fn open_source_dialog(&self, index: Option<usize>) {
        let existing = index
            .and_then(|i| self.current_article().and_then(|a| a.sources.get(i).cloned()))
            .unwrap_or_default();
        let title = if index.is_some() {
            tr("Quelle bearbeiten", "Edit source")
        } else {
            tr("Neue Quelle", "New source")
        };
        let card = self.open_modal(&title, 460);
        let mut entries = Vec::new();
        for (label, value) in [
            (tr("Titel", "Title"), existing.title.clone()),
            (tr("Wer", "Author"), existing.who.clone()),
            (tr("Link", "Link"), existing.link.clone()),
            (tr("Abgerufen am", "Retrieved"), existing.retrieved.clone()),
        ] {
            card.pack_start(&lbl(&label, "pica-field-label"), false, false, 0);
            let e = text_entry("", "pica-entry");
            e.set_text(&value);
            card.pack_start(&e, false, false, 0);
            entries.push(e);
        }
        let row = Box::new(Orientation::Horizontal, 8);
        row.set_halign(Align::End);
        let cancel = btn(&tr("Abbrechen", "Cancel"), "pica-ghost");
        let app = self.clone();
        cancel.connect_clicked(move |_| app.close_modal());
        let save = btn(&tr("Speichern", "Save"), "pica-primary");
        let app = self.clone();
        let entries: Vec<Entry> = entries.into_iter().collect();
        save.connect_clicked(move |_| {
            let mut sources = app.current_article().map(|a| a.sources).unwrap_or_default();
            let source = Source {
                id: existing.id.clone(),
                title: entries[0].text().to_string(),
                who: entries[1].text().to_string(),
                link: entries[2].text().to_string(),
                retrieved: entries[3].text().to_string(),
            };
            let source = Source {
                id: if source.id.is_empty() {
                    format!("s{}", crate::store::now_millis())
                } else {
                    source.id
                },
                ..source
            };
            if let Some(i) = index {
                if i < sources.len() {
                    sources[i] = source;
                }
            } else {
                sources.push(source);
            }
            app.set_source_list(sources);
            app.close_modal();
        });
        row.pack_start(&cancel, false, false, 0);
        row.pack_start(&save, false, false, 0);
        card.pack_start(&row, false, false, 0);
        card.show_all();
    }

    pub fn open_link_dialog(&self, block_index: usize) {
        let card = self.open_modal(&tr("Link einfügen", "Insert link"), 420);
        card.pack_start(&lbl(&tr("Adresse", "Address"), "pica-field-label"), false, false, 0);
        let entry = text_entry("https://…", "pica-entry");
        card.pack_start(&entry, false, false, 0);
        let row = Box::new(Orientation::Horizontal, 8);
        row.set_halign(Align::End);
        let cancel = btn(&tr("Abbrechen", "Cancel"), "pica-ghost");
        let app = self.clone();
        cancel.connect_clicked(move |_| app.close_modal());
        let apply = btn(&tr("Anwenden", "Apply"), "pica-primary");
        let app = self.clone();
        let entry_clone = entry.clone();
        apply.connect_clicked(move |_| {
            let url = entry_clone.text().to_string();
            if !url.trim().is_empty() {
                if let Some(view) = app.views.borrow().get(block_index).cloned().flatten() {
                    if let Some(buffer) = view.buffer() {
                        if let (Some((start, end)), Some(table)) =
                            (buffer.selection_bounds(), buffer.tag_table())
                        {
                            let name = format!("link:{url}");
                            let tag = if let Some(tag) = table.lookup(&name) {
                                tag
                            } else {
                                let tag = gtk::TextTag::new(Some(&name));
                                tag.set_underline(gtk::pango::Underline::Single);
                                tag.set_foreground(Some("#007BFF"));
                                table.add(&tag);
                                tag
                            };
                            buffer.apply_tag(&tag, &start, &end);
                            app.commit_blocks();
                        }
                    }
                }
            }
            app.close_modal();
        });
        row.pack_start(&cancel, false, false, 0);
        row.pack_start(&apply, false, false, 0);
        card.pack_start(&row, false, false, 0);
        card.show_all();
    }

    pub fn open_note_dialog(&self, post_id: i64) {
        let card = self.open_modal(&tr("Neue Notiz", "New note"), 440);
        let view = TextView::new();
        view.set_wrap_mode(gtk::WrapMode::WordChar);
        view.set_size_request(-1, 90);
        style(&view, "pica-textarea");
        card.pack_start(&view, false, false, 0);
        let row = Box::new(Orientation::Horizontal, 8);
        row.set_halign(Align::End);
        let cancel = btn(&tr("Abbrechen", "Cancel"), "pica-ghost");
        let app = self.clone();
        cancel.connect_clicked(move |_| app.close_modal());
        let send = btn(&tr("Senden", "Send"), "pica-primary");
        let app = self.clone();
        let view_clone = view.clone();
        send.connect_clicked(move |_| {
            let text = view_clone
                .buffer()
                .and_then(|b| {
                    let (s, e) = b.bounds();
                    b.text(&s, &e, true).map(|g| g.to_string())
                })
                .unwrap_or_default();
            if !text.trim().is_empty() {
                app.send_note_async(post_id, None, &text);
            }
            app.close_modal();
        });
        row.pack_start(&cancel, false, false, 0);
        row.pack_start(&send, false, false, 0);
        card.pack_start(&row, false, false, 0);
        card.show_all();
    }

    pub fn open_conflict_dialog(&self, record: DraftRecord) {
        let card = self.open_modal(&tr("Dieser Artikel wurde online geändert", "This article changed online"), 860);
        let text = lbl(
            &tr(
                "Seit du ihn geöffnet hast, wurde er online geändert. Wähle, welche Fassung gilt.",
                "It changed online since you opened it. Choose which version applies.",
            ),
            "pica-acard-meta",
        );
        text.set_line_wrap(true);
        card.pack_start(&text, false, false, 0);
        let remote_content = if self.preview {
            preview::build("conflict")
                .revision
                .map(|r| r.content)
                .unwrap_or_default()
        } else {
            String::new()
        };
        let cols = Box::new(Orientation::Horizontal, 12);
        for (heading, content, selected) in [
            (tr("Deine lokale Version", "Your local version"), record.article.content.clone(), true),
            (
                tr("Der neue Stand der Online-Fassung", "The new online version"),
                remote_content.clone(),
                false,
            ),
        ] {
            let col = Box::new(Orientation::Vertical, 4);
            col.set_hexpand(true);
            style(&col, "pica-export-row");
            if selected {
                style(&col, "pica-media-tile");
                col.style_context().add_class("selected");
            }
            col.pack_start(&lbl(&heading, "pica-field-label"), false, false, 0);
            col.pack_start(&lbl(&record.article.title, "pica-acard-title"), false, false, 0);
            let plain = blocks::plain_text(&content)
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .collect::<Vec<_>>()
                .join(" · ");
            let body = lbl(&plain.chars().take(420).collect::<String>(), "pica-acard-meta");
            body.set_line_wrap(true);
            body.set_max_width_chars(44);
            col.pack_start(&body, false, false, 0);
            cols.pack_start(&col, true, true, 0);
        }
        card.pack_start(&cols, false, false, 0);
        let local = blocks::plain_text(&record.article.content);
        let remote = blocks::plain_text(&remote_content);
        let mut markup = String::new();
        let mut visible_chars = 0usize;
        for op in diff::diff_words(&remote, &local) {
            let (text, span) = match &op {
                diff::DiffOp::Equal(t) => (t.trim_end(), ""),
                diff::DiffOp::Delete(t) => (t.trim_end(), "red"),
                diff::DiffOp::Insert(t) => (t.trim_end(), "green"),
            };
            let count = text.chars().count();
            if count == 0 {
                continue;
            }
            if visible_chars + count > 1100 {
                markup.push('…');
                break;
            }
            visible_chars += count;
            let escaped = blocks::escape_html(text);
            match span {
                "red" => markup.push_str(&format!(
                    "<span foreground=\"#DC2626\" strikethrough=\"true\">{escaped}</span> "
                )),
                "green" => markup.push_str(&format!(
                    "<span foreground=\"#15803D\">{escaped}</span> "
                )),
                _ => {
                    markup.push_str(&escaped);
                    markup.push(' ');
                }
            }
        }
        card.pack_start(
            &lbl(
                &tr(
                    "Änderungen: rot = nur lokal, grün = nur online",
                    "Changes: red = local only, green = online only",
                ),
                "pica-field-label",
            ),
            false,
            false,
            0,
        );
        let diff_lbl = lbl("", "pica-acard-meta");
        diff_lbl.set_markup(&markup);
        diff_lbl.set_line_wrap(true);
        diff_lbl.set_max_width_chars(96);
        card.pack_start(&diff_lbl, false, false, 0);
        let row = Box::new(Orientation::Horizontal, 8);
        row.set_halign(Align::End);
        let later = btn(&tr("Später", "Later"), "pica-ghost");
        let app = self.clone();
        later.connect_clicked(move |_| app.close_modal());
        let keep = btn(&tr("Meine als Kopie speichern", "Save mine as a copy"), "pica-ghost");
        let app = self.clone();
        keep.connect_clicked(move |_| {
            app.close_modal();
            app.conflict_copy_action();
        });
        let online = btn(&tr("Online-Fassung laden", "Load online version"), "pica-primary");
        let app = self.clone();
        online.connect_clicked(move |_| {
            app.close_modal();
            app.conflict_load_online_action();
        });
        row.pack_start(&later, false, false, 0);
        row.pack_start(&keep, false, false, 0);
        row.pack_start(&online, false, false, 0);
        card.pack_start(&row, false, false, 0);
        card.show_all();
    }

    pub fn conflict_copy_action(&self) {
        let Some(record) = self.current.borrow().clone() else { return };
        let copy = crate::sync::make_conflict_copy(&record.article, english());
        let new_record = DraftRecord::new(copy);
        self.load_record(new_record.clone());
        if !self.preview {
            let _ = self.store.save(&new_record);
            self.drafts.borrow_mut().insert(0, new_record);
        }
        self.set_status(&tr("Als Kopie gespeichert", "Saved as a copy"));
        self.refresh_all();
    }

    pub fn conflict_load_online_action(&self) {
        let Some(article) = self.current_article() else { return };
        if self.preview {
            let state = preview::build("conflict");
            if let Some(rev) = state.revision {
                if let Some(mut a) = self.current_article() {
                    a.content = rev.content.clone();
                    a.online_changed = false;
                    self.set_article(a);
                }
                let (blocks, _) = blocks::parse_blocks(&rev.content);
                *self.blocks.borrow_mut() = blocks;
                self.rebuild_editor();
            }
            if let Some(rec) = self.current.borrow_mut().as_mut() {
                rec.article.online_changed = false;
            }
            self.refresh_all();
            return;
        }
        if article.remote_id <= 0 {
            return;
        }
        let client = WpClient::clone(&self.client.borrow());
        let app = self.clone();
        spawn_result(
            move || client.get_post(article.remote_id),
            move |result| match result {
                Ok(remote) => {
                    if let Some(mut current) = app.current.borrow_mut().as_mut() {
                        crate::sync::apply_remote(&mut current.article, &remote);
                        current.dirty = false;
                    }
                    let updated = app.current.borrow().clone();
                    if let Some(updated) = updated {
                        app.load_record(updated);
                    }
                    app.set_status(&tr("Online-Fassung geladen", "Online version loaded"));
                }
                Err(err) => app.set_status(&err.user_message(english())),
            },
        );
    }

    pub fn open_export_dialog(&self) {
        let card = self.open_modal(&tr("Exportieren", "Export"), 500);
        let intro = lbl(
            &tr(
                "Wähle ein Format. Die Datei wird auf diesem Rechner gespeichert.",
                "Choose a format. The file is saved on this computer.",
            ),
            "pica-acard-meta",
        );
        intro.set_line_wrap(true);
        card.pack_start(&intro, false, false, 0);
        let include_sources = Rc::new(Cell::new(true));
        let rows: [(ExportFormat, &str); 3] = [
            (ExportFormat::Docx, "Word-Datei für die Redaktion"),
            (ExportFormat::Odt, "OpenDocument für LibreOffice"),
            (ExportFormat::Pdf, "PDF zum Lesen und Drucken"),
        ];
        for (format, desc) in rows {
            let row = Box::new(Orientation::Horizontal, 10);
            style(&row, "pica-export-row");
            let col = Box::new(Orientation::Vertical, 2);
            col.set_hexpand(true);
            col.pack_start(
                &lbl(format.label(english()), "pica-acard-title"),
                false,
                false,
                0,
            );
            col.pack_start(&lbl(desc, "pica-acard-meta"), false, false, 0);
            let download = btn(&tr("Herunterladen", "Download"), "pica-ghost");
            let app = self.clone();
            let include_sources = include_sources.clone();
            download.connect_clicked(move |_| {
                app.export_to_file(format, include_sources.get());
            });
            row.pack_start(&col, true, true, 0);
            row.pack_end(&download, false, false, 0);
            card.pack_start(&row, false, false, 0);
        }
        let html_row = Box::new(Orientation::Horizontal, 10);
        style(&html_row, "pica-export-row");
        let col = Box::new(Orientation::Vertical, 2);
        col.set_hexpand(true);
        col.pack_start(&lbl(&tr("HTML-Seite", "HTML page"), "pica-acard-title"), false, false, 0);
        col.pack_start(&lbl(&tr("Für Vorschau im Browser", "For browser preview"), "pica-acard-meta"), false, false, 0);
        let html_btn = btn(&tr("Herunterladen", "Download"), "pica-ghost");
        let app = self.clone();
        html_btn.connect_clicked(move |_| app.export_html());
        html_row.pack_start(&col, true, true, 0);
        html_row.pack_end(&html_btn, false, false, 0);
        card.pack_start(&html_row, false, false, 0);
        let sources_toggle = gtk::CheckButton::with_label(&tr(
            "Quellenliste mit exportieren",
            "Include source list",
        ));
        sources_toggle.set_active(true);
        let holder = include_sources.clone();
        sources_toggle.connect_toggled(move |c| holder.set(c.is_active()));
        card.pack_start(&sources_toggle, false, false, 0);
        let row = Box::new(Orientation::Horizontal, 8);
        row.set_halign(Align::End);
        let close = btn(&tr("Schließen", "Close"), "pica-ghost");
        let app = self.clone();
        close.connect_clicked(move |_| app.close_modal());
        row.pack_start(&close, false, false, 0);
        card.pack_start(&row, false, false, 0);
        card.show_all();
    }

    pub fn export_to_file(&self, format: ExportFormat, include_sources: bool) {
        let Some(mut article) = self.current_article() else { return };
        if !include_sources {
            article.sources.clear();
        }
        if self.preview {
            self.set_status(&tr("Vorschau: Export nicht aktiv", "Preview: export disabled"));
            self.close_modal();
            return;
        }
        let title = if article.title.trim().is_empty() {
            "artikel".to_string()
        } else {
            article
                .title
                .chars()
                .map(|c| if c.is_alphanumeric() { c } else { '-' })
                .collect::<String>()
                .trim_matches('-')
                .to_string()
        };
        let dialog = FileChooserDialog::with_buttons(
            Some(&tr("Exportieren", "Export")),
            Some(&self.win),
            FileChooserAction::Save,
            &[("Abbrechen", gtk::ResponseType::Cancel), ("Speichern", gtk::ResponseType::Accept)],
        );
        dialog.set_current_name(&format!("{title}.{}", format.extension()));
        let accepted = dialog.run() == gtk::ResponseType::Accept;
        let path = dialog.filename();
        dialog.close();
        let Some(path) = path.filter(|_| accepted) else { return };
        self.close_modal();
        let blocks = self.blocks.borrow().clone();
        match export_article(format, &article, &blocks, &path) {
            Ok(()) => self.set_status(&format!("{}: {}", tr("Exportiert", "Exported"), path.display())),
            Err(err) => self.set_status(&format!("{}: {err}", tr("Export fehlgeschlagen", "Export failed"))),
        }
    }

    pub fn export_html(&self) {
        let Some(article) = self.current_article() else { return };
        if self.preview {
            self.set_status(&tr("Vorschau: Export nicht aktiv", "Preview: export disabled"));
            self.close_modal();
            return;
        }
        let dialog = FileChooserDialog::with_buttons(
            Some(&tr("HTML exportieren", "Export HTML")),
            Some(&self.win),
            FileChooserAction::Save,
            &[("Abbrechen", gtk::ResponseType::Cancel), ("Speichern", gtk::ResponseType::Accept)],
        );
        dialog.set_current_name("artikel.html");
        let accepted = dialog.run() == gtk::ResponseType::Accept;
        let path = dialog.filename();
        dialog.close();
        let Some(path) = path.filter(|_| accepted) else { return };
        self.close_modal();
        let html = format!(
            "<!doctype html><html lang=\"de\"><head><meta charset=\"utf-8\"><title>{}</title></head><body><h1>{}</h1>{}</body></html>",
            blocks::escape_html(&article.title),
            blocks::escape_html(&article.title),
            article.content
        );
        match std::fs::write(&path, html) {
            Ok(()) => self.set_status(&format!("{}: {}", tr("Exportiert", "Exported"), path.display())),
            Err(err) => self.set_status(&format!("{}: {err}", tr("Export fehlgeschlagen", "Export failed"))),
        }
    }

    pub fn pick_author(&self) {
        let Some(article) = self.current_article() else { return };
        let used: Vec<i64> = if article.ppma_authors.is_empty() {
            article.author_ids.clone()
        } else {
            article.ppma_authors.clone()
        };
        let catalog: Vec<Term> = self
            .cat
            .borrow()
            .authors
            .iter()
            .filter(|t| !used.contains(&t.id))
            .cloned()
            .collect();
        let items: Vec<(i64, String)> = catalog.into_iter().map(|t| (t.id, t.name)).collect();
        self.open_picker(&tr("Autor hinzufügen", "Add author"), items, Rc::new(|app, id| {
            if let Some(a) = app.current_article() {
                let mut a = a;
                if a.ppma_authors.is_empty() {
                    a.ppma_authors = a.author_ids.clone();
                }
                if !a.ppma_authors.contains(&id) {
                    a.ppma_authors.push(id);
                }
                app.set_article(a);
                app.touch_edit();
                app.refresh_editor_meta();
                app.refresh_tab();
            }
        }));
    }

    pub fn pick_taxonomy(&self, kind: usize) {
        let Some(article) = self.current_article() else { return };
        let (catalog, used) = match kind {
            0 => (self.cat.borrow().categories.clone(), article.category_ids.clone()),
            1 => (self.cat.borrow().tags.clone(), article.tag_ids.clone()),
            _ => (self.cat.borrow().series.clone(), article.series_ids.clone()),
        };
        let items: Vec<(i64, String)> = catalog
            .into_iter()
            .filter(|t| !used.contains(&t.id))
            .map(|t| (t.id, t.name))
            .collect();
        let title = match kind {
            0 => tr("Kategorie hinzufügen", "Add category"),
            1 => tr("Schlagwort hinzufügen", "Add tag"),
            _ => tr("Serie hinzufügen", "Add series"),
        };
        self.open_picker(&title, items, Rc::new(move |app, id| app.add_taxonomy(kind, id)));
    }

    pub fn open_status_modal(&self) {
        let card = self.open_modal(&tr("Status wählen", "Choose status"), 420);
        let scroll = ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
        scroll.set_policy(PolicyType::Never, PolicyType::Automatic);
        scroll.set_max_content_height(320);
        scroll.set_min_content_height(220);
        scroll.set_propagate_natural_height(true);
        let list = Box::new(Orientation::Vertical, 4);
        list.set_margin_bottom(8);
        let current = self.current_article().map(|a| a.status).unwrap_or_default();
        let base: Vec<(String, String)> = crate::article::RAIL_GROUPS
            .iter()
            .map(|s| (s.to_string(), crate::article::rail_group_label(s, english())))
            .collect();
        let statuses = self.cat.borrow().statuses.clone();
        let mut seen_names: Vec<String> = base.iter().map(|(_, n)| n.to_lowercase()).collect();
        let mut custom: Vec<(String, String)> = Vec::new();
        for st in statuses.iter() {
            if base.iter().any(|(slug, _)| slug == &st.slug) {
                continue;
            }
            let lower = st.name.to_lowercase();
            if seen_names.contains(&lower) {
                continue;
            }
            seen_names.push(lower);
            custom.push((st.slug.clone(), st.name.clone()));
        }
        for (title, items) in [tr("Redaktion", "Workflow"), tr("Rubriken & Formate", "Sections & formats")].into_iter().zip([base, custom]) {
            if items.is_empty() {
                continue;
            }
            list.pack_start(&lbl(&title, "pica-group-label"), false, false, 0);
            for (slug, name) in items {
                let label = if slug == current {
                    format!("✓ {name}")
                } else {
                    name.clone()
                };
                let b = gtk::Button::new();
                b.set_focus_on_click(false);
                let l = Label::new(Some(&label));
                l.set_xalign(0.0);
                b.add(&l);
                style(&b, "pica-picker-row");
                if slug == current {
                    b.style_context().add_class("selected");
                }
                let app = self.clone();
                b.connect_clicked(move |_| {
                    app.close_modal();
                    app.apply_status(&slug);
                });
                list.pack_start(&b, false, false, 0);
            }
        }
        scroll.add(&list);
        card.pack_start(&scroll, true, true, 0);
        let cancel = btn(&tr("Abbrechen", "Cancel"), "pica-ghost");
        cancel.set_margin_top(6);
        let app = self.clone();
        cancel.connect_clicked(move |_| app.close_modal());
        card.pack_start(&cancel, false, false, 0);
        card.show_all();
    }

    fn open_picker(&self, title: &str, items: Vec<(i64, String)>, on_pick: Rc<dyn Fn(&App, i64)>) {
        let card = self.open_modal(title, 360);
        if items.is_empty() {
            card.pack_start(
                &lbl(&tr("Keine weiteren Einträge verfügbar.", "No further entries available."), "pica-empty"),
                false,
                false,
                0,
            );
        }
        for (id, name) in items {
            let b = list_item(&name);
            let app = self.clone();
            let on_pick = on_pick.clone();
            b.connect_clicked(move |_| {
                app.close_modal();
                on_pick(&app, id);
            });
            card.pack_start(&b, false, false, 0);
        }
        let cancel = btn(&tr("Abbrechen", "Cancel"), "pica-link");
        let app = self.clone();
        cancel.connect_clicked(move |_| app.close_modal());
        card.pack_start(&cancel, false, false, 0);
        card.show_all();
    }
}

// ---------------------------------------------------------------------------
// Preview mode
// ---------------------------------------------------------------------------

impl App {
    pub fn enter_preview(&self, state: PreviewState) {
        *self.cat.borrow_mut() = super::Catalogs {
            categories: preview::fake_categories(),
            tags: preview::fake_tags(),
            authors: preview::fake_authors(),
            series: preview::fake_series(),
            statuses: state.statuses.clone(),
            media: state.media.clone(),
        };
        *self.notes.borrow_mut() = state.notes.clone();
        if let Some(rev) = state.revision.clone() {
            *self.revisions.borrow_mut() = vec![rev];
        }
        let mut records: Vec<DraftRecord> = state.list.iter().cloned().map(DraftRecord::new).collect();
        let mut active = DraftRecord::new(state.article.clone());
        active.dirty = false;
        if let Some(first) = records.first_mut() {
            let id = first.article.local_id.clone();
            active.article.local_id = id;
            *first = active.clone();
        } else {
            records.push(active.clone());
        }
        // Keep the active article on top of the list's draft group.
        *self.drafts.borrow_mut() = records;
        *self.group.borrow_mut() = active.article.status.clone();
        if !state.signed_in {
            *self.page.borrow_mut() = "login".into();
            self.stack.set_visible_child_name("login");
            self.login_site.set_text(&state.site.site_url);
            self.login_user.set_text(&state.user.username);
            self.login_pass.set_text("xxxx xxxx xxxx xxxx");
            self.login_status.set_text("");
            return;
        }
        self.login_btn.set_sensitive(false);
        self.stack.set_visible_child_name("main");
        match state.screen.as_str() {
            "offline" => {
                self.load_record(active.clone());
                *self.page.borrow_mut() = "offline".into();
                self.open_offline_overview();
            }
            "readonly" => {
                let mut a = active.clone();
                a.article.status = "publish".into();
                self.load_record(a);
                self.focus_mode.set(true);
                self.left_rail.set_visible(false);
                self.right_rail.set_visible(false);
                self.set_tab(0);
            }
            screen => {
                self.load_record(active.clone());
                match screen {
                    "inserter" => {
                        self.set_tab(0);
                        self.open_inserter_dialog();
                    }
                    "image" | "imageblock" => {
                        self.set_tab(0);
                        let idx = self
                            .blocks
                            .borrow()
                            .iter()
                            .position(|b| b.name == "core/image")
                            .unwrap_or(0);
                        self.open_image_dialog(Some(idx));
                    }
                    "imagepick" => {
                        self.set_tab(0);
                        let idx = self
                            .blocks
                            .borrow()
                            .iter()
                            .position(|b| b.name == "core/image")
                            .unwrap_or(0);
                        self.open_media_picker(Some(idx));
                    }
                    "details" => self.set_tab(0),
                    "export" => {
                        self.set_tab(0);
                        self.open_export_dialog();
                    }
                    "notes" => self.set_tab(3),
                    "flatlist" => self.set_tab(3),
                    "revisions" => self.set_tab(4),
                    "conflict" => {
                        self.set_tab(0);
                        self.open_conflict_dialog(active.clone());
                    }
                    "checklistmedia" => {
                        self.set_tab(2);
                        self.open_media_picker(None);
                    }
                    "statuses15" => {
                        self.set_tab(0);
                        self.open_status_modal();
                    }
                    _ => self.set_tab(0),
                }
            }
        }
        self.refresh_all();
    }
}


fn list_item(text: &str) -> gtk::Button {
    let b = gtk::Button::new();
    b.set_focus_on_click(false);
    let l = Label::new(Some(text));
    l.set_xalign(0.0);
    b.add(&l);
    style(&b, "pica-listitem");
    b
}
