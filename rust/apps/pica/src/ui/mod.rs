//! Pica main window (Rust port of the Qt/QML layout).
//!
//! 1600x1000 frosted glass window with three columns: 220 px left rail,
//! editor canvas, 300 px right rail. Every panel, dialog and tab follows the
//! design reference in docs/reference/.

mod dialogs;
mod editor;
mod rail;

use crate::article::{Article, StatusOption};
use crate::blocks::Block;
use crate::i18n::{english, tr};
use crate::preview::PreviewState;
use crate::store::{now_millis, DraftRecord, DraftStore};
use crate::sync::{self, SyncState};
use crate::theme;
use crate::wp::{self, MediaItem, Note, Revision, Term, UserInfo, WpClient, WpError};
use finn_ui::{
    glass::{GlassWindow, WindowControlsPill},
    gtk::{
        self, gdk, glib, prelude::*, Align, Box, Button, Entry, EventBox, Label, ListBox,
        MenuButton, Orientation, Overlay, PolicyType, ScrolledWindow, SelectionMode, Stack,
        TextView,
    },
    style,
};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::mpsc::TryRecvError;
use std::time::{Duration, Instant};

#[derive(Clone, Default)]
pub struct Catalogs {
    pub categories: Vec<Term>,
    pub tags: Vec<Term>,
    pub authors: Vec<Term>,
    pub series: Vec<Term>,
    pub statuses: Vec<StatusOption>,
    pub media: Vec<MediaItem>,
}

#[derive(Clone)]
pub struct App {
    pub win: gtk::Window,
    pub overlay: Overlay,
    pub preview: bool,
    pub client: Rc<RefCell<WpClient>>,
    pub store: DraftStore,
    pub drafts: Rc<RefCell<Vec<DraftRecord>>>,
    pub current: Rc<RefCell<Option<DraftRecord>>>,
    pub blocks: Rc<RefCell<Vec<Block>>>,
    pub cat: Rc<RefCell<Catalogs>>,
    pub group: Rc<RefCell<String>>,
    pub tab: Rc<Cell<usize>>,
    pub focus_mode: Rc<Cell<bool>>,
    pub active_block: Rc<Cell<usize>>,
    pub selection: Rc<RefCell<Option<(usize, usize)>>>,
    pub conflict_remote: Rc<RefCell<Option<Article>>>,
    pub suppress: Rc<Cell<bool>>,
    pub in_flight: Rc<Cell<bool>>,
    pub last_edit: Rc<Cell<Option<Instant>>>,
    pub modal_open: Rc<Cell<bool>>,
    pub modal_holder: Rc<RefCell<Option<gtk::Widget>>>,
    pub toast_holder: Rc<RefCell<Option<gtk::Widget>>>,
    pub revisions: Rc<RefCell<Vec<Revision>>>,
    pub notes: Rc<RefCell<Vec<Note>>>,
    pub views: Rc<RefCell<Vec<Option<TextView>>>>,
    pub cards: Rc<RefCell<Vec<gtk::Box>>>,
    pub toolbars: Rc<RefCell<Vec<gtk::Box>>>,
    pub compare_rev: Rc<Cell<i64>>,
    pub page: Rc<RefCell<String>>,
    // layout
    pub stack: Stack,
    pub app_root: Box,
    pub left_rail: Box,
    pub right_rail: Box,
    pub editor_col: Box,
    // left rail widgets
    pub logo_lbl: gtk::Image,
    pub site_lbl: Label,
    pub host_lbl: Label,
    pub new_btn: Button,
    pub search: Entry,
    pub status_box: Box,
    pub article_list: ListBox,
    pub avatar_lbl: Label,
    pub account_name: Label,
    pub account_role: Label,
    pub signout_btn: Button,
    // header widgets
    pub save_dot: Label,
    pub save_state: Label,
    pub save_sub: Label,
    pub status_btn: MenuButton,
    pub focus_btn: Button,
    pub preview_btn: Button,
    pub export_btn: Button,
    pub submit_btn: Button,
    // editor widgets
    pub title_entry: Entry,
    pub byline: Label,
    pub blocks_box: Box,
    pub words_lbl: Label,
    pub readonly_banner: Box,
    // right rail widgets
    pub tabs_row: Box,
    pub tab_buttons: Rc<Vec<Button>>,
    pub tab_labels: Rc<Vec<Label>>,
    pub tab_badges: Rc<Vec<Label>>,
    pub tab_box: Box,
    // login / offline
    pub login_site: Entry,
    pub login_user: Entry,
    pub login_pass: Entry,
    pub login_status: Label,
    pub login_btn: Button,
    pub offline_list: Box,
    pub offline_banner: Label,
}

pub fn spawn_result<T, F, C>(work: F, on_done: C)
where
    T: Send + 'static,
    F: FnOnce() -> T + Send + 'static,
    C: FnOnce(T) + 'static,
{
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(work());
    });
    let mut callback = Some(on_done);
    glib::timeout_add_local(Duration::from_millis(50), move || match rx.try_recv() {
        Ok(value) => {
            if let Some(cb) = callback.take() {
                cb(value);
            }
            glib::ControlFlow::Break
        }
        Err(TryRecvError::Empty) => glib::ControlFlow::Continue,
        Err(TryRecvError::Disconnected) => glib::ControlFlow::Break,
    });
}

/// HH:MM from a WordPress ISO timestamp or a local epoch-millisecond stamp.
pub fn time_hhmm(iso: &str, epoch_ms: u64) -> String {
    if let Some(t_pos) = iso.find('T') {
        let rest = &iso[t_pos + 1..];
        if rest.len() >= 5 {
            return rest[..5].to_string();
        }
    }
    let secs = (epoch_ms / 1000) as i64;
    if secs > 0 {
        return glib::DateTime::from_unix_local(secs)
            .ok()
            .and_then(|d| d.format("%H:%M").ok())
            .map(|g| g.to_string())
            .unwrap_or_default();
    }
    String::new()
}

/// Short localized date + time: "19.12., 09:41" (prefix from ISO or epoch).
pub fn time_day_hhmm(iso: &str, epoch_ms: u64) -> String {
    if iso.len() >= 16 && iso.as_bytes().get(4) == Some(&b'-') {
        let year = &iso[0..4];
        let month = &iso[5..7];
        let day = &iso[8..10];
        return format!("{day}.{month}.{year}, {}", &iso[11..16]);
    }
    let hhmm = time_hhmm("", epoch_ms);
    if hhmm.is_empty() {
        return String::new();
    }
    let secs = (epoch_ms / 1000) as i64;
    glib::DateTime::from_unix_local(secs)
        .ok()
        .and_then(|d| d.format("%d.%m.%Y, ").ok())
        .map(|g| format!("{g}{hhmm}"))
        .unwrap_or(hhmm)
}

/// German label for a WordPress role slug.
pub fn role_label(role: &str, english: bool) -> String {
    match role.to_ascii_lowercase().as_str() {
        "administrator" => if english { "Administrator" } else { "Administrator" }.into(),
        "editor" => if english { "Editor" } else { "Redakteur" }.into(),
        "author" => if english { "Author" } else { "Autor" }.into(),
        "contributor" => if english { "Contributor" } else { "Mitarbeiter" }.into(),
        "subscriber" => if english { "Subscriber" } else { "Abonnent" }.into(),
        "pica_junior_reporter" => if english { "Junior reporter" } else { "Junior-Reporter" }.into(),
        other if other.is_empty() => String::new(),
        other => other.to_string(),
    }
}

pub fn lbl(text: &str, class: &str) -> Label {
    let l = Label::new(Some(text));
    l.set_xalign(0.0);
    if !class.is_empty() {
        style(&l, class);
    }
    l
}

/// Left-aligned link-style button with an ellipsized, xalign-0 label.
pub fn link_btn(text: &str, class: &str) -> Button {
    let b = Button::new();
    b.set_focus_on_click(false);
    let l = Label::new(Some(text));
    l.set_xalign(0.0);
    b.add(&l);
    if !class.is_empty() {
        style(&b, class);
    }
    b
}

pub fn btn(text: &str, class: &str) -> Button {
    let b = Button::with_label(text);
    b.set_focus_on_click(false);
    if !class.is_empty() {
        style(&b, class);
    }
    b
}

pub fn scrolled_v(child: &impl IsA<gtk::Widget>) -> ScrolledWindow {
    let s = ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
    s.set_policy(PolicyType::Never, PolicyType::Automatic);
    s.add(child);
    s
}

pub fn text_entry(placeholder: &str, class: &str) -> Entry {
    let e = Entry::new();
    e.set_placeholder_text(Some(placeholder));
    style(&e, class);
    e
}

/// Drawing area that paints a pixbuf with rounded corners clipped in cairo.
fn pixbuf_area(pixbuf: finn_ui::gtk::gdk_pixbuf::Pixbuf, radius: f64) -> gtk::DrawingArea {
    let w = pixbuf.width().max(1);
    let h = pixbuf.height().max(1);
    let area = gtk::DrawingArea::new();
    area.set_size_request(w, h);
    area.set_halign(Align::Center);
    area.set_valign(Align::Center);
    area.connect_draw(move |_, cr| {
        let r = radius.min(w as f64 / 2.0).min(h as f64 / 2.0);
        finn_ui::glass::rounded_rect_path(cr, 0.0, 0.0, w as f64, h as f64, r);
        cr.clip();
        cr.set_source_pixbuf(&pixbuf, 0.0, 0.0);
        let _ = cr.paint();
        glib::Propagation::Proceed
    });
    area
}

/// The Pica app icon with transparent background, scaled to `size` px.
pub fn logo_image(size: i32) -> gtk::Image {
    let bytes = include_bytes!("../../../../../assets/icons/pica-logo.png");
    if let Ok(pb) = finn_ui::media::load_image_bytes(bytes) {
        let scaled = pb
            .scale_simple(size, size, finn_ui::gtk::gdk_pixbuf::InterpType::Bilinear)
            .unwrap_or(pb);
        let img = gtk::Image::from_pixbuf(Some(&scaled));
        img.set_halign(Align::Center);
        img.set_valign(Align::Center);
        return img;
    }
    let img = gtk::Image::from_icon_name(Some("image-x-generic"), gtk::IconSize::LargeToolbar);
    img.set_size_request(size, size);
    img
}

/// Small monochrome lock glyph for read-only article rows.
pub fn lock_icon() -> gtk::DrawingArea {
    let area = gtk::DrawingArea::new();
    area.set_size_request(10, 12);
    area.set_halign(Align::Center);
    area.set_valign(Align::Center);
    area.set_can_focus(false);
    area.connect_draw(|_, cr| {
        cr.set_source_rgba(0.32, 0.36, 0.42, 0.85);
        cr.set_line_width(1.3);
        // shackle
        cr.arc(5.0, 4.5, 2.6, std::f64::consts::PI, 2.0 * std::f64::consts::PI);
        cr.stroke();
        // body
        cr.rectangle(1.5, 5.0, 7.0, 6.0);
        cr.fill();
        glib::Propagation::Proceed
    });
    area
}

/// TextView wrapped in an overlay whose muted placeholder is visible only
/// while the buffer is empty.
pub fn text_area_with_placeholder(
    placeholder: &str,
    class: &str,
    width: i32,
    height: i32,
) -> (Box, TextView) {
    let view = TextView::new();
    view.set_wrap_mode(gtk::WrapMode::WordChar);
    view.set_left_margin(2);
    view.set_right_margin(2);
    view.set_top_margin(2);
    view.set_bottom_margin(2);
    view.set_size_request(width, height);
    style(&view, class);
    let overlay = Overlay::new();
    overlay.set_hexpand(true);
    view.set_hexpand(true);
    overlay.add(&view);
    let boxed = Box::new(Orientation::Vertical, 0);
    boxed.set_hexpand(true);
    if class == "pica-textarea" {
        style(&boxed, "pica-textarea-box");
        style(&view, "pica-textarea-inner");
    }
    boxed.pack_start(&overlay, true, true, 0);
    let hint = lbl(placeholder, "pica-hint");
    hint.set_halign(Align::Start);
    hint.set_valign(Align::Start);
    hint.set_margin_start(8);
    hint.set_margin_top(7);
    hint.set_can_focus(false);
    hint.set_no_show_all(true);
    overlay.add_overlay(&hint);
    overlay.set_overlay_pass_through(&hint, true);
    if let Some(buffer) = view.buffer() {
        let hint_clone = hint.clone();
        let initial = {
            let (s, e) = buffer.bounds();
            buffer.text(&s, &e, false).map(|g| g.to_string()).unwrap_or_default()
        };
        hint.set_visible(initial.is_empty());
        buffer.connect_changed(move |b| {
            let (s, e) = b.bounds();
            let text = b.text(&s, &e, false).map(|g| g.to_string()).unwrap_or_default();
            hint_clone.set_visible(text.is_empty());
        });
    }
    (boxed, view)
}

impl App {
    pub fn signed_in(&self) -> bool {
        self.client.borrow().is_signed_in() || self.preview
    }

    pub fn set_status(&self, text: &str) {
        if text.is_empty() {
            if let Some(w) = self.toast_holder.borrow_mut().take() {
                self.overlay.remove(&w);
            }
            return;
        }
        let label = lbl(text, "pica-toast");
        label.set_halign(Align::Center);
        label.set_valign(Align::End);
        label.set_margin_bottom(28);
        label.show();
        if let Some(old) = self.toast_holder.borrow_mut().replace(label.clone().upcast::<gtk::Widget>()) {
            self.overlay.remove(&old);
        }
        self.overlay.add_overlay(&label);
        let holder = self.toast_holder.clone();
        let overlay = self.overlay.clone();
        glib::timeout_add_seconds_local(3, move || {
            if let Some(w) = holder.borrow_mut().take() {
                overlay.remove(&w);
            }
            glib::ControlFlow::Break
        });
    }

    pub fn save_label(&self) -> (String, &'static str, String) {
        let current = self.current.borrow();
        let Some(record) = current.as_ref() else {
            return (tr("Kein Entwurf geöffnet", "No draft open"), "mute", String::new());
        };
        let a = &record.article;
        let state = sync::sync_state(a);
        let time = time_hhmm(&a.last_remote_modified, record.last_local_save);
        let (base, tone) = match state {
            SyncState::Synced => (tr("In WordPress gespeichert", "Saved in WordPress"), "ok"),
            SyncState::PendingUpload | SyncState::LocalOnly => {
                (tr("Wartet auf Upload", "Waiting for upload"), "warn")
            }
            SyncState::OnlineChanged => (tr("Online geändert", "Changed online"), "danger"),
            SyncState::ReadOnly => (tr("Nur lesen", "Read only"), "mute"),
        };
        let text = if time.is_empty() { base } else { format!("{base}, {time}") };
        (text, tone, format!("{} · {}", self.site_name(), self.account_name()))
    }

    pub fn refresh_header(&self) {
        let (state, tone, sub) = self.save_label();
        self.save_state.set_text(&state);
        let ctx = self.save_dot.style_context();
        for c in ["ok", "warn", "danger", "mute"] {
            ctx.remove_class(c);
        }
        if tone != "ok" {
            ctx.add_class(tone);
        }
        self.save_sub.set_text(&sub);
        let (site, name) = (
            self.cat.borrow().statuses.clone(),
            self.current
                .borrow()
                .as_ref()
                .map(|r| r.article.status.clone())
                .unwrap_or_default(),
        );
        let _ = site;
        let status_name = crate::article::status_label_in(&name, &self.cat.borrow().statuses, english());
        self.status_btn.set_label(&format!("{status_name} ▾"));
        let has_article = self.current.borrow().is_some();
        let editable = self
            .current
            .borrow()
            .as_ref()
            .map(|r| r.article.is_editable_content())
            .unwrap_or(false);
        for b in [&self.focus_btn, &self.preview_btn, &self.export_btn] {
            b.set_sensitive(has_article);
        }
        self.submit_btn.set_sensitive(has_article && editable);
        self.status_btn.set_sensitive(has_article && editable);
        let title = self.header_title();
        self.win.set_title(&format!("Pica — {title}"));
    }

    pub fn header_title(&self) -> String {
        let current = self.current.borrow();
        let Some(record) = current.as_ref() else {
            return tr("Pica", "Pica");
        };
        if !record.article.title.trim().is_empty() {
            return record.article.title.clone();
        }
        let blocks = self.blocks.borrow();
        let summary = crate::blocks::summary_text(&blocks);
        if summary.is_empty() {
            tr("Ohne Titel", "Untitled")
        } else {
            summary.chars().take(60).collect()
        }
    }

    pub fn site_name(&self) -> String {
        if self.preview {
            return "Deine Zeitung".into();
        }
        self.client
            .borrow()
            .site()
            .map(|s| s.name.clone())
            .unwrap_or_else(|| tr("Keine Website verbunden", "No site connected"))
    }

    pub fn account_name(&self) -> String {
        if self.preview {
            return "Name Eins".into();
        }
        self.client
            .borrow()
            .user()
            .map(|u| u.name.clone())
            .unwrap_or_else(|| tr("Nicht angemeldet", "Not signed in"))
    }

    pub fn account_role(&self) -> String {
        if self.preview {
            return "Autor".into();
        }
        self.client
            .borrow()
            .user()
            .map(|u| {
                u.roles
                    .iter()
                    .map(|r| role_label(r, english()))
                    .filter(|r| !r.is_empty())
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_default()
    }

    pub fn current_article(&self) -> Option<Article> {
        self.current.borrow().as_ref().map(|r| r.article.clone())
    }

    pub fn set_article(&self, article: Article) {
        if let Some(record) = self.current.borrow_mut().as_mut() {
            record.article = article;
        }
    }

    pub fn touch_edit(&self) {
        if self.suppress.get() {
            return;
        }
        if self.preview {
            self.refresh_header();
            return;
        }
        if let Some(record) = self.current.borrow_mut().as_mut() {
            if !record.article.is_editable_content() {
                return;
            }
            record.article.pending_upload = true;
            record.dirty = true;
        }
        self.last_edit.set(Some(Instant::now()));
        self.refresh_header();
        self.refresh_sidebar();
    }

    pub fn save_local(&self) {
        self.last_edit.set(None);
        if self.preview {
            return;
        }
        let Some(mut record) = self.current.borrow().clone() else { return };
        record.last_local_save = now_millis();
        record.article.content = crate::blocks::serialize_blocks(&self.blocks.borrow());
        record.dirty = !matches!(sync::sync_state(&record.article), SyncState::Synced);
        if let Err(err) = self.store.save(&record) {
            self.set_status(&format!("{}: {err}", tr("Speichern fehlgeschlagen", "Save failed")));
            return;
        }
        *self.current.borrow_mut() = Some(record.clone());
        {
            let mut drafts = self.drafts.borrow_mut();
            if let Some(existing) = drafts
                .iter_mut()
                .find(|d| d.article.local_id == record.article.local_id)
            {
                *existing = record.clone();
            } else {
                drafts.insert(0, record.clone());
            }
            drafts.sort_by(|a, b| b.last_local_save.cmp(&a.last_local_save));
        }
        self.refresh_header();
        self.refresh_sidebar();
    }

    pub fn load_record(&self, record: DraftRecord) {
        let (blocks, _) = crate::blocks::parse_blocks(&record.article.content);
        *self.blocks.borrow_mut() = blocks;
        self.suppress.set(true);
        self.title_entry.set_text(&record.article.title);
        self.suppress.set(false);
        self.selection.borrow_mut().take();
        self.active_block.set(0);
        *self.current.borrow_mut() = Some(record);
        self.rebuild_editor();
        self.refresh_all();
        self.load_catalogs_async();
        self.load_notes_and_revisions_async();
    }

    pub fn load_catalogs_async(&self) {
        if self.preview || !self.client.borrow().is_signed_in() {
            return;
        }
        let client = WpClient::clone(&self.client.borrow());
        let app = self.clone();
        spawn_result(
            move || {
                let categories = client.list_categories(100).unwrap_or_default();
                let tags = client.list_tags(100).unwrap_or_default();
                let authors = client.list_authors(100).unwrap_or_default();
                let series = client.list_series(100).unwrap_or_default();
                let statuses = client.list_statuses().unwrap_or_default();
                let media = client.list_media("").unwrap_or_default();
                (categories, tags, authors, series, statuses, media)
            },
            move |(categories, tags, authors, series, statuses, media)| {
                let mut cat = app.cat.borrow_mut();
                cat.categories = categories;
                cat.tags = tags;
                cat.authors = authors;
                cat.series = series;
                if !statuses.is_empty() {
                    cat.statuses = statuses;
                }
                cat.media = media;
                drop(cat);
                app.refresh_sidebar();
                app.refresh_header();
                app.refresh_tab();
            },
        );
    }

    pub fn load_notes_and_revisions_async(&self) {
        if self.preview || !self.client.borrow().is_signed_in() {
            return;
        }
        let Some(article) = self.current_article() else { return };
        if article.remote_id <= 0 {
            return;
        }
        let client = WpClient::clone(&self.client.borrow());
        let app = self.clone();
        spawn_result(
            move || {
                (
                    client.list_revisions(article.remote_id).unwrap_or_default(),
                    client.list_notes(article.remote_id).unwrap_or_default(),
                )
            },
            move |(revisions, notes)| {
                *app.revisions.borrow_mut() = revisions;
                *app.notes.borrow_mut() = notes;
                if app.tab.get() == 3 || app.tab.get() == 4 {
                    app.refresh_tab();
                }
            },
        );
    }

    pub fn refresh_all(&self) {
        self.refresh_sidebar();
        self.refresh_header();
        self.refresh_tab();
    }

    pub fn new_article(&self) {
        let mut article = Article::new_local();
        if let Some(site) = self.client.borrow().site() {
            article.site_url = site.site_url.clone();
        }
        article.status = self.group.borrow().clone();
        let record = DraftRecord::new(article);
        if !self.preview {
            let _ = self.store.save(&record);
            self.drafts.borrow_mut().insert(0, record.clone());
        }
        self.load_record(record);
        self.title_entry.grab_focus();
    }

    pub fn open_article(&self, local_id: &str) {
        let record = self
            .drafts
            .borrow()
            .iter()
            .find(|d| d.article.local_id == local_id)
            .cloned();
        if let Some(record) = record {
            if record.article.remote_id > 0
                && record.article.content.trim().is_empty()
                && record.article.site_url == self.client.borrow().site_url()
                && !self.preview
            {
                let client = WpClient::clone(&self.client.borrow());
                let app = self.clone();
                let remote_id = record.article.remote_id;
                let mut base = record.clone();
                self.set_status(&tr("Lade Artikel …", "Loading article …"));
                spawn_result(
                    move || client.get_post(remote_id),
                    move |result| match result {
                        Ok(remote) => {
                            let mut article = remote;
                            article.local_id = base.article.local_id.clone();
                            article.site_url = base.article.site_url.clone();
                            base.article = article;
                            app.save_record_only(&base);
                            app.load_record(base);
                            app.set_status("");
                        }
                        Err(err) => app.set_status(&err.user_message(english())),
                    },
                );
            } else {
                self.load_record(record);
            }
        }
    }

    fn save_record_only(&self, record: &DraftRecord) {
        if self.preview {
            return;
        }
        let _ = self.store.save(record);
    }

    pub fn upload_async(&self, submit: bool) {
        if self.in_flight.get() {
            return;
        }
        if self.preview {
            self.set_status(&tr(
                "Vorschau: Upload ist hier nicht aktiv",
                "Preview: upload is not active here",
            ));
            return;
        }
        if !self.client.borrow().is_signed_in() {
            self.set_status(&tr("Nicht angemeldet", "Not signed in"));
            return;
        }
        let Some(mut record) = self.current.borrow().clone() else { return };
        record.article.content = crate::blocks::serialize_blocks(&self.blocks.borrow());
        if !record.article.is_editable_content() {
            self.set_status(&tr("Nur lesbar, kein Upload", "Read only, nothing uploaded"));
            return;
        }
        let mut article = record.article.clone();
        if submit {
            article.status = "pending".into();
            article.pending_upload = true;
        }
        if !submit && !article.pending_upload {
            self.set_status(&tr("Keine Änderungen", "Nothing to upload"));
            return;
        }
        self.in_flight.set(true);
        self.set_status(&tr("Lade hoch …", "Uploading …"));
        let client = WpClient::clone(&self.client.borrow());
        let app = self.clone();
        spawn_result(
            move || wp::upload_article(&client, &article),
            move |result| {
                app.in_flight.set(false);
                match result {
                    Ok(wp::UploadResult::Synced(remote)) => {
                        let mut merged = app.current_article().unwrap_or_default();
                        if submit {
                            merged.status = "pending".into();
                        }
                        sync::note_synced(&mut merged, &remote);
                        app.set_article(merged);
                        if let Some(rec) = app.current.borrow_mut().as_mut() {
                            rec.dirty = false;
                        }
                        app.save_local();
                        app.refresh_all();
                        app.set_status(&if submit {
                            tr("Zur Prüfung eingereicht", "Submitted for review")
                        } else {
                            tr("In WordPress gespeichert", "Saved in WordPress")
                        });
                    }
                    Ok(wp::UploadResult::Conflict(remote)) => {
                        // Keep the local draft untouched and remember the online
                        // version separately until the writer chooses one.
                        app.conflict_remote.borrow_mut().replace(remote);
                        let record = app.current.borrow().clone();
                        if let Some(record) = record {
                            app.open_conflict_dialog(record);
                        }
                        app.refresh_all();
                    }
                    Err(err) => {
                        app.set_status(&err.user_message(english()));
                        app.refresh_header();
                    }
                }
            },
        );
    }

    pub fn check_and_submit(&self, submit: bool) {
        let Some(mut article) = self.current_article() else { return };
        article.content = crate::blocks::serialize_blocks(&self.blocks.borrow());
        let result = crate::article::validate_article(&article, &Default::default());
        self.refresh_tab();
        if !result.ok() {
            let missing: Vec<String> = result
                .missing
                .iter()
                .map(|k| crate::article::check_label(k, english()))
                .collect();
            self.set_tab(2);
            self.set_status(&format!("{}: {}", tr("Fehlt", "Missing"), missing.join(", ")));
            return;
        }
        if submit {
            self.upload_async(true);
        } else {
            self.set_status(&tr("Alle Pflichtfelder sind gesetzt", "All required fields are set"));
        }
    }

    pub fn set_tab(&self, index: usize) {
        self.tab.set(index);
        for (i, b) in self.tab_buttons.iter().enumerate() {
            let ctx = b.style_context();
            if i == index {
                ctx.add_class("active");
            } else {
                ctx.remove_class("active");
            }
        }
        self.refresh_tab();
    }

    pub fn toggle_focus(&self) {
        let focus = !self.focus_mode.get();
        self.focus_mode.set(focus);
        self.left_rail.set_visible(!focus);
        self.right_rail.set_visible(!focus);
    }

    pub fn apply_status(&self, slug: &str) {
        if let Some(mut article) = self.current_article() {
            article.status = slug.to_string();
            self.set_article(article);
            self.touch_edit();
            self.refresh_header();
            self.refresh_sidebar();
            self.refresh_tab();
        }
    }

    pub fn toggle_source_list(&self, enabled: bool) {
        let mut blocks = self.blocks.borrow_mut();
        let has = blocks.iter().any(|b| b.name == "core/footnotes");
        if enabled && !has {
            blocks.push(Block {
                name: "core/footnotes".into(),
                attrs: Default::default(),
                inner_html: String::new(),
                inner_blocks: Vec::new(),
                raw: "<!-- wp:footnotes /-->".into(),
                locked: false,
                dirty: true,
                note_ids: Vec::new(),
            });
        } else if !enabled && has {
            blocks.retain(|b| b.name != "core/footnotes");
        }
        let content = crate::blocks::serialize_blocks(&blocks);
        drop(blocks);
        if let Some(mut article) = self.current_article() {
            article.content = content;
            article.show_source_list = enabled;
            self.set_article(article);
        }
        self.touch_edit();
        self.rebuild_editor();
    }

    pub fn reconcile_visibility(&self) {
        self.blocks_box.show_all();
        self.left_rail.show_all();
        self.right_rail.show_all();
        self.active_toolbar(self.active_block.get());
        let page = self.page.borrow().clone();
        self.stack.set_visible_child_name(&page);
        if page == "login" {
            self.login_site.grab_focus();
        }
        let focus = self.focus_mode.get();
        self.left_rail.set_visible(!focus);
        self.right_rail.set_visible(!focus);
        self.refresh_header();
        self.set_tab(self.tab.get());
        if self.modal_open.get() {
            if let Some(w) = self.modal_holder.borrow().as_ref() {
                w.show_all();
            }
        }
        if let Some(t) = self.toast_holder.borrow().as_ref() {
            t.show_all();
        }
    }

    /// Called by dialogs after they closed (for example to refresh the tab).
    pub fn close_modal(&self) {
        if let Some(w) = self.modal_holder.borrow_mut().take() {
            self.overlay.remove(&w);
        }
        self.modal_open.set(false);
    }
}

impl App {
    /// Loads an image (bundled demo asset in preview, HTTP fetch otherwise)
    /// and replaces the placeholder children of `target` with the picture,
    /// keeping the natural aspect ratio inside max_w x max_h.
    pub fn attach_thumbnail(&self, target: &gtk::Box, url: &str, max_w: i32, max_h: i32) {
        if url.trim().is_empty() {
            return;
        }
        let url = url.to_string();
        let preview = self.preview;
        let target = target.clone();
        spawn_result(
            move || -> Option<Vec<u8>> {
                if preview {
                    let name = if url.contains("ausgabe") {
                        "assets/demo/ausgabe.png"
                    } else if url.contains("mensa") {
                        "assets/demo/mensa.png"
                    } else {
                        return None;
                    };
                    return std::fs::read(name)
                        .ok()
                        .or_else(|| std::fs::read(format!("/tmp/pica-rust/{name}")).ok());
                }
                let mut resp = ureq::get(&url).call().ok()?;
                resp.body_mut().read_to_vec().ok()
            },
            move |bytes| {
                let Some(bytes) = bytes else { return };
                let Ok(pixbuf) = finn_ui::media::load_image_bytes(&bytes) else { return };
                let (w, h) = (pixbuf.width().max(1), pixbuf.height().max(1));
                let scale = (max_w as f64 / w as f64).min(max_h as f64 / h as f64);
                let new_w = ((w as f64 * scale).round() as i32).max(1);
                let new_h = ((h as f64 * scale).round() as i32).max(1);
                let scaled = pixbuf
                    .scale_simple(new_w, new_h, finn_ui::gtk::gdk_pixbuf::InterpType::Bilinear)
                    .unwrap_or(pixbuf);
                let area = pixbuf_area(scaled, 10.0);
                for child in target.children() {
                    target.remove(&child);
                }
                target.pack_start(&area, false, false, 0);
                target.show_all();
            },
        );
    }

}

impl App {
    /// Loads an image and fills a fixed w x h box with a centre crop
    /// (object-fit: cover) so thumbnails fill their card without distortion.
    pub fn attach_thumbnail_cover(&self, target: &gtk::Box, url: &str, w: i32, h: i32) {
        if url.trim().is_empty() {
            return;
        }
        let url = url.to_string();
        let preview = self.preview;
        let target = target.clone();
        spawn_result(
            move || -> Option<Vec<u8>> {
                if preview {
                    let name = if url.contains("ausgabe") {
                        "assets/demo/ausgabe.png"
                    } else if url.contains("mensa") {
                        "assets/demo/mensa.png"
                    } else {
                        return None;
                    };
                    return std::fs::read(name)
                        .ok()
                        .or_else(|| std::fs::read(format!("/tmp/pica-rust/{name}")).ok());
                }
                let mut resp = ureq::get(&url).call().ok()?;
                resp.body_mut().read_to_vec().ok()
            },
            move |bytes| {
                let Some(bytes) = bytes else { return };
                let Ok(pixbuf) = finn_ui::media::load_image_bytes(&bytes) else { return };
                let (pw, ph) = (pixbuf.width().max(1), pixbuf.height().max(1));
                let scale = (w as f64 / pw as f64).max(h as f64 / ph as f64);
                let sw = ((pw as f64 * scale).round() as i32).max(w);
                let sh = ((ph as f64 * scale).round() as i32).max(h);
                let resized = pixbuf
                    .scale_simple(sw, sh, finn_ui::gtk::gdk_pixbuf::InterpType::Bilinear)
                    .unwrap_or(pixbuf);
                let sx = ((sw - w) / 2).max(0);
                let sy = ((sh - h) / 2).max(0);
                let cropped = resized.new_subpixbuf(sx, sy, w, h);
                let radius = if w >= 200 { 10.0 } else { 8.0 };
                let area = pixbuf_area(cropped, radius);
                for child in target.children() {
                    target.remove(&child);
                }
                target.pack_start(&area, false, false, 0);
                target.show_all();
            },
        );
    }

}

pub fn build_app(
    glass: &GlassWindow,
    preview_state: Option<PreviewState>,
    client: WpClient,
    store: DraftStore,
) -> App {
    let win = glass.window().clone();
    win.set_size_request(980, 620);
    theme::install(&win);

    let preview = preview_state.is_some();
    let overlay = Overlay::new();
    let stack = Stack::new();
    stack.set_hexpand(true);
    stack.set_vexpand(true);

    // ── main workspace: left rail | editor | right rail ────────────────────
    let app_root = Box::new(Orientation::Horizontal, 0);

    let left_rail = Box::new(Orientation::Vertical, 10);
    left_rail.set_size_request(220, -1);
    left_rail.set_hexpand(false);
    left_rail.set_hexpand_set(true);
    left_rail.set_halign(Align::Fill);
    style(&left_rail, "pica-rail-left");

    let top_row = Box::new(Orientation::Horizontal, 8);
    top_row.set_margin_start(12);
    top_row.set_margin_end(12);
    top_row.set_margin_top(16);
    let logo_lbl = logo_image(34);
    logo_lbl.set_size_request(34, 34);
    let site_col = Box::new(Orientation::Vertical, 0);
    let site_lbl = lbl("Deine Zeitung", "pica-site-name");
    let host_lbl = lbl("deine-zeitung.de", "pica-site-host");
    site_col.pack_start(&site_lbl, false, false, 0);
    site_col.pack_start(&host_lbl, false, false, 0);
    top_row.pack_start(&logo_lbl, false, false, 0);
    top_row.pack_start(&site_col, true, true, 0);
    GlassWindow::attach_drag_handle(&win, &top_row);
    left_rail.pack_start(&top_row, false, false, 0);

    let new_btn = btn("+ Neuer Artikel", "pica-new-btn");
    new_btn.set_margin_start(12);
    new_btn.set_margin_end(12);
    left_rail.pack_start(&new_btn, false, false, 0);

    let search = Entry::new();
    let search_hint = tr("Artikel suchen", "Search articles");
    search.set_text(&search_hint);
    style(&search, "pica-search");
    style(&search, "placeholder");
    let search_wrap = Overlay::new();
    search_wrap.set_margin_start(12);
    search_wrap.set_margin_end(12);
    search_wrap.add(&search);
    let search_icon = gtk::DrawingArea::new();
    search_icon.set_size_request(14, 14);
    search_icon.set_halign(Align::Start);
    search_icon.set_valign(Align::Center);
    search_icon.set_margin_start(10);
    search_icon.set_can_focus(false);
    search_icon.connect_draw(|_, cr| {
        cr.set_source_rgba(0.95, 0.90, 0.89, 0.72);
        cr.set_line_width(1.5);
        cr.arc(6.0, 6.0, 4.0, 0.0, std::f64::consts::TAU);
        cr.stroke();
        cr.move_to(9.0, 9.0);
        cr.line_to(13.0, 13.0);
        cr.stroke();
        glib::Propagation::Proceed
    });
    search_wrap.add_overlay(&search_icon);
    search_wrap.set_overlay_pass_through(&search_icon, true);
    left_rail.pack_start(&search_wrap, false, false, 0);

    let status_title = lbl(&tr("Status", "Status"), "pica-section-label");
    status_title.set_margin_start(16);
    left_rail.pack_start(&status_title, false, false, 0);
    let status_box = Box::new(Orientation::Vertical, 2);
    status_box.set_margin_start(8);
    status_box.set_margin_end(8);
    let status_scroll = scrolled_v(&status_box);
    style(&status_scroll, "pica-scroll-plain");
    status_scroll.set_policy(PolicyType::Never, PolicyType::Automatic);
    status_scroll.set_propagate_natural_height(true);
    status_scroll.set_max_content_height(210);
    left_rail.pack_start(&status_scroll, false, false, 0);

    let article_list = ListBox::new();
    article_list.set_selection_mode(SelectionMode::Single);
    article_list.set_activate_on_single_click(true);
    style(&article_list, "pica-article-list");
    let list_wrap = Box::new(Orientation::Vertical, 0);
    list_wrap.set_margin_start(12);
    list_wrap.set_margin_end(12);
    list_wrap.pack_start(&article_list, true, true, 0);
    let list_scroll = scrolled_v(&list_wrap);
    style(&list_scroll, "pica-scroll-plain");
    list_scroll.set_vexpand(true);
    left_rail.pack_start(&list_scroll, true, true, 0);

    let account = Box::new(Orientation::Vertical, 6);
    account.set_margin_start(12);
    account.set_margin_end(12);
    account.set_margin_bottom(12);
    account.set_margin_top(4);
    style(&account, "pica-account");
    let acc_div = Box::new(Orientation::Vertical, 0);
    style(&acc_div, "pica-hairline");
    account.pack_start(&acc_div, false, false, 0);
    let acc_row = Box::new(Orientation::Horizontal, 8);
    acc_row.set_size_request(-1, 30);
    let avatar_lbl = lbl("NE", "pica-avatar");
    avatar_lbl.set_halign(Align::Center);
    avatar_lbl.set_valign(Align::Center);
    let acc_col = Box::new(Orientation::Vertical, 0);
    let account_name = lbl("Name Eins", "pica-account-name");
    let account_role = lbl("Autor", "pica-account-role");
    acc_col.pack_start(&account_name, false, false, 0);
    acc_col.pack_start(&account_role, false, false, 0);
    acc_row.pack_start(&avatar_lbl, false, false, 0);
    acc_row.pack_start(&acc_col, true, true, 0);
    account.pack_start(&acc_row, false, false, 0);
    let signout_btn = btn(&tr("Abmelden", "Sign out"), "pica-link");
    style(&signout_btn, "muted");
    signout_btn.set_halign(Align::Start);
    account.pack_start(&signout_btn, false, false, 0);
    left_rail.pack_end(&account, false, false, 0);

    // ── editor column ──────────────────────────────────────────────────────
    let editor_col = Box::new(Orientation::Vertical, 0);
    editor_col.set_hexpand(true);
    editor_col.set_hexpand_set(true);
    editor_col.set_vexpand(true);
    style(&editor_col, "pica-editor-pane");

    let header = Box::new(Orientation::Horizontal, 8);
    header.set_margin_start(16);
    header.set_margin_end(12);
    header.set_margin_top(10);
    header.set_margin_bottom(8);
    let header_eb = EventBox::new();
    header_eb.set_visible_window(false);
    header_eb.add(&header);
    GlassWindow::attach_drag_handle(&win, &header_eb);

    let save_dot = lbl("", "pica-save-dot");
    save_dot.set_valign(Align::Center);
    save_dot.set_size_request(8, 8);
    let save_col = Box::new(Orientation::Vertical, 1);
    let save_state = lbl("Kein Entwurf geöffnet", "pica-save-state");
    let save_sub = lbl("", "pica-save-sub");
    for l in [&save_state, &save_sub] {
        l.set_ellipsize(gtk::pango::EllipsizeMode::End);
        l.set_max_width_chars(64);
    }
    save_state.set_markup("");
    save_col.pack_start(&save_state, false, false, 0);
    save_col.pack_start(&save_sub, false, false, 0);
    header.pack_start(&save_dot, false, false, 0);
    header.pack_start(&save_col, false, false, 0);
    header.pack_start(&Box::new(Orientation::Horizontal, 0), true, true, 0);

    let status_btn = MenuButton::new();
    status_btn.set_label("In Arbeit ▾");
    status_btn.set_focus_on_click(false);
    style(&status_btn, "pica-drop");
    let focus_btn = btn(&tr("Fokus", "Focus"), "pica-pill");
    let preview_btn = btn(&tr("Vorschau", "Preview"), "pica-pill");
    let export_btn = btn(&tr("Exportieren", "Export"), "pica-pill");
    let submit_btn = btn(&tr("Zur Prüfung einreichen", "Submit for review"), "pica-submit");
    header.pack_start(&status_btn, false, false, 0);
    header.pack_start(&focus_btn, false, false, 0);
    header.pack_start(&preview_btn, false, false, 0);
    header.pack_start(&export_btn, false, false, 0);
    header.pack_start(&submit_btn, false, false, 0);
    editor_col.pack_start(&header_eb, false, false, 0);

    let readonly_banner = Box::new(Orientation::Horizontal, 8);
    readonly_banner.set_margin_start(16);
    readonly_banner.set_margin_end(16);
    readonly_banner.set_margin_bottom(8);
    readonly_banner.set_no_show_all(true);
    style(&readonly_banner, "pica-banner");
    readonly_banner.add(&lbl(
        &tr(
            "Nur lesbar: veröffentlichte oder nicht aus Blöcken bestehende Artikel werden im Browser bearbeitet.",
            "Read only: published articles and classic content are edited in the browser.",
        ),
        "pica-banner-text",
    ));
    editor_col.pack_start(&readonly_banner, false, false, 0);

    let center_outer = Box::new(Orientation::Vertical, 0);
    let content = Box::new(Orientation::Vertical, 6);
    content.set_halign(Align::Center);
    content.set_size_request(700, -1);
    content.set_margin_start(20);
    content.set_margin_end(20);
    content.set_margin_bottom(120);
    let title_entry = Entry::new();
    title_entry.set_placeholder_text(Some(&tr("Titel des Artikels", "Article title")));
    style(&title_entry, "pica-title");
    let byline = lbl("", "pica-byline");
    let blocks_box = Box::new(Orientation::Vertical, 6);
    let words_lbl = lbl("", "pica-byline");
    words_lbl.set_margin_top(4);
    content.pack_start(&title_entry, false, false, 0);
    content.pack_start(&byline, false, false, 0);
    content.pack_start(&blocks_box, false, false, 0);
    content.pack_start(&words_lbl, false, false, 0);
    center_outer.pack_start(&content, false, false, 0);
    style(&center_outer, "pica-editor-pane");
    let center_scroll = scrolled_v(&center_outer);
    style(&center_scroll, "pica-editor-scroll");
    center_scroll.set_vexpand(true);
    editor_col.pack_start(&center_scroll, true, true, 0);

    // ── right rail ─────────────────────────────────────────────────────────
    let right_rail = Box::new(Orientation::Vertical, 0);
    right_rail.set_size_request(300, -1);
    right_rail.set_hexpand(false);
    right_rail.set_hexpand_set(true);
    right_rail.set_halign(Align::Fill);
    style(&right_rail, "pica-rail-right");

    let controls_row = Box::new(Orientation::Horizontal, 0);
    controls_row.set_margin_start(12);
    controls_row.set_margin_end(10);
    controls_row.set_margin_top(8);
    controls_row.set_margin_bottom(0);
    controls_row.pack_start(&Box::new(Orientation::Horizontal, 0), true, true, 0);
    let controls = WindowControlsPill::new(&win);
    controls_row.pack_end(controls.widget(), false, false, 0);
    GlassWindow::attach_drag_handle(&win, &controls_row);
    right_rail.pack_start(&controls_row, false, false, 0);

    let tabs_col = Box::new(Orientation::Vertical, 0);
    tabs_col.set_margin_start(12);
    tabs_col.set_margin_end(12);
    style(&tabs_col, "pica-tabs");
    let mut tab_buttons_vec = Vec::new();
    let mut tab_labels_vec = Vec::new();
    let mut tab_badges_vec = Vec::new();
    let tab_names = ["Beitrag", "Quellen", "Prüfen", "Notizen", "Versionen"];
    for row_idx in 0..2 {
        let row = Box::new(Orientation::Horizontal, 0);
        let indices: Vec<usize> = if row_idx == 0 { vec![0, 1, 2] } else { vec![3, 4] };
        for &idx in &indices {
            let b = gtk::Button::new();
            b.set_focus_on_click(false);
            style(&b, "pica-tab");
            b.set_hexpand(true);
            b.set_size_request(-1, 36);
            let stack_inner = Box::new(Orientation::Vertical, 0);
            stack_inner.set_halign(Align::Center);
            stack_inner.set_valign(Align::Center);
            let inner = Box::new(Orientation::Horizontal, 4);
            inner.set_halign(Align::Center);
            let text = lbl(tab_names[idx], "");
            let badge = lbl("", "pica-tab-badge");
            badge.set_no_show_all(true);
            badge.set_valign(Align::Center);
            inner.pack_start(&text, false, false, 0);
            inner.pack_start(&badge, false, false, 0);
            stack_inner.pack_start(&inner, false, false, 0);
            let underline = Box::new(Orientation::Vertical, 0);
            style(&underline, "pica-tab-underline");
            underline.set_size_request(if row_idx == 0 { 52 } else { 76 }, 2);
            underline.set_halign(Align::Center);
            stack_inner.pack_start(&underline, false, false, 0);
            b.add(&stack_inner);
            row.pack_start(&b, true, true, 0);
            tab_buttons_vec.push(b);
            tab_labels_vec.push(text);
            tab_badges_vec.push(badge);
        }
        tabs_col.pack_start(&row, false, false, 0);
    }
    let tab_buttons: Rc<Vec<Button>> = Rc::new(tab_buttons_vec);
    let tab_labels: Rc<Vec<Label>> = Rc::new(tab_labels_vec);
    let tab_badges: Rc<Vec<Label>> = Rc::new(tab_badges_vec);
    right_rail.pack_start(&tabs_col, false, false, 0);
    let tabs_div = Box::new(Orientation::Vertical, 0);
    style(&tabs_div, "pica-rail-divider");
    right_rail.pack_start(&tabs_div, false, false, 0);

    let tab_box = Box::new(Orientation::Vertical, 14);
    style(&tab_box, "pica-tabpane");
    let tab_scroll = scrolled_v(&tab_box);
    style(&tab_scroll, "pica-scroll-plain");
    tab_scroll.set_vexpand(true);
    tab_scroll.set_overlay_scrolling(true);
    right_rail.pack_start(&tab_scroll, true, true, 0);

    app_root.pack_start(&left_rail, false, true, 0);
    app_root.pack_start(&editor_col, true, true, 0);
    app_root.pack_start(&right_rail, false, true, 0);
    stack.add_named(&app_root, "main");

    // ── login page ─────────────────────────────────────────────────────────
    let (login_page, login_site, login_user, login_pass, login_status, login_btn) =
        dialogs::build_login_page(&win);
    stack.add_named(&login_page, "login");

    // ── offline overview page ──────────────────────────────────────────────
    let (offline_page, offline_list, offline_banner, offline_new_btn, offline_retry_btn) =
        dialogs::build_offline_page(&win);
    stack.add_named(&offline_page, "offline");
    stack.set_visible_child_name("login");

    overlay.add(&stack);
    glass.set_child(&overlay);

    let app = App {
        win: win.clone(),
        overlay: overlay.clone(),
        preview,
        client: Rc::new(RefCell::new(client)),
        store,
        drafts: Rc::new(RefCell::new(Vec::new())),
        current: Rc::new(RefCell::new(None)),
        blocks: Rc::new(RefCell::new(Vec::new())),
        cat: Rc::new(RefCell::new(Catalogs::default())),
        group: Rc::new(RefCell::new("draft".into())),
        tab: Rc::new(Cell::new(0)),
        focus_mode: Rc::new(Cell::new(false)),
        active_block: Rc::new(Cell::new(0)),
        selection: Rc::new(RefCell::new(None)),
        conflict_remote: Rc::new(RefCell::new(None)),
        suppress: Rc::new(Cell::new(false)),
        in_flight: Rc::new(Cell::new(false)),
        last_edit: Rc::new(Cell::new(None)),
        modal_open: Rc::new(Cell::new(false)),
        modal_holder: Rc::new(RefCell::new(None)),
        toast_holder: Rc::new(RefCell::new(None)),
        revisions: Rc::new(RefCell::new(Vec::new())),
        notes: Rc::new(RefCell::new(Vec::new())),
        views: Rc::new(RefCell::new(Vec::new())),
        cards: Rc::new(RefCell::new(Vec::new())),
        toolbars: Rc::new(RefCell::new(Vec::new())),
        compare_rev: Rc::new(Cell::new(0)),
        page: Rc::new(RefCell::new("main".into())),
        stack: stack.clone(),
        app_root,
        left_rail,
        right_rail,
        editor_col,
        logo_lbl,
        site_lbl,
        host_lbl,
        new_btn: new_btn.clone(),
        search: search.clone(),
        status_box,
        article_list: article_list.clone(),
        avatar_lbl,
        account_name,
        account_role,
        signout_btn: signout_btn.clone(),
        save_dot,
        save_state,
        save_sub,
        status_btn: status_btn.clone(),
        focus_btn: focus_btn.clone(),
        preview_btn: preview_btn.clone(),
        export_btn: export_btn.clone(),
        submit_btn: submit_btn.clone(),
        title_entry: title_entry.clone(),
        byline,
        blocks_box,
        words_lbl,
        readonly_banner,
        tabs_row: tabs_col,
        tab_buttons: tab_buttons.clone(),
        tab_labels: tab_labels.clone(),
        tab_badges: tab_badges.clone(),
        tab_box,
        login_site,
        login_user,
        login_pass,
        login_status,
        login_btn: login_btn.clone(),
        offline_list,
        offline_banner,
    };

    // ── wiring ─────────────────────────────────────────────────────────────
    {
        let app = app.clone();
        let w = app.title_entry.clone();
        w.connect_changed(move |entry| {
            if app.suppress.get() {
                return;
            }
            if let Some(mut article) = app.current_article() {
                article.title = entry.text().to_string();
                app.set_article(article);
            }
            app.touch_edit();
            app.refresh_editor_meta();
        });
    }
    {
        let app = app.clone();
        let w = app.new_btn.clone();
        w.connect_clicked(move |_| app.new_article());
    }
    {
        let app = app.clone();
        let w = app.search.clone();
        let hint = search_hint.clone();
        w.connect_focus_in_event(move |entry, _| {
            let ctx = entry.style_context();
            if ctx.has_class("placeholder") {
                ctx.remove_class("placeholder");
                entry.set_text("");
            }
            glib::Propagation::Proceed
        });
        let hint_out = hint.clone();
        let w2 = app.search.clone();
        w2.connect_focus_out_event(move |entry, _| {
            if entry.text().is_empty() {
                entry.set_text(&hint_out);
                style(entry, "placeholder");
            }
            glib::Propagation::Proceed
        });
        let w3 = app.search.clone();
        let hint_changed = hint.clone();
        w3.connect_changed(move |entry| {
            let text = entry.text().to_string();
            if text == hint_changed {
                return;
            }
            app.refresh_sidebar();
        });
    }
    {
        let app = app.clone();
        let w = app.signout_btn.clone();
        w.connect_clicked(move |_| app.sign_out_action());
    }
    {
        let app = app.clone();
        let w = app.focus_btn.clone();
        w.connect_clicked(move |_| app.toggle_focus());
    }
    {
        let app = app.clone();
        let w = app.preview_btn.clone();
        w.connect_clicked(move |_| app.open_browser_preview());
    }
    {
        let app = app.clone();
        let w = app.export_btn.clone();
        w.connect_clicked(move |_| app.open_export_dialog());
    }
    {
        let app = app.clone();
        let w = app.submit_btn.clone();
        w.connect_clicked(move |_| app.check_and_submit(true));
    }
    {
        let app = app.clone();
        let w = app.article_list.clone();
        w.connect_row_selected(move |_, row| {
            if app.suppress.get() {
                return;
            }
            let Some(row) = row else { return };
            let id = row.widget_name().to_string();
            let same = app
                .current
                .borrow()
                .as_ref()
                .is_some_and(|c| c.article.local_id == id);
            if !same {
                app.open_article(&id);
            }
        });
    }
    for (i, b) in tab_buttons.iter().enumerate() {
        let app = app.clone();
        let b = b.clone();
        b.connect_clicked(move |_| app.set_tab(i));
    }
    {
        let app = app.clone();
        let w = app.login_btn.clone();
        w.connect_clicked(move |_| app.sign_in_async());
    }
    {
        let app = app.clone();
        let w = app.login_pass.clone();
        w.connect_activate(move |_| app.sign_in_async());
    }
    {
        let app = app.clone();
        win.connect_key_press_event(move |_, ev| {
            let ctrl = ev.state().contains(gdk::ModifierType::CONTROL_MASK);
            if ctrl {
                match ev.keyval() {
                    gdk::keys::constants::s | gdk::keys::constants::S => {
                        app.save_local();
                        app.upload_async(false);
                        return glib::Propagation::Stop;
                    }
                    gdk::keys::constants::n | gdk::keys::constants::N => {
                        app.new_article();
                        return glib::Propagation::Stop;
                    }
                    gdk::keys::constants::f | gdk::keys::constants::F => {
                        app.search.grab_focus();
                        return glib::Propagation::Stop;
                    }
                    _ => {}
                }
            }
            if ev.keyval() == gdk::keys::constants::Escape && app.modal_open.get() {
                app.close_modal();
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
    }
    {
        let app = app.clone();
        win.connect_delete_event(move |_, _| {
            app.save_local();
            glib::Propagation::Proceed
        });
    }
    {
        let app = app.clone();
        glib::timeout_add_seconds_local(1, move || {
            let Some(since) = app.last_edit.get() else {
                return glib::ControlFlow::Continue;
            };
            let elapsed = since.elapsed();
            if elapsed >= Duration::from_secs(2) && !app.in_flight.get() {
                app.save_local();
            }
            if elapsed >= Duration::from_secs(30)
                && !app.in_flight.get()
                && !app.preview
                && app.client.borrow().is_signed_in()
            {
                app.upload_async(false);
            }
            glib::ControlFlow::Continue
        });
    }

    // Status dropdown menu: workflow statuses first, rest in a second group.
    {
        let app = app.clone();
        let popover = gtk::Popover::new(Some(&app.status_btn));
        let scroll = ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
        scroll.set_policy(PolicyType::Never, PolicyType::Automatic);
        scroll.set_max_content_height(360);
        scroll.set_propagate_natural_height(true);
        scroll.set_min_content_width(230);
        let list = Box::new(Orientation::Vertical, 3);
        list.set_margin_start(8);
        list.set_margin_end(8);
        list.set_margin_top(8);
        list.set_margin_bottom(8);
        scroll.add(&list);
        scroll.show_all();
        popover.add(&scroll);
        app.status_btn.set_popover(Some(&popover));
        let refresh = app.clone();
        let popover_ref = popover.clone();
        let list_ref = list.clone();
        app.status_btn.connect_clicked(move |_| {
            for child in list_ref.children() {
                list_ref.remove(&child);
            }
            let current = refresh
                .current_article()
                .map(|a| a.status)
                .unwrap_or_default();
            let statuses = refresh.cat.borrow().statuses.clone();
            let base: Vec<(String, String)> = crate::article::RAIL_GROUPS
                .iter()
                .map(|s| (s.to_string(), crate::article::rail_group_label(s, english())))
                .collect();
            let mut add_section = |title: &str, items: &[(String, String)]| {
                if items.is_empty() {
                    return;
                }
                let head = lbl(title, "pica-group-label");
                head.show();
                list_ref.pack_start(&head, false, false, 0);
                for (slug, name) in items {
                    let label = if *slug == current {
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
                    if *slug == current {
                        b.style_context().add_class("selected");
                    }
                    let app = refresh.clone();
                    let pop = popover_ref.clone();
                    let slug = slug.clone();
                    b.connect_clicked(move |_| {
                        pop.popdown();
                        app.apply_status(&slug);
                    });
                    b.show_all();
                    list_ref.pack_start(&b, false, false, 0);
                }
            };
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
            add_section(&tr("Redaktion", "Workflow"), &base);
            add_section(&tr("Weitere Status", "More statuses"), &custom);
        });
    }

    // ── initial state ──────────────────────────────────────────────────────
    {
        let app_wire = app.clone();
        offline_new_btn.connect_clicked(move |_| {
            app_wire.leave_offline_overview();
            app_wire.new_article();
        });
        let app_retry = app.clone();
        offline_retry_btn.connect_clicked(move |_| {
            app_retry.leave_offline_overview();
            app_retry.load_catalogs_async();
            app_retry.set_status(&tr("Verbindung wird geprüft …", "Checking connection …"));
        });
    }
    if let Some(state) = preview_state {
        app.enter_preview(state);
    } else if app.client.borrow().is_signed_in() {
        app.enter_workspace();
    } else {
        *app.page.borrow_mut() = "login".into();
        app.stack.set_visible_child_name("login");
    }
    app
}

impl App {
    pub fn enter_workspace(&self) {
        *self.page.borrow_mut() = "main".into();
        self.stack.set_visible_child_name("main");
        let local = self.store.list();
        *self.drafts.borrow_mut() = local;
        self.refresh_sidebar();
        // Fetch the live article list from WordPress and merge it with local drafts.
        let client = WpClient::clone(&self.client.borrow());
        let app = self.clone();
        spawn_result(
            move || client.list_posts("draft,pending,publish,future,private", "", 1, 50),
            move |result| {
                let Ok(posts) = result else { return };
                let site = app.client.borrow().site_url().to_string();
                let mut drafts = app.drafts.borrow_mut();
                for p in posts {
                    let local_id = format!("wp-{}", p.id);
                    if drafts.iter().any(|d| d.article.remote_id == p.id || d.article.local_id == local_id) {
                        continue;
                    }
                    let article = crate::article::Article {
                        local_id,
                        remote_id: p.id,
                        site_url: site.clone(),
                        title: p.title,
                        status: p.status,
                        last_remote_modified: p.modified,
                        ..crate::article::Article::default()
                    };
                    drafts.push(DraftRecord::new(article));
                }
                drop(drafts);
                if let Some(rec) = app.drafts.borrow().first().cloned() {
                    app.load_record(rec);
                }
                app.refresh_all();
            },
        );
    }

    pub fn sign_out_action(&self) {
        self.client.borrow_mut().sign_out();
        *self.page.borrow_mut() = "login".into();
        self.stack.set_visible_child_name("login");
        self.login_pass.set_text("");
        self.current.borrow_mut().take();
        self.refresh_sidebar();
    }

    pub fn sign_in_async(&self) {
        let input = self.login_site.text().to_string();
        let username = self.login_user.text().to_string();
        let password = self.login_pass.text().to_string();
        self.login_status.set_text(&tr("Verbinde …", "Connecting …"));
        self.login_btn.set_sensitive(false);
        let app = self.clone();
        spawn_result(
            move || -> Result<(WpClient, wp::SiteInfo, UserInfo), WpError> {
                let mut client = WpClient::new();
                client.set_site_url(&input)?;
                let site = client.discover_site()?;
                let user = client.sign_in(&username, &password)?;
                Ok((client, site, user))
            },
            move |result| {
                app.login_btn.set_sensitive(true);
                match result {
                    Ok((client, _site, _user)) => {
                        *app.client.borrow_mut() = client;
                        app.login_status.set_text("");
                        app.login_pass.set_text("");
                        app.enter_workspace();
                    }
                    Err(err) => app.login_status.set_text(&err.user_message(english())),
                }
            },
        );
    }

    pub fn open_browser_preview(&self) {
        let Some(article) = self.current_article() else { return };
        if article.link.is_empty() {
            self.set_status(&tr(
                "Noch keine Online-Adresse vorhanden",
                "No online address yet",
            ));
            return;
        }
        let _ = std::process::Command::new("xdg-open").arg(&article.link).spawn();
    }

    pub fn open_offline_overview(&self) {
        self.push_offline_rows();
        self.stack.set_visible_child_name("offline");
    }

    pub fn leave_offline_overview(&self) {
        self.stack.set_visible_child_name("main");
    }

    pub fn push_offline_rows(&self) {
        for child in self.offline_list.children() {
            self.offline_list.remove(&child);
        }
        let rows: Vec<Article> = self.drafts.borrow().iter().map(|d| d.article.clone()).collect();
        for article in rows {
            let card = Box::new(Orientation::Horizontal, 12);
            style(&card, "pica-offline-row");
            let col = Box::new(Orientation::Vertical, 2);
            col.set_hexpand(true);
            col.pack_start(&lbl(&article.title, "pica-acard-title"), false, false, 0);
            let meta = if article.excerpt.is_empty() {
                tr("Nur auf diesem Rechner", "On this computer only")
            } else {
                article.excerpt.clone()
            };
            col.pack_start(&lbl(&meta, "pica-acard-meta"), false, false, 0);
            let badge = lbl(&article.status_label(english()), "pica-badge");
            let edit = btn(&tr("Bearbeiten", "Edit"), "pica-pill");
            let app = self.clone();
            let id = article.local_id.clone();
            edit.connect_clicked(move |_| {
                app.leave_offline_overview();
                app.open_article(&id);
            });
            let discard = btn(&tr("Verwerfen", "Discard"), "pica-link");
            let app = self.clone();
            let id = article.local_id.clone();
            discard.connect_clicked(move |_| {
                app.drafts.borrow_mut().retain(|d| d.article.local_id != id);
                let _ = app.store.remove(&id);
                app.push_offline_rows();
                app.refresh_sidebar();
            });
            card.pack_start(&col, true, true, 0);
            card.pack_start(&badge, false, false, 0);
            card.pack_start(&edit, false, false, 0);
            card.pack_start(&discard, false, false, 0);
            card.show_all();
            self.offline_list.pack_start(&card, false, false, 0);
        }
        self.offline_banner.set_text(&tr(
            "Keine Verbindung. Du kannst weiterschreiben. Gespeichert wird auf diesem Rechner.",
            "No connection. You can keep writing. Changes are saved on this computer.",
        ));
    }
}
