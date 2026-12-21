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
    self, glib, prelude::*, Align, Box, Button, ComboBoxText, Entry, FileChooserAction,
    FileChooserDialog, Grid, Label, Orientation, PolicyType, ScrolledWindow, TextView,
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

    let card = Box::new(Orientation::Vertical, 12);
    card.set_halign(Align::Center);
    card.set_valign(Align::Center);
    card.set_vexpand(true);
    card.set_size_request(380, -1);
    style(&card, "pica-login-card");
    let logo = super::logo_image(44);
    logo.set_size_request(44, 44);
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
        let field = Box::new(Orientation::Vertical, 4);
        field.pack_start(&lbl(&label, "pica-field-label"), false, false, 0);
        field.pack_start(entry, false, false, 0);
        card.pack_start(&field, false, false, 0);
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

pub fn build_offline_page(win: &gtk::Window) -> (gtk::Box, Box, Label, Button, Button) {
    let page = Box::new(Orientation::Vertical, 0);
    page.set_hexpand(true);
    page.set_vexpand(true);
    style(&page, "pica-root");
    style(&page, "pica-editor-pane");
    let header = Box::new(Orientation::Horizontal, 8);
    header.set_margin_start(16);
    header.set_margin_end(16);
    header.set_margin_top(12);
    let title = lbl(&tr("Meine Entwürfe", "My drafts"), "pica-login-title");
    header.pack_start(&title, true, true, 0);
    let new_btn = btn(&tr("Neuer Artikel", "New article"), "pica-primary");
    new_btn.set_size_request(-1, 32);
    header.pack_start(&new_btn, false, false, 0);
    let controls = WindowControlsPill::new(win);
    header.pack_start(controls.widget(), false, false, 0);
    GlassWindow::attach_drag_handle(win, &header);
    page.pack_start(&header, false, false, 0);

    let banner_row = Box::new(Orientation::Horizontal, 8);
    style(&banner_row, "pica-offline-banner");
    banner_row.set_margin_start(16);
    banner_row.set_margin_end(16);
    banner_row.set_margin_top(12);
    let banner = lbl("", "pica-offline-banner-text");
    banner.set_line_wrap(true);
    banner.set_hexpand(true);
    let retry = btn(&tr("Erneut versuchen", "Try again"), "pica-ghost");
    retry.set_size_request(-1, 28);
    banner_row.pack_start(&lbl("!", "pica-offline-icon"), false, false, 0);
    banner_row.pack_start(&banner, true, true, 0);
    banner_row.pack_end(&retry, false, false, 0);
    page.pack_start(&banner_row, false, false, 0);

    let list = Box::new(Orientation::Vertical, 8);
    list.set_margin_start(16);
    list.set_margin_end(16);
    list.set_margin_top(12);
    let scroll = ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
    scroll.set_policy(PolicyType::Never, PolicyType::Automatic);
    scroll.add(&list);
    page.pack_start(&scroll, true, true, 0);
    (page, list, banner, new_btn, retry)
}

impl App {
    pub fn open_plain_modal(&self, width: i32, height: i32) -> Box {
        self.close_modal();
        let scrim = gtk::EventBox::new();
        scrim.set_visible_window(false);
        scrim.set_hexpand(true);
        scrim.set_vexpand(true);
        scrim.connect_draw(|_, cr| {
            cr.set_source_rgba(0.059, 0.078, 0.102, 0.46);
            cr.paint();
            glib::Propagation::Proceed
        });
        let outer = Box::new(Orientation::Vertical, 0);
        outer.set_halign(Align::Center);
        outer.set_valign(Align::Center);
        outer.set_margin_start(40);
        outer.set_margin_end(40);
        outer.set_margin_top(24);
        outer.set_margin_bottom(24);
        let card = Box::new(Orientation::Vertical, 12);
        card.set_size_request(width.clamp(320, 1000), height);
        style(&card, "pica-modal");
        outer.pack_start(&card, false, false, 0);
        scrim.add(&outer);
        // The scrim covers the window; clicks on the card still work.
        self.overlay.add_overlay(&scrim);
        scrim.show_all();
        self.modal_holder
            .borrow_mut()
            .replace(scrim.upcast::<gtk::Widget>());
        self.modal_open.set(true);
        card
    }

    pub fn open_modal(&self, title: &str, width: i32) -> Box {
        let card = self.open_plain_modal(width, -1);
        let title_row = Box::new(Orientation::Horizontal, 8);
        title_row.pack_start(&lbl(title, "pica-modal-title"), true, true, 0);
        card.pack_start(&title_row, false, false, 0);
        card.show_all();
        card
    }

    pub fn open_inserter_dialog(&self) {
        // Matches the classic inserter: a 716 x 448 glass panel with a search
        // field, three labelled columns, a keyboard hint and no footer button.
        let card = self.open_plain_modal(716, 448);
        card.set_spacing(12);
        let search = text_entry(&tr("Block suchen", "Search blocks"), "pica-entry");
        search.set_size_request(-1, 34);
        card.pack_start(&search, false, false, 0);

        let cols = Box::new(Orientation::Horizontal, 18);
        cols.set_vexpand(true);
        use blocks::NewBlockKind as K;
        let g_text = tr("Text", "Text");
        let g_media = tr("Medien", "Media");
        let g_struct = tr("Gliederung und Quellen", "Structure and sources");
        let groups: [(&str, &[(&str, K, &str)]); 3] = [
            (
                &g_text,
                &[
                    ("Absatz", K::Paragraph, "¶"),
                    ("Überschrift", K::Heading2, "H"),
                    ("Liste", K::List, "•"),
                    ("Zitat", K::Quote, "❝"),
                    ("Pullquote", K::Pullquote, "❞"),
                    ("Vers", K::Verse, "≡"),
                    ("Vorformatiert", K::Preformatted, "‹/›"),
                    ("Code", K::Code, "{ }"),
                ],
            ),
            (
                &g_media,
                &[("Bild", K::Image, "▣")],
            ),
            (
                &g_struct,
                &[
                    ("Trennlinie", K::Separator, "—"),
                    ("Abstand", K::Spacer, "↕"),
                    ("Fußnotenliste", K::Paragraph, "†"),
                ],
            ),
        ];
        let mut buttons: Vec<(String, Button)> = Vec::new();
        for (group_label, entries) in groups {
            let col = Box::new(Orientation::Vertical, 2);
            col.set_hexpand(true);
            col.set_size_request(210, -1);
            col.pack_start(&lbl(group_label, "pica-group-label"), false, false, 0);
            for (label, kind, glyph) in entries {
                let row = gtk::Button::new();
                row.set_focus_on_click(false);
                style(&row, "pica-inserter-row");
                row.set_size_request(-1, 32);
                let inner = Box::new(Orientation::Horizontal, 8);
                let icon = lbl(glyph, "pica-inserter-icon");
                icon.set_size_request(20, -1);
                icon.set_halign(Align::Center);
                let text = lbl(label, "pica-inserter-label");
                text.set_halign(Align::Start);
                inner.pack_start(&icon, false, false, 0);
                inner.pack_start(&text, true, true, 0);
                row.add(&inner);
                let footnotes_unsupported = *label == "Fußnotenliste";
                if footnotes_unsupported {
                    row.set_sensitive(false);
                    row.set_tooltip_text(Some(&tr(
                        "Für diesen Block gibt es noch keinen nativen Editor.",
                        "This block has no native editor yet.",
                    )));
                } else {
                    let app = self.clone();
                    let kind = *kind;
                    row.connect_clicked(move |_| {
                        app.close_modal();
                        app.insert_block(kind);
                    });
                }
                col.pack_start(&row, false, false, 0);
                buttons.push((label.to_lowercase(), row));
            }
            cols.pack_start(&col, true, true, 0);
        }
        card.pack_start(&cols, true, true, 0);
        let footer = Box::new(Orientation::Vertical, 0);
        let sep = gtk::Separator::new(Orientation::Horizontal);
        style(&sep, "pica-hairline");
        footer.pack_start(&sep, false, false, 0);
        let hint = lbl(
            &tr(
                "Pfeiltasten wählen · Eingabe fügt ein · Esc schließt",
                "Arrow keys select · Enter inserts · Esc closes",
            ),
            "pica-hint",
        );
        hint.set_margin_top(6);
        footer.pack_start(&hint, false, false, 0);
        card.pack_start(&footer, false, false, 0);
        let buttons = Rc::new(buttons);
        search.connect_changed(move |entry| {
            let needle = entry.text().to_lowercase();
            for (label, b) in buttons.iter() {
                b.set_visible(needle.is_empty() || label.contains(&needle));
            }
        });
        card.show_all();
    }

    pub fn open_image_dialog(&self, block_index: Option<usize>) {
        let Some(article) = self.current_article() else { return };
        let mut fields = if let Some(idx) = block_index {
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
        if fields.url.is_empty() && fields.id > 0 {
            if let Some(m) = self.cat.borrow().media.iter().find(|m| m.id == fields.id) {
                fields.url = m.url.clone();
            }
        }
        let card = self.open_plain_modal(960, 520);
        card.set_spacing(12);
        card.pack_start(&lbl(&tr("Bild und Nachweis", "Image and credit"), "pica-modal-title"), false, false, 0);
        let body = Box::new(Orientation::Horizontal, 24);
        body.set_vexpand(true);
        body.set_hexpand(true);

        // Left column: preview (440 wide), website preview below.
        let left = Box::new(Orientation::Vertical, 8);
        left.set_size_request(440, -1);
        let preview = Box::new(Orientation::Vertical, 0);
        style(&preview, "pica-imageframe");
        preview.set_size_request(440, 220);
        if !fields.url.is_empty() {
            let app_img = self.clone();
            let url = fields.url.clone();
            let preview_ref = preview.clone();
            glib::idle_add_local_once(move || {
                app_img.attach_thumbnail_cover(&preview_ref, &url, 438, 218);
            });
        } else {
            let ph_box = Box::new(Orientation::Vertical, 6);
            ph_box.set_valign(Align::Center);
            ph_box.set_halign(Align::Center);
            let icon = lbl("▣", "pica-imageframe-icon");
            icon.set_halign(Align::Center);
            let ph = lbl(
                &tr("Kein Bild", "No image"),
                "pica-hint",
            );
            ph.set_halign(Align::Center);
            ph_box.pack_start(&icon, false, false, 0);
            ph_box.pack_start(&ph, false, false, 0);
            preview.pack_start(&ph_box, true, true, 0);
        }
        left.pack_start(&preview, false, false, 0);
        left.pack_start(
            &lbl(&tr("So steht es auf der Website", "How it appears on the site"), "pica-hint"),
            false,
            false,
            0,
        );
        let web_card = Box::new(Orientation::Vertical, 2);
        style(&web_card, "pica-row-box");
        web_card.set_size_request(440, 88);
        let web_caption = lbl("", "pica-preview-caption");
        web_caption.set_ellipsize(gtk::pango::EllipsizeMode::End);
        web_caption.set_halign(Align::Start);
        let web_credit = lbl("", "pica-preview-credit");
        web_credit.set_halign(Align::Start);
        web_credit.set_line_wrap(true);
        web_card.pack_start(&web_caption, false, false, 0);
        web_card.pack_start(&web_credit, false, false, 0);
        left.pack_start(&web_card, false, false, 0);
        left.pack_start(&Box::new(Orientation::Vertical, 0), true, true, 0);
        body.pack_start(&left, false, false, 0);

        // Right column: form fields, each label sitting 4 px above its input.
        let right = Box::new(Orientation::Vertical, 10);
        right.set_hexpand(true);
        let make_field = |label: &str, value: &str, placeholder: &str| -> (Box, Entry) {
            let field = Box::new(Orientation::Vertical, 4);
            field.pack_start(&lbl(label, "pica-field-label"), false, false, 0);
            let e = text_entry(placeholder, "pica-entry");
            e.set_text(value);
            field.pack_start(&e, false, false, 0);
            (field, e)
        };
        let (caption_field, caption_e) = make_field(&tr("Bildunterschrift", "Caption"), &fields.caption, &tr("Was zeigt das Bild?", "What does the image show?"));
        right.pack_start(&caption_field, false, false, 0);
        let (alt_field, alt_e) = make_field(&tr("Alt-Text", "Alt text"), &fields.alt, &tr("Für blinde Leser", "For screen readers"));
        right.pack_start(&alt_field, false, false, 0);
        let (creator_field, creator_e) = make_field(&tr("Wer hat es gemacht? (Pflicht)", "Who made it? (required)"), &fields.credit_creator, &tr("Name", "Name"));
        let creator_error = lbl("", "pica-field-error");
        creator_error.set_no_show_all(true);
        creator_error.set_margin_top(2);
        creator_field.pack_start(&creator_error, false, false, 0);
        right.pack_start(&creator_field, false, false, 0);

        let origin_base: Vec<String> = vec![
            tr("Keine Angabe", "Not specified").to_string(),
            tr("Eigenes Foto", "Own photo").to_string(),
            tr("Wikimedia Commons", "Wikimedia Commons").to_string(),
            tr("Agentur", "Agency").to_string(),
            tr("Andere", "Other").to_string(),
        ];
        let license_base: Vec<String> = vec![
            tr("Keine Angabe", "Not specified").to_string(),
            "CC BY-SA 4.0".to_string(),
            "CC BY 4.0".to_string(),
            tr("Alle Rechte vorbehalten", "All rights reserved").to_string(),
        ];
        let build_model = |base: &[String], stored: &str| -> Vec<String> {
            let v = stored.trim();
            let mut out = Vec::new();
            if !v.is_empty() && !base.iter().any(|x| x == v) {
                out.push(v.to_string());
            }
            out.extend(base.iter().cloned());
            out
        };
        let origin_model = build_model(&origin_base, &fields.credit_origin);
        let license_model = build_model(&license_base, &fields.credit_license);
        let origin_combo = ComboBoxText::new();
        for item in &origin_model { origin_combo.append_text(item); }
        let origin_idx = origin_model
            .iter()
            .position(|x| x == fields.credit_origin.trim())
            .unwrap_or(0);
        origin_combo.set_active(Some(origin_idx as u32));
        style(&origin_combo, "pica-combo");
        let origin_field = Box::new(Orientation::Vertical, 4);
        origin_field.pack_start(&lbl(&tr("Herkunft", "Origin"), "pica-field-label"), false, false, 0);
        origin_field.pack_start(&origin_combo, false, false, 0);
        right.pack_start(&origin_field, false, false, 0);
        let license_combo = ComboBoxText::new();
        for item in &license_model { license_combo.append_text(item); }
        let license_idx = license_model
            .iter()
            .position(|x| x == fields.credit_license.trim())
            .unwrap_or(0);
        license_combo.set_active(Some(license_idx as u32));
        style(&license_combo, "pica-combo");
        let license_field = Box::new(Orientation::Vertical, 4);
        license_field.pack_start(&lbl(&tr("Lizenz", "License"), "pica-field-label"), false, false, 0);
        license_field.pack_start(&license_combo, false, false, 0);
        right.pack_start(&license_field, false, false, 0);
        let (link_field, link_e) = make_field(&tr("Link zur Quelle (freiwillig)", "Source link (optional)"), &fields.credit_link, "https://");
        right.pack_start(&link_field, false, false, 0);
        right.pack_start(&Box::new(Orientation::Vertical, 0), true, true, 0);
        body.pack_start(&right, true, true, 0);
        card.pack_start(&body, true, true, 0);

        let update_preview = {
            let web_caption = web_caption.clone();
            let web_credit = web_credit.clone();
            let caption_e = caption_e.clone();
            let creator_e = creator_e.clone();
            let origin_combo = origin_combo.clone();
            let license_combo = license_combo.clone();
            let none = tr("Keine Angabe", "Not specified").to_string();
            let own = tr("Eigenes Foto", "Own photo").to_string();
            let missing = tr("Name fehlt", "Name missing").to_string();
            Rc::new(move || {
                let caption = caption_e.text().to_string();
                web_caption.set_text(&caption);
                let creator = creator_e.text().trim().to_string();
                let origin = origin_combo.active_text().map(|s| s.to_string()).unwrap_or_default();
                let license = license_combo.active_text().map(|s| s.to_string()).unwrap_or_default();
                let mut parts: Vec<String> = Vec::new();
                if !origin.is_empty() && origin != none && origin != own {
                    parts.push(origin.clone());
                }
                if !license.is_empty() && license != none {
                    parts.push(license.clone());
                }
                let escaped_creator = glib::markup_escape_text(&creator).to_string();
                let escaped_license = glib::markup_escape_text(&license).to_string();
                if creator.is_empty() {
                    let line = if parts.is_empty() {
                        format!("Foto: {}", missing)
                    } else {
                        format!("{} · {}", glib::markup_escape_text(&parts.join(", ")), missing)
                    };
                    web_credit.set_markup(&line);
                } else {
                    let mut line = format!("Foto: {}", escaped_creator);
                    if !parts.is_empty() {
                        line.push_str(" / ");
                        if !license.is_empty() && license != none {
                            let without_license: Vec<String> = parts
                                .iter()
                                .filter(|p| **p != license)
                                .cloned()
                                .collect();
                            if !without_license.is_empty() {
                                line.push_str(&glib::markup_escape_text(&without_license.join(", ")));
                                line.push_str(", ");
                            }
                            line.push_str(&format!("<span underline=\"single\" foreground=\"#2563EB\">{}</span>", escaped_license));
                        } else {
                            line.push_str(&glib::markup_escape_text(&parts.join(", ")));
                        }
                    }
                    web_credit.set_markup(&line);
                }
            })
        };
        update_preview();
        {
            let up = update_preview.clone();
            caption_e.connect_changed(move |_| up());
        }
        {
            let up = update_preview.clone();
            creator_e.connect_changed(move |_| up());
        }
        {
            let up = update_preview.clone();
            origin_combo.connect_changed(move |_| up());
        }
        {
            let up = update_preview.clone();
            license_combo.connect_changed(move |_| up());
        }
        {
            let creator_e2 = creator_e.clone();
            let creator_error2 = creator_error.clone();
            creator_e.connect_changed(move |_| {
                if !creator_e2.text().trim().is_empty() {
                    creator_error2.set_visible(false);
                    creator_e2.style_context().remove_class("error");
                }
            });
        }

        let row = Box::new(Orientation::Horizontal, 12);
        row.set_halign(Align::End);
        let cancel = btn(&tr("Abbrechen", "Cancel"), "pica-ghost");
        let app = self.clone();
        cancel.connect_clicked(move |_| app.close_modal());
        let save = btn(&tr("Übernehmen", "Apply"), "pica-primary");
        let app = self.clone();
        let entries4 = (caption_e, alt_e, creator_e, link_e);
        let origin_combo2 = origin_combo.clone();
        let license_combo2 = license_combo.clone();
        let creator_error3 = creator_error.clone();
        save.connect_clicked(move |_| {
            let creator_text = entries4.2.text().trim().to_string();
            if creator_text.is_empty() {
                creator_error3.set_text(&tr(
                    "Wer das Bild gemacht hat, ist Pflicht.",
                    "Who made the image is required.",
                ));
                creator_error3.set_visible(true);
                entries4.2.style_context().add_class("error");
                entries4.2.grab_focus();
                return;
            }
            let updated = ImageFields {
                id: if block_index.is_some() {
                    app.blocks
                        .borrow()
                        .get(block_index.unwrap())
                        .and_then(|b| b.attr_i64("id"))
                        .unwrap_or(0)
                } else {
                    app.current_article().map(|a| a.featured_media_id).unwrap_or(0)
                },
                url: fields.url.clone(),
                caption: entries4.0.text().to_string(),
                alt: entries4.1.text().to_string(),
                credit_creator: creator_text,
                credit_origin: origin_combo2.active_text().map(|s| s.to_string()).unwrap_or_default(),
                credit_license: license_combo2.active_text().map(|s| s.to_string()).unwrap_or_default(),
                credit_link: entries4.3.text().to_string(),
            };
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
        let card = self.open_plain_modal(760, 580);
        card.set_spacing(12);
        card.pack_start(&lbl(&title, "pica-modal-title"), false, false, 0);

        let top = Box::new(Orientation::Horizontal, 8);
        let search = text_entry(&tr("Mediathek durchsuchen", "Search media library"), "pica-entry");
        search.set_hexpand(true);
        search.set_size_request(-1, 34);
        let upload = btn(&tr("Bild hochladen…", "Upload image…"), "pica-ghost");
        upload.set_size_request(-1, 34);
        upload.set_sensitive(!self.preview);
        top.pack_start(&search, true, true, 0);
        top.pack_start(&upload, false, false, 0);
        card.pack_start(&top, false, false, 0);

        let upload_alt = text_entry(&tr("Für blinde Leser", "For screen readers"), "pica-entry");
        let upload_caption = text_entry(&tr("Unter dem Bild", "Below the image"), "pica-entry");
        if !self.preview {
            let meta_row = Box::new(Orientation::Horizontal, 8);
            let alt_col = Box::new(Orientation::Vertical, 4);
            alt_col.set_hexpand(true);
            alt_col.pack_start(&lbl(&tr("Alt-Text (freiwillig)", "Alt text (optional)"), "pica-field-label"), false, false, 0);
            alt_col.pack_start(&upload_alt, false, false, 0);
            let cap_col = Box::new(Orientation::Vertical, 4);
            cap_col.set_hexpand(true);
            cap_col.pack_start(&lbl(&tr("Bildunterschrift (freiwillig)", "Caption (optional)"), "pica-field-label"), false, false, 0);
            cap_col.pack_start(&upload_caption, false, false, 0);
            meta_row.pack_start(&alt_col, true, true, 0);
            meta_row.pack_start(&cap_col, true, true, 0);
            card.pack_start(&meta_row, false, false, 0);
        }

        let media = self.cat.borrow().media.clone();
        let media_list: Rc<Vec<MediaItem>> = Rc::new(media);
        let selected: Rc<Cell<i64>> = Rc::new(Cell::new(0));
        let tiles: Rc<std::cell::RefCell<Vec<(String, Button)>>> =
            Rc::new(std::cell::RefCell::new(Vec::new()));
        let scroll = ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
        scroll.set_policy(PolicyType::Never, PolicyType::Automatic);
        scroll.set_vexpand(true);
        style(&scroll, "pica-scroll-plain");
        let grid = Grid::new();
        grid.set_column_spacing(8);
        grid.set_row_spacing(8);
        grid.set_halign(Align::Start);

        for (mi, item) in media_list.iter().enumerate() {
            let is_image = item.mime.is_empty() || item.mime.starts_with("image/");
            let tile = gtk::Button::new();
            tile.set_focus_on_click(false);
            style(&tile, "pica-picker-cell");
            tile.set_size_request(174, 138);
            if !is_image {
                tile.set_sensitive(false);
                tile.set_opacity(0.45);
            }
            let inner = Box::new(Orientation::Vertical, 4);
            inner.set_hexpand(true);
            inner.set_margin_start(6);
            inner.set_margin_end(6);
            inner.set_margin_top(6);
            inner.set_margin_bottom(6);
            let thumb = Box::new(Orientation::Vertical, 0);
            style(&thumb, "pica-picker-thumb");
            thumb.set_size_request(-1, 84);
            thumb.set_hexpand(true);
            if is_image && !item.url.is_empty() {
                let app_thumb = self.clone();
                let thumb_ref = thumb.clone();
                let thumb_url = item.url.clone();
                glib::idle_add_local_once(move || {
                    app_thumb.attach_thumbnail_cover(&thumb_ref, &thumb_url, 160, 84);
                });
            } else {
                let ph = lbl(
                    &tr(
                        if is_image { "Kein Vorschaubild" } else { "Keine Bildvorschau" },
                        if is_image { "No preview" } else { "No image preview" },
                    ),
                    "pica-hint",
                );
                ph.set_halign(Align::Center);
                ph.set_valign(Align::Center);
                thumb.pack_start(&ph, true, true, 0);
            }
            inner.pack_start(&thumb, false, false, 0);
            let name = if !is_image {
                tr("Kein Bild (nicht wählbar)", "No image (not selectable)").to_string()
            } else if item.title.trim().is_empty() {
                item.id.to_string()
            } else {
                item.title.clone()
            };
            let name_lbl = lbl(&name, "pica-picker-title");
            name_lbl.set_line_wrap(true);
            name_lbl.set_lines(2);
            name_lbl.set_ellipsize(gtk::pango::EllipsizeMode::End);
            name_lbl.set_halign(Align::Start);
            name_lbl.set_max_width_chars(22);
            inner.pack_start(&name_lbl, false, false, 0);
            tile.add(&inner);
            let id = item.id;
            if mi == 0 && is_image {
                selected.set(id);
                tile.style_context().add_class("selected");
            }
            let selected_clone = selected.clone();
            let tiles_ref = tiles.clone();
            tile.connect_clicked(move |b| {
                if !is_image {
                    return;
                }
                selected_clone.set(id);
                for (_, other) in tiles_ref.borrow().iter() {
                    other.style_context().remove_class("selected");
                }
                b.style_context().add_class("selected");
            });
            let row = (mi / 4) as i32;
            let col = (mi % 4) as i32;
            grid.attach(&tile, col, row, 1, 1);
            tiles.borrow_mut().push((name.to_lowercase(), tile));
        }
        if media_list.is_empty() {
            let empty = lbl(
                &tr(
                    "Keine Medien gefunden. Lade ein Bild hoch oder ändere die Suche.",
                    "No media found. Upload an image or change the search.",
                ),
                "pica-empty",
            );
            empty.set_halign(Align::Center);
            grid.attach(&empty, 0, 0, 4, 1);
        }
        scroll.add(&grid);
        card.pack_start(&scroll, true, true, 0);
        let tiles_filter = tiles.clone();
        search.connect_changed(move |entry| {
            let needle = entry.text().to_lowercase();
            for (name, b) in tiles_filter.borrow().iter() {
                b.set_visible(needle.is_empty() || name.contains(&needle));
            }
        });

        let upload_alt2 = upload_alt.clone();
        let upload_caption2 = upload_caption.clone();
        let app_up = self.clone();
        upload.connect_clicked(move |_| {
            app_up.upload_media_dialog_opts(
                block_index,
                &upload_alt2.text(),
                &upload_caption2.text(),
            );
        });

        let row = Box::new(Orientation::Horizontal, 12);
        row.set_halign(Align::End);
        let cancel = btn(&tr("Abbrechen", "Cancel"), "pica-ghost");
        let app = self.clone();
        cancel.connect_clicked(move |_| app.close_modal());
        let accept_label = if block_index.is_some() {
            tr("Bild übernehmen", "Use image")
        } else {
            tr("Als Beitragsbild übernehmen", "Use as featured image")
        };
        let accept = btn(&accept_label, "pica-primary");
        accept.set_sensitive(selected.get() > 0);
        let app = self.clone();
        let media_for_apply = media_list.clone();
        let accept_clone = accept.clone();
        accept.connect_clicked(move |_| {
            let id = selected.get();
            if id <= 0 {
                return;
            }
            let _ = &accept_clone;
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
        self.upload_media_dialog_opts(None, "", "");
    }

    pub fn upload_media_dialog_opts(&self, block_index: Option<usize>, alt: &str, caption: &str) {
        let dialog = FileChooserDialog::with_buttons(
            Some(&tr("Bild auswählen", "Choose image")),
            Some(&self.win),
            FileChooserAction::Open,
            &[("Abbrechen", gtk::ResponseType::Cancel), ("Hochladen", gtk::ResponseType::Accept)],
        );
        let f = gtk::FileFilter::new();
        f.set_name(Some(&tr("Bilder (*.png *.jpg *.jpeg *.webp *.gif)", "Images (*.png *.jpg *.jpeg *.webp *.gif)")));
        for pat in ["*.png", "*.jpg", "*.jpeg", "*.webp", "*.gif"] { f.add_pattern(pat); }
        dialog.add_filter(f);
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
        let alt = alt.to_string();
        let caption = caption.to_string();
        let app = self.clone();
        app.set_status(&tr("Bild wird hochgeladen…", "Uploading image…"));
        spawn_result(
            move || client.upload_media(&path, &alt, &caption),
            move |result| match result {
                Ok(item) => {
                    app.cat.borrow_mut().media.insert(0, item);
                    app.set_status(&tr("Bild hochgeladen", "Image uploaded"));
                    app.refresh_tab();
                    app.open_media_picker(block_index);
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
            let field = Box::new(Orientation::Vertical, 4);
            field.pack_start(&lbl(&label, "pica-field-label"), false, false, 0);
            let e = text_entry("", "pica-entry");
            e.set_text(&value);
            field.pack_start(&e, false, false, 0);
            card.pack_start(&field, false, false, 0);
            entries.push(e);
        }
        let row = Box::new(Orientation::Horizontal, 12);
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
        let field = Box::new(Orientation::Vertical, 4);
        field.pack_start(&lbl(&tr("Adresse", "Address"), "pica-field-label"), false, false, 0);
        let entry = text_entry("https://…", "pica-entry");
        field.pack_start(&entry, false, false, 0);
        card.pack_start(&field, false, false, 0);
        let row = Box::new(Orientation::Horizontal, 12);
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
        let row = Box::new(Orientation::Horizontal, 12);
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

    fn conflict_texts(&self, record: &DraftRecord, remote: Option<&crate::article::Article>) -> (String, String, String, String, String, String, String, String) {
        if self.preview {
            let local_time = "Deine Fassung, dieser Rechner, 17:12".to_string();
            let online_time = "Online, WordPress, 17:05".to_string();
            return (
                local_time,
                record.article.title.clone(),
                "Hier steht der Einstieg.".into(),
                "Dein neuer Absatz über die Öffnungszeiten.".into(),
                online_time,
                remote.map(|r| r.title.clone()).unwrap_or_else(|| record.article.title.clone()),
                "Hier steht der Einstieg.".into(),
                "Korrigierter Absatz aus der Redaktion.".into(),
            );
        }
        let local_plain = blocks::plain_text(&record.article.content);
        let remote_plain = remote
            .map(|r| blocks::plain_text(&r.content))
            .unwrap_or_default();
        let local_paras: Vec<&str> = local_plain
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .collect();
        let remote_paras: Vec<&str> = remote_plain
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .collect();
        let shared = local_paras
            .iter()
            .find(|p| remote_paras.contains(p))
            .copied()
            .unwrap_or("");
        let excerpt = if !record.article.excerpt.trim().is_empty() {
            record.article.excerpt.clone()
        } else {
            shared.chars().take(140).collect::<String>()
        };
        let local_changed = local_paras
            .iter()
            .find(|p| !remote_paras.contains(p))
            .copied()
            .unwrap_or("")
            .chars()
            .take(220)
            .collect::<String>();
        let online_changed = remote_paras
            .iter()
            .find(|p| !local_paras.contains(p))
            .copied()
            .unwrap_or("")
            .chars()
            .take(220)
            .collect::<String>();
        let local_time = format!(
            "{}, {}, {}",
            tr("Deine Fassung", "Your version"),
            tr("dieser Rechner", "this computer"),
            crate::ui::time_hhmm(&record.article.last_remote_modified, record.last_local_save)
        );
        let online_time = format!(
            "{}, WordPress, {}",
            tr("Online", "Online"),
            crate::ui::time_hhmm(
                remote.map(|r| r.last_remote_modified.as_str()).unwrap_or(""),
                0
            )
        );
        (
            local_time,
            record.article.title.clone(),
            excerpt.clone(),
            local_changed,
            online_time,
            remote
                .map(|r| r.title.clone())
                .unwrap_or_else(|| record.article.title.clone()),
            excerpt,
            online_changed,
        )
    }

    pub fn open_conflict_dialog(&self, record: DraftRecord) {
        let remote_owned = self.conflict_remote.borrow().clone();
        let remote_preview = if self.preview {
            preview::build("conflict").revisions.first().map(|r| crate::article::Article {
                content: r.content.clone(),
                title: r.title.clone(),
                ..Default::default()
            })
        } else {
            None
        };
        let remote = remote_owned.as_ref().or(remote_preview.as_ref());
        let (local_time, local_title, local_excerpt, local_changed, online_time, online_title, online_excerpt, online_changed) =
            self.conflict_texts(&record, remote);
        let card = self.open_plain_modal(820, -1);
        card.set_spacing(12);
        card.pack_start(
            &lbl(&tr("Dieser Artikel wurde online geändert", "This article changed online"), "pica-modal-title"),
            false,
            false,
            0,
        );
        let subtitle = lbl(
            &tr(
                "Seit du ihn geöffnet hast, wurde in WordPress gespeichert. Nichts wird überschrieben, bevor du wählst.",
                "It was saved in WordPress since you opened it. Nothing is overwritten until you choose.",
            ),
            "pica-acard-meta",
        );
        subtitle.set_line_wrap(true);
        card.pack_start(&subtitle, false, false, 0);
        let cols = Box::new(Orientation::Horizontal, 12);
        let cards = [
            (local_time, local_title, local_excerpt, local_changed, true),
            (online_time, online_title, online_excerpt, online_changed, false),
        ];
        for (time_s, title, excerpt, changed, local) in cards {
            let col = Box::new(Orientation::Vertical, 4);
            style(&col, "pica-conflict-card");
            col.set_size_request(-1, 156);
            col.set_hexpand(true);
            col.pack_start(&lbl(&time_s, "pica-hint"), false, false, 0);
            col.pack_start(&lbl(&title, "pica-acard-title"), false, false, 0);
            let ex = lbl(&excerpt, "pica-acard-meta");
            ex.set_line_wrap(true);
            col.pack_start(&ex, false, false, 0);
            if !changed.is_empty() {
                let escaped = glib::markup_escape_text(&changed).to_string();
                let bg = if local { "#DCEBFF" } else { "#FDE8C8" };
                let ch = lbl("", "pica-conflict-changed");
                ch.set_markup(&format!("<span background=\"{bg}\">{escaped}</span>"));
                ch.set_line_wrap(true);
                col.pack_start(&ch, false, false, 0);
            }
            cols.pack_start(&col, true, true, 0);
        }
        card.pack_start(&cols, false, false, 0);
        let bottom = Box::new(Orientation::Horizontal, 12);
        let reason = lbl(
            &tr(
                "Pica überschreibt die Online-Fassung nicht. Ersetzen geht nur im WordPress-Editor; speichere deine Fassung als Kopie oder lade die Online-Fassung.",
                "Pica does not overwrite the online version. Replacing it only works in the WordPress editor; save your version as a copy or load the online version.",
            ),
            "pica-hint",
        );
        reason.set_line_wrap(true);
        reason.set_hexpand(true);
        reason.set_max_width_chars(46);
        bottom.pack_start(&reason, true, true, 0);
        let load = btn(&tr("Online-Fassung laden", "Load online version"), "pica-ghost");
        let app = self.clone();
        load.connect_clicked(move |_| {
            app.close_modal();
            app.conflict_load_online_action();
        });
        let copy = btn(&tr("Meine als Kopie speichern", "Save mine as a copy"), "pica-primary");
        let app = self.clone();
        copy.connect_clicked(move |_| {
            app.close_modal();
            app.conflict_copy_action();
        });
        bottom.pack_end(&copy, false, false, 0);
        bottom.pack_end(&load, false, false, 0);
        card.pack_start(&bottom, false, false, 0);
        card.show_all();
    }

    pub fn conflict_copy_action(&self) {
        self.conflict_remote.borrow_mut().take();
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
        if let Some(remote) = self.conflict_remote.borrow_mut().take() {
            if let Some(mut current) = self.current.borrow_mut().as_mut() {
                crate::sync::apply_remote(&mut current.article, &remote);
                current.dirty = false;
            }
            let updated = self.current.borrow().clone();
            if let Some(updated) = updated {
                self.load_record(updated);
            }
            self.set_status(&tr("Online-Fassung geladen", "Online version loaded"));
            self.refresh_all();
            return;
        }
        if self.preview {
            let state = preview::build("conflict");
            if let Some(rev) = state.revisions.first() {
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
            let row = Box::new(Orientation::Horizontal, 12);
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
        let html_row = Box::new(Orientation::Horizontal, 12);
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
        sources_toggle.set_margin_start(12);
        let holder = include_sources.clone();
        sources_toggle.connect_toggled(move |c| holder.set(c.is_active()));
        card.pack_start(&sources_toggle, false, false, 0);
        let row = Box::new(Orientation::Horizontal, 12);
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
        style(&scroll, "pica-scroll-plain");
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
        let mut group_index = 0usize;
        for (title, items) in [tr("Redaktion", "Workflow"), tr("Rubriken & Formate", "Sections & formats")].into_iter().zip([base, custom]) {
            if items.is_empty() {
                continue;
            }
            let group_lbl = lbl(&title, "pica-group-label");
            group_lbl.set_margin_top(if group_index == 0 { 0 } else { 8 });
            group_index += 1;
            list.pack_start(&group_lbl, false, false, 0);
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
        cancel.set_margin_top(4);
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
        *self.revisions.borrow_mut() = state.revisions.clone();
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
                a.article.read_only = true;
                self.load_record(a);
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
                    "flatlist" => self.set_tab(0),
                    "revisions" => {
                        self.set_tab(4);
                        if self.compare_rev.get() == 0 {
                            if let Some(first) = state.revisions.first() {
                                self.compare_rev.set(first.id);
                                self.refresh_tab();
                            }
                        }
                    }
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
    style(&b, "pica-picker-row");
    b
}
