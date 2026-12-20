//! Pica main window: glass shell, sidebar list, block editor, details pane.

mod details;
mod editor;
mod login;
mod sidebar;

use crate::article::Article;
use crate::blocks::Block;
use crate::i18n::{tr, english};
use crate::store::{now_millis, DraftRecord, DraftStore};
use crate::sync::{self, SyncState};
use crate::theme;
use crate::wp::{self, Term, UserInfo, WpClient, WpError};
use crate::preview::PreviewState;
use finn_ui::{
    glass::{GlassSidebar, GlassWindow, WindowControlsPill},
    gtk::{
        self, gdk, glib, prelude::*, Align, Box, Button, Entry, Label, ListBox, Orientation,
        PolicyType, ScrolledWindow, SearchEntry, SelectionMode, Stack, TextView,
    },
    style,
};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::mpsc::TryRecvError;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Filter {
    All,
    Draft,
    Pending,
    Published,
    Local,
}

impl Filter {
    pub fn label(self) -> String {
        match self {
            Filter::All => tr("Alle", "All"),
            Filter::Draft => tr("Entwürfe", "Drafts"),
            Filter::Pending => tr("Zur Prüfung", "Pending"),
            Filter::Published => tr("Veröffentlicht", "Published"),
            Filter::Local => tr("Nur lokal", "Local only"),
        }
    }

    pub fn matches(self, article: &Article) -> bool {
        match self {
            Filter::All => true,
            Filter::Draft => article.status == "draft" && article.remote_id > 0,
            Filter::Pending => article.status == "pending",
            Filter::Published => article.status == "publish",
            Filter::Local => article.remote_id <= 0,
        }
    }
}

#[derive(Clone, Default)]
pub struct TermCatalog {
    pub categories: Vec<Term>,
    pub tags: Vec<Term>,
    pub authors: Vec<Term>,
}

#[derive(Clone)]
pub struct App {
    pub win: gtk::Window,
    pub preview: bool,
    pub client: Rc<RefCell<WpClient>>,
    pub store: DraftStore,
    pub drafts: Rc<RefCell<Vec<DraftRecord>>>,
    pub current: Rc<RefCell<Option<DraftRecord>>>,
    pub blocks: Rc<RefCell<Vec<Block>>>,
    pub terms: Rc<RefCell<TermCatalog>>,
    pub filter: Rc<Cell<Filter>>,
    pub details_visible: Rc<Cell<bool>>,
    pub suppress: Rc<Cell<bool>>,
    pub in_flight: Rc<Cell<bool>>,
    pub allow_close: Rc<Cell<bool>>,
    pub last_edit: Rc<Cell<Option<Instant>>>,
    pub stack: Stack,
    pub sidebar_site: Label,
    pub sidebar_host: Label,
    pub sidebar_account: Label,
    pub signout_btn: Button,
    pub login_site: Entry,
    pub login_user: Entry,
    pub login_pass: Entry,
    pub login_status: Label,
    pub signin_btn: Button,
    pub search: SearchEntry,
    pub list: ListBox,
    pub filter_buttons: Rc<Vec<(Filter, Button)>>,
    pub header_title: Label,
    pub sync_badge: Label,
    pub title_entry: Entry,
    pub blocks_box: Box,
    pub details_pane: Box,
    pub details_btn: Button,
    pub excerpt_entry: Entry,
    pub categories_entry: Entry,
    pub tags_entry: Entry,
    pub authors_entry: Entry,
    pub featured_entry: Entry,
    pub credit_creator: Entry,
    pub credit_origin: Entry,
    pub credit_license: Entry,
    pub credit_line: Label,
    pub checklist_box: Box,
    pub conflict_bar: Box,
    pub conflict_label: Label,
    pub status_left: Label,
    pub status_right: Label,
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

impl App {
    pub fn set_status(&self, text: &str) {
        self.status_right.set_text(text);
    }

    pub fn set_badge(&self, text: &str, kind: &str) {
        let ctx = self.sync_badge.style_context();
        for class in ["dirty", "error", "muted"] {
            ctx.remove_class(class);
        }
        if !kind.is_empty() {
            ctx.add_class(kind);
        }
        self.sync_badge.set_text(text);
    }

    pub fn refresh_badge(&self) {
        let current = self.current.borrow();
        let Some(record) = current.as_ref() else {
            self.set_badge("", "muted");
            return;
        };
        let state = sync::sync_state(&record.article);
        let kind = match state {
            SyncState::Synced => "",
            SyncState::PendingUpload | SyncState::LocalOnly => "dirty",
            SyncState::OnlineChanged | SyncState::ReadOnly => "error",
        };
        let mut label = state.label(english()).to_string();
        if record.dirty && matches!(state, SyncState::Synced | SyncState::PendingUpload) {
            label = if english() {
                "Waiting for upload".into()
            } else {
                "Wartet auf Upload".into()
            };
        }
        self.set_badge(&label, kind);
    }

    pub fn header_title(&self) -> String {
        let current = self.current.borrow();
        let Some(record) = current.as_ref() else {
            return tr("Kein Artikel", "No article");
        };
        let title = record.article.title.trim();
        if !title.is_empty() {
            return title.to_string();
        }
        let blocks = self.blocks.borrow();
        let summary = crate::blocks::summary_text(&blocks);
        if summary.is_empty() {
            tr("Ohne Titel", "Untitled")
        } else {
            summary.chars().take(60).collect()
        }
    }

    pub fn refresh_header(&self) {
        self.header_title.set_text(&self.header_title());
    }

    pub fn touch_edit(&self) {
        if self.suppress.get() {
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
        self.refresh_badge();
        self.refresh_header();
    }

    pub fn save_local(&self) {
        if self.preview {
            return;
        }
        let record = self.current.borrow().clone();
        let Some(mut record) = record else { return };
        record.last_local_save = now_millis();
        record.article.content = crate::blocks::serialize_blocks(&self.blocks.borrow());
        record.dirty = !matches!(
            sync::sync_state(&record.article),
            SyncState::Synced
        );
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
        self.last_edit.set(None);
        self.set_status(&tr("Lokal gespeichert", "Saved locally"));
        self.refresh_badge();
        self.refresh_sidebar();
    }

    pub fn apply_article_to_current(&self, article: Article) {
        if let Some(record) = self.current.borrow_mut().as_mut() {
            record.article = article;
        }
    }

    pub fn load_record(&self, record: DraftRecord) {
        let blocks = crate::blocks::parse_blocks(&record.article.content).0;
        *self.blocks.borrow_mut() = blocks;
        self.suppress.set(true);
        self.title_entry.set_text(&record.article.title);
        self.excerpt_entry.set_text(&record.article.excerpt);
        self.suppress.set(false);
        self.credit_creator
            .set_text(&record.article.featured_image_credit.creator);
        self.credit_origin
            .set_text(&record.article.featured_image_credit.origin);
        self.credit_license
            .set_text(&record.article.featured_image_credit.license);
        self.featured_entry
            .set_text(&record.article.featured_media_id.to_string());
        let conflict = record.article.online_changed;
        *self.current.borrow_mut() = Some(record);
        self.refresh_badge();
        self.refresh_header();
        self.refresh_details_fields();
        self.rebuild_blocks();
        self.refresh_checklist();
        self.conflict_bar.set_visible(conflict);
        self.load_terms_async();
    }

    pub fn load_terms_async(&self) {
        if self.preview || !self.client.borrow().is_signed_in() {
            return;
        }
        let client = WpClient::clone(&self.client.borrow());
        let app = self.clone();
        spawn_result(
            move || {
                (
                    client.list_categories(100).unwrap_or_default(),
                    client.list_tags(100).unwrap_or_default(),
                    client.list_authors(100).unwrap_or_default(),
                )
            },
            move |(categories, tags, authors)| {
                *app.terms.borrow_mut() = TermCatalog {
                    categories,
                    tags,
                    authors,
                };
                app.refresh_details_fields();
            },
        );
    }

    pub fn set_terms_preview(&self, catalog: TermCatalog) {
        *self.terms.borrow_mut() = catalog;
    }

    pub fn new_article(&self) {
        let mut article = Article::new_local();
        if let Some(site) = self.client.borrow().site() {
            article.site_url = site.site_url.clone();
        }
        let record = DraftRecord::new(article);
        if !self.preview {
            {
                let mut drafts = self.drafts.borrow_mut();
                drafts.insert(0, record.clone());
            }
            let _ = self.store.save(&record);
        }
        self.load_record(record);
        self.set_status(&tr("Neuer Artikel", "New article"));
        self.refresh_sidebar();
    }

    pub fn upload_async(&self, submit: bool) {
        if self.in_flight.get() {
            return;
        }
        if self.preview {
            if submit {
                self.set_status(&tr(
                    "Vorschau: Einreichen ist hier nicht aktiv",
                    "Preview: submit is disabled here",
                ));
            }
            return;
        }
        if !self.client.borrow().is_signed_in() {
            self.set_status(&tr("Nicht angemeldet", "Not signed in"));
            return;
        }
        let Some(mut record) = self.current.borrow().clone() else {
            return;
        };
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
        self.set_badge(&tr("Lädt hoch", "Uploading"), "dirty");
        let client = WpClient::clone(&self.client.borrow());
        let app = self.clone();
        spawn_result(
            move || wp::upload_article(&client, &article),
            move |result| {
                app.in_flight.set(false);
                match result {
                    Ok(wp::UploadResult::Synced(remote)) => {
                        let mut updated = app.current.borrow().as_ref().map(|r| r.article.clone());
                        if let Some(local) = updated.as_mut() {
                            let mut merged = local.clone();
                            merged.status = if submit { "pending".into() } else { merged.status };
                            sync::note_synced(&mut merged, &remote);
                            app.apply_article_to_current(merged.clone());
                            if let Some(rec) = app.current.borrow_mut().as_mut() {
                                rec.dirty = false;
                            }
                        }
                        app.last_edit.set(None);
                        app.save_record_only();
                        app.refresh_badge();
                        app.refresh_header();
                        app.refresh_checklist();
                        app.set_status(&if submit {
                            tr("Zur Prüfung eingereicht", "Submitted for review")
                        } else {
                            tr("In WordPress gespeichert", "Saved in WordPress")
                        });
                        app.refresh_sidebar();
                        if let Some(rec) = app.current.borrow().as_ref() {
                            let title = rec.article.title.clone();
                            if title != app.title_entry.text() {
                                app.suppress.set(true);
                                app.title_entry.set_text(&title);
                                app.suppress.set(false);
                            }
                        }
                    }
                    Ok(wp::UploadResult::Conflict(remote)) => {
                        app.apply_article_to_current(remote);
                        let rec = app.current.borrow().clone();
                        if let Some(mut rec) = rec {
                            rec.article.online_changed = true;
                            app.clone().show_conflict(rec);
                        }
                        app.refresh_badge();
                        app.set_status(&tr(
                            "Online geändert. Bitte entscheiden.",
                            "Changed online. Please decide.",
                        ));
                    }
                    Err(err) => {
                        app.set_badge(&tr("Upload fehlgeschlagen", "Upload failed"), "error");
                        app.set_status(&err.user_message(english()));
                        app.refresh_badge();
                    }
                }
            },
        );
    }

    fn save_record_only(&self) {
        if self.preview {
            return;
        }
        if let Some(record) = self.current.borrow().clone() {
            let mut record = record;
            record.last_local_save = now_millis();
            let _ = self.store.save(&record);
            *self.current.borrow_mut() = Some(record.clone());
            let mut drafts = self.drafts.borrow_mut();
            if let Some(existing) = drafts
                .iter_mut()
                .find(|d| d.article.local_id == record.article.local_id)
            {
                *existing = record;
            } else {
                drafts.push(record);
            }
        }
    }

    pub fn show_conflict(&self, mut record: DraftRecord) {
        record.article.online_changed = true;
        self.conflict_label.set_text(&tr(
            "Der Artikel wurde online geändert. Was möchtest du tun?",
            "The article changed online. What do you want to do?",
        ));
        self.conflict_bar.set_visible(true);
        *self.current.borrow_mut() = Some(record);
        self.refresh_badge();
        self.refresh_checklist();
    }

    pub fn conflict_copy(&self) {
        let Some(record) = self.current.borrow().clone() else {
            return;
        };
        let copy = sync::make_conflict_copy(&record.article, english());
        let new_record = DraftRecord::new(copy);
        self.conflict_bar.set_visible(false);
        self.load_record(new_record.clone());
        self.save_record_only();
        self.set_status(&tr("Als Kopie gespeichert", "Saved as a copy"));
        self.refresh_sidebar();
    }

    pub fn conflict_load_online(&self) {
        let Some(record) = self.current.borrow().clone() else {
            return;
        };
        if record.article.remote_id <= 0 {
            return;
        }
        if self.preview {
            self.conflict_bar.set_visible(false);
            self.refresh_badge();
            return;
        }
        let client = WpClient::clone(&self.client.borrow());
        let remote_id = record.article.remote_id;
        let app = self.clone();
        self.set_status(&tr("Lade Online-Fassung …", "Loading online version …"));
        spawn_result(
            move || client.get_post(remote_id),
            move |result| match result {
                Ok(remote) => {
                    if let Some(current) = app.current.borrow_mut().as_mut() {
                        sync::apply_remote(&mut current.article, &remote);
                        current.dirty = false;
                    }
                    let updated = app.current.borrow().clone();
                    if let Some(updated) = updated {
                        app.load_record(updated);
                    }
                    app.conflict_bar.set_visible(false);
                    app.set_status(&tr("Online-Fassung geladen", "Online version loaded"));
                }
                Err(err) => {
                    app.set_status(&err.user_message(english()));
                }
            },
        );
    }

    pub fn open_browser_preview(&self) {
        let Some(record) = self.current.borrow().clone() else {
            return;
        };
        let link = record.article.link.clone();
        if link.is_empty() {
            self.set_status(&tr(
                "Keine Vorschau-Links vorhanden, noch nicht gespeichert",
                "No preview link yet, article not saved online",
            ));
            return;
        }
        let _ = std::process::Command::new("xdg-open").arg(link).spawn();
        self.set_status(&tr("Vorschau im Browser geöffnet", "Preview opened in the browser"));
    }

    pub fn check_submit(&self, submit: bool) {
        let Some(record) = self.current.borrow().clone() else {
            return;
        };
        let mut article = record.article.clone();
        article.content = crate::blocks::serialize_blocks(&self.blocks.borrow());
        let result = crate::article::validate_article(&article, &Default::default());
        self.refresh_checklist();
        if !result.ok() {
            let missing: Vec<String> = result
                .missing
                .iter()
                .map(|k| crate::article::check_label(k, english()))
                .collect();
            self.set_status(&format!(
                "{}: {}",
                tr("Fehlt", "Missing"),
                missing.join(", ")
            ));
            if submit {
                self.details_pane.set_visible(true);
                self.details_visible.set(true);
            }
            return;
        }
        if submit {
            self.upload_async(true);
        } else {
            self.set_status(&tr(
                "Alles Pflichtfelder sind gesetzt",
                "All required fields are set",
            ));
        }
    }

    pub fn save_and_upload(&self) {
        self.save_local();
        self.upload_async(false);
    }

    /// Apply the widgets marked `no_show_all` after the window was shown.
    pub fn reconcile_visibility(&self) {
        if self.details_visible.get() {
            self.details_pane.show_all();
        }
        self.details_pane.set_visible(self.details_visible.get());
        if std::env::var_os("PICA_DEBUG").is_some() {
            eprintln!(
                "pica debug: details_visible={} details_pane.visible={} details_scroll.visible={}",
                self.details_visible.get(),
                self.details_pane.is_visible(),
                self.details_pane.children().first().map(|c| c.is_visible()).unwrap_or(false)
            );
        }
        let conflict = self
            .current
            .borrow()
            .as_ref()
            .is_some_and(|r| r.article.online_changed);
        self.conflict_bar.set_visible(conflict);
    }
}

pub fn build_app(
    glass: &GlassWindow,
    preview_state: Option<PreviewState>,
    client: WpClient,
    store: DraftStore,
) -> App {
    let win = glass.window().clone();
    win.set_size_request(900, 600);
    theme::install(&win);

    let preview = preview_state.is_some();
    let root = Box::new(Orientation::Horizontal, 0);
    root.set_vexpand(true);

    let stack = Stack::new();
    stack.set_vexpand(true);
    stack.set_hexpand(true);

    // ── Shared widgets (main workspace) ────────────────────────────────────
    let sidebar = GlassSidebar::new(280);
    let sb_header = Box::new(Orientation::Horizontal, 8);
    sb_header.set_margin_start(16);
    sb_header.set_margin_end(14);
    sb_header.set_margin_top(14);
    sb_header.set_margin_bottom(4);
    GlassWindow::attach_drag_handle(&win, &sb_header);
    let site_box = Box::new(Orientation::Vertical, 0);
    let sidebar_site = Label::new(Some("Pica"));
    sidebar_site.set_xalign(0.0);
    style(&sidebar_site, "pica-site-name");
    let sidebar_host = Label::new(Some(""));
    sidebar_host.set_xalign(0.0);
    style(&sidebar_host, "pica-site-host");
    site_box.pack_start(&sidebar_site, false, false, 0);
    site_box.pack_start(&sidebar_host, false, false, 0);
    sb_header.pack_start(&site_box, true, true, 0);
    sidebar.add(&sb_header);

    let account_row = Box::new(Orientation::Horizontal, 8);
    account_row.set_margin_start(14);
    account_row.set_margin_end(14);
    account_row.set_margin_bottom(6);
    let sidebar_account = Label::new(Some(""));
    sidebar_account.set_xalign(0.0);
    style(&sidebar_account, "pica-site-host");
    let signout_btn = Button::with_label(&tr("Abmelden", "Sign out"));
    signout_btn.set_focus_on_click(false);
    style(&signout_btn, "pica-chip");
    account_row.pack_start(&sidebar_account, true, true, 0);
    account_row.pack_end(&signout_btn, false, false, 0);
    sidebar.add(&account_row);

    let search = SearchEntry::new();
    search.set_placeholder_text(Some(&tr("Artikel suchen", "Search articles")));
    search.set_margin_start(12);
    search.set_margin_end(12);
    search.set_margin_bottom(8);
    style(&search, "pica-search");
    sidebar.add(&search);

    let chips_wrap = Box::new(Orientation::Vertical, 4);
    chips_wrap.set_margin_start(12);
    chips_wrap.set_margin_end(12);
    chips_wrap.set_margin_bottom(8);
    let chips_row_a = Box::new(Orientation::Horizontal, 6);
    let chips_row_b = Box::new(Orientation::Horizontal, 6);
    let mut filter_buttons = Vec::new();
    for (i, filter) in [
        Filter::All,
        Filter::Draft,
        Filter::Pending,
        Filter::Published,
        Filter::Local,
    ]
    .into_iter()
    .enumerate()
    {
        let button = Button::with_label(&filter.label());
        button.set_focus_on_click(false);
        style(&button, "pica-chip");
        if i < 3 {
            chips_row_a.add(&button);
        } else {
            chips_row_b.add(&button);
        }
        filter_buttons.push((filter, button));
    }
    chips_wrap.add(&chips_row_a);
    chips_wrap.add(&chips_row_b);
    sidebar.add(&chips_wrap);

    let list_scroll = ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
    list_scroll.set_policy(PolicyType::Never, PolicyType::Automatic);
    list_scroll.set_margin_start(10);
    list_scroll.set_margin_end(10);
    list_scroll.set_margin_bottom(10);
    let list = ListBox::new();
    list.set_selection_mode(SelectionMode::Single);
    list.set_activate_on_single_click(true);
    style(&list, "pica-list");
    list_scroll.add(&list);
    sidebar.widget().pack_start(&list_scroll, true, true, 0);

    // ── Main editor column ─────────────────────────────────────────────────
    let content_col = Box::new(Orientation::Vertical, 0);
    content_col.set_hexpand(true);
    style(&content_col, "pica-pane");

    let header_eb = gtk::EventBox::new();
    header_eb.set_visible_window(false);
    let header = Box::new(Orientation::Horizontal, 8);
    header.set_margin_start(16);
    header.set_margin_end(12);
    header.set_margin_top(10);
    header.set_margin_bottom(8);
    header_eb.add(&header);
    GlassWindow::attach_drag_handle(&win, &header_eb);

    let header_title = Label::new(Some("Pica"));
    header_title.set_xalign(0.0);
    header_title.set_ellipsize(gtk::pango::EllipsizeMode::End);
    style(&header_title, "pica-header-title");
    header.pack_start(&header_title, false, false, 0);

    let sync_badge = Label::new(Some(""));
    sync_badge.set_valign(Align::Center);
    style(&sync_badge, "pica-badge");
    header.pack_start(&sync_badge, false, false, 0);
    header.pack_start(&Box::new(Orientation::Horizontal, 0), true, true, 0);

    let new_btn = Button::with_label(&tr("Neu", "New"));
    new_btn.set_focus_on_click(false);
    new_btn.set_tooltip_text(Some(&tr("Neuer Artikel (Ctrl+N)", "New article (Ctrl+N)")));
    style(&new_btn, "pica-action-btn");
    let preview_btn = Button::with_label(&tr("Vorschau", "Preview"));
    preview_btn.set_focus_on_click(false);
    style(&preview_btn, "pica-action-btn");
    let details_btn = Button::with_label(&tr("Details", "Details"));
    details_btn.set_focus_on_click(false);
    style(&details_btn, "pica-action-btn");
    let save_btn = Button::with_label(&tr("Speichern", "Save"));
    save_btn.set_focus_on_click(false);
    save_btn.set_tooltip_text(Some(&tr("Speichern und hochladen (Ctrl+S)", "Save and upload (Ctrl+S)")));
    style(&save_btn, "pica-action-btn");
    style(&save_btn, "primary");
    let submit_btn = Button::with_label(&tr("Einreichen", "Submit"));
    submit_btn.set_focus_on_click(false);
    style(&submit_btn, "pica-action-btn");
    header.pack_start(&new_btn, false, false, 0);
    header.pack_start(&preview_btn, false, false, 0);
    header.pack_start(&details_btn, false, false, 0);
    header.pack_start(&save_btn, false, false, 0);
    header.pack_start(&submit_btn, false, false, 0);
    let controls = WindowControlsPill::new(&win);
    controls.widget().set_margin_start(4);
    header.pack_start(controls.widget(), false, false, 0);
    content_col.pack_start(&header_eb, false, false, 0);

    let conflict_bar = Box::new(Orientation::Horizontal, 8);
    conflict_bar.set_margin_start(16);
    conflict_bar.set_margin_end(16);
    conflict_bar.set_margin_bottom(8);
    conflict_bar.set_no_show_all(true);
    style(&conflict_bar, "pica-conflict-bar");
    let conflict_label = Label::new(Some(""));
    conflict_label.set_xalign(0.0);
    conflict_label.set_line_wrap(true);
    conflict_label.show();
    let copy_btn = Button::with_label(&tr("Meine als Kopie speichern", "Save mine as a copy"));
    copy_btn.show();
    copy_btn.set_focus_on_click(false);
    style(&copy_btn, "pica-action-btn");
    let online_btn = Button::with_label(&tr("Online-Fassung laden", "Load online version"));
    online_btn.show();
    online_btn.set_focus_on_click(false);
    style(&online_btn, "pica-action-btn");
    conflict_bar.pack_start(&conflict_label, true, true, 0);
    conflict_bar.pack_end(&copy_btn, false, false, 0);
    conflict_bar.pack_end(&online_btn, false, false, 0);
    content_col.pack_start(&conflict_bar, false, false, 0);

    let title_entry = Entry::new();
    title_entry.set_placeholder_text(Some(&tr("Titel des Artikels", "Article title")));
    title_entry.set_margin_start(16);
    title_entry.set_margin_end(16);
    title_entry.set_margin_top(4);
    title_entry.set_margin_bottom(4);
    style(&title_entry, "pica-title-entry");
    content_col.pack_start(&title_entry, false, false, 0);

    let editor_scroll = ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
    editor_scroll.set_policy(PolicyType::Never, PolicyType::Automatic);
    editor_scroll.set_vexpand(true);
    editor_scroll.set_margin_start(12);
    editor_scroll.set_margin_end(12);
    editor_scroll.set_margin_bottom(10);
    style(&editor_scroll, "pica-editor-scroll");
    let blocks_box = Box::new(Orientation::Vertical, 8);
    blocks_box.set_margin_top(6);
    blocks_box.set_margin_bottom(6);
    editor_scroll.add(&blocks_box);
    content_col.pack_start(&editor_scroll, true, true, 0);

    // ── Details pane ───────────────────────────────────────────────────────
    let details_pane = Box::new(Orientation::Vertical, 10);
    details_pane.set_size_request(280, -1);
    details_pane.set_margin_top(10);
    details_pane.set_margin_bottom(10);
    details_pane.set_no_show_all(true);
    style(&details_pane, "pica-details-pane");
    let details_scroll = details::build_details_pane();
    details_pane.pack_start(&details_scroll.0, true, true, 0);
    details_pane.set_vexpand(true);

    let footer = Box::new(Orientation::Horizontal, 8);
    style(&footer, "pica-footer");
    let status_left = Label::new(Some(&format!("Pica {} · By VOX ICARI", env!("CARGO_PKG_VERSION"))));
    status_left.set_xalign(0.0);
    let status_right = Label::new(Some(""));
    status_right.set_xalign(1.0);
    footer.pack_start(&status_left, true, true, 0);
    footer.pack_end(&status_right, false, false, 0);
    content_col.pack_end(&footer, false, false, 0);

    let main_area = Box::new(Orientation::Horizontal, 0);
    main_area.set_hexpand(true);
    main_area.pack_start(&content_col, true, true, 0);
    main_area.pack_start(&details_pane, false, false, 0);
    root.pack_start(sidebar.widget(), false, false, 0);
    root.pack_start(&main_area, true, true, 0);
    stack.add_named(&root, "main");

    // ── Login view ─────────────────────────────────────────────────────────
    let (
        login_view,
        login_site,
        login_user,
        login_pass,
        login_status,
        signin_btn,
    ) = login::build_login_view(&win);
    stack.add_named(&login_view, "login");
    stack.set_visible_child_name("login");
    glass.set_child(&stack);

    let app = App {
        win: win.clone(),
        preview,
        client: Rc::new(RefCell::new(client)),
        store,
        drafts: Rc::new(RefCell::new(Vec::new())),
        current: Rc::new(RefCell::new(None)),
        blocks: Rc::new(RefCell::new(Vec::new())),
        terms: Rc::new(RefCell::new(TermCatalog::default())),
        filter: Rc::new(Cell::new(Filter::All)),
        details_visible: Rc::new(Cell::new(false)),
        suppress: Rc::new(Cell::new(false)),
        in_flight: Rc::new(Cell::new(false)),
        allow_close: Rc::new(Cell::new(false)),
        last_edit: Rc::new(Cell::new(None)),
        stack: stack.clone(),
        sidebar_site,
        sidebar_host,
        sidebar_account,
        signout_btn,
        login_site,
        login_user,
        login_pass,
        login_status,
        signin_btn,
        search,
        list,
        filter_buttons: Rc::new(filter_buttons),
        header_title,
        sync_badge,
        title_entry,
        blocks_box,
        details_pane,
        details_btn,
        excerpt_entry: details_scroll.1 .0,
        categories_entry: details_scroll.1 .1,
        tags_entry: details_scroll.1 .2,
        authors_entry: details_scroll.1 .3,
        featured_entry: details_scroll.1 .4,
        credit_creator: details_scroll.1 .5,
        credit_origin: details_scroll.1 .6,
        credit_license: details_scroll.1 .7,
        credit_line: details_scroll.1 .8,
        checklist_box: details_scroll.1 .9,
        conflict_bar,
        conflict_label,
        status_left,
        status_right,
    };

    details::wire_details(&app);

    // ── Wiring ─────────────────────────────────────────────────────────────
    {
        let app = app.clone();
        let w = app.title_entry.clone();
        w.connect_changed(move |entry| {
            if app.suppress.get() {
                return;
            }
            if let Some(record) = app.current.borrow_mut().as_mut() {
                record.article.title = entry.text().to_string();
            }
            app.touch_edit();
        });
    }
    {
        let app = app.clone();
        new_btn.connect_clicked(move |_| app.new_article());
    }
    {
        let app = app.clone();
        preview_btn.connect_clicked(move |_| app.open_browser_preview());
    }
    {
        let app = app.clone();
        save_btn.connect_clicked(move |_| app.save_and_upload());
    }
    {
        let app = app.clone();
        submit_btn.connect_clicked(move |_| app.check_submit(true));
    }
    {
        let app = app.clone();
        let w = app.details_btn.clone();
        w.connect_clicked(move |_| {
            let visible = !app.details_visible.get();
            app.details_visible.set(visible);
            app.details_pane.set_visible(visible);
        });
    }
    {
        let app = app.clone();
        copy_btn.connect_clicked(move |_| app.conflict_copy());
    }
    {
        let app = app.clone();
        online_btn.connect_clicked(move |_| app.conflict_load_online());
    }
    {
        let app = app.clone();
        let w = app.signout_btn.clone();
        w.connect_clicked(move |_| app.sign_out());
    }
    {
        let app = app.clone();
        let w = app.signin_btn.clone();
        w.connect_clicked(move |_| app.sign_in_async());
    }
    {
        let app = app.clone();
        let w = app.search.clone();
        w.connect_search_changed(move |_| app.refresh_sidebar());
    }
    for (filter, button) in app.filter_buttons.iter().cloned() {
        let app = app.clone();
        button.connect_clicked(move |_| {
            app.filter.set(filter);
            app.refresh_sidebar();
            for (f, b) in app.filter_buttons.iter() {
                let ctx = b.style_context();
                if *f == filter {
                    ctx.add_class("active");
                } else {
                    ctx.remove_class("active");
                }
            }
        });
    }
    {
        let app = app.clone();
        let w = app.list.clone();
        w.connect_row_selected(move |_, row| {
            if app.suppress.get() {
                return;
            }
            let Some(row) = row else { return };
            let id = row.widget_name().to_string();
            let record = app
                .drafts
                .borrow()
                .iter()
                .find(|d| d.article.local_id == id)
                .cloned();
            if let Some(record) = record {
                let same = app
                    .current
                    .borrow()
                    .as_ref()
                    .is_some_and(|c| c.article.local_id == record.article.local_id);
                if !same {
                    app.load_record(record);
                    app.set_status("");
                }
            }
        });
    }
    {
        let app = app.clone();
        win.connect_key_press_event(move |_, ev| {
            let ctrl = ev.state().contains(gdk::ModifierType::CONTROL_MASK);
            if ctrl {
                match ev.keyval() {
                    gdk::keys::constants::s | gdk::keys::constants::S => {
                        app.save_and_upload();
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
            glib::Propagation::Proceed
        });
    }
    {
        let app = app.clone();
        win.connect_delete_event(move |_, _| {
            if !app.preview {
                app.save_local();
            }
            app.allow_close.set(true);
            glib::Propagation::Proceed
        });
    }

    // Autosave (2 s after typing) and upload (30 s after typing).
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

    // Default filter chip active.
    if let Some((_, first)) = app.filter_buttons.first() {
        first.style_context().add_class("active");
    }

    // ── Initial state ──────────────────────────────────────────────────────
    if let Some(state) = preview_state {
        app.enter_preview(state);
    } else if app.client.borrow().is_signed_in() {
        app.enter_workspace();
    } else {
        app.stack.set_visible_child_name("login");
    }
    app
}

impl App {
    pub fn enter_workspace(&self) {
        let signed = self.client.borrow().is_signed_in();
        if signed {
            let (site_name, host, user_label) = {
                let client = self.client.borrow();
                let site = client.site();
                (
                    site.map(|s| s.name.clone()).unwrap_or_else(|| "WordPress".into()),
                    client.site_url().to_string(),
                    client
                        .user()
                        .map(|u| format!("{} · @{}", u.name, u.username))
                        .unwrap_or_default(),
                )
            };
            self.sidebar_site.set_text(&site_name);
            self.sidebar_host.set_text(&host);
            self.sidebar_account.set_text(&user_label);
            self.signout_btn.set_visible(true);
        }
        self.stack.set_visible_child_name("main");
        let drafts = self.store.list();
        *self.drafts.borrow_mut() = drafts;
        self.refresh_sidebar();
        if self.current.borrow().is_none() {
            let first = self.drafts.borrow().first().cloned();
            match first {
                Some(record) => self.load_record(record),
                None => self.new_article(),
            }
        }
    }

    pub fn enter_preview(&self, state: PreviewState) {
        self.sidebar_site.set_text(&state.site.name);
        self.sidebar_host.set_text(&state.site.site_url);
        self.sidebar_account.set_text(&format!("{} · @{}", state.user.name, state.user.username));
        self.signout_btn.set_visible(false);
        self.set_terms_preview(TermCatalog {
            categories: vec![
                Term { id: 3, name: "Schule".into() },
                Term { id: 4, name: "Kultur".into() },
            ],
            tags: vec![
                Term { id: 7, name: "Zeitung".into() },
                Term { id: 8, name: "Redaktion".into() },
            ],
            authors: vec![
                Term { id: 1, name: "Oskar".into() },
                Term { id: 2, name: "Mara Klein".into() },
            ],
        });
        if !state.signed_in {
            self.stack.set_visible_child_name("login");
            self.login_site.set_text(&state.site.site_url);
            self.login_user.set_text(&state.user.username);
            self.login_pass.set_text("xxxx xxxx xxxx xxxx");
            self.login_status.set_text(&tr(
                "Vorschau der Anmeldung",
                "Login preview",
            ));
            for (_f, b) in self.filter_buttons.iter() {
                b.set_sensitive(false);
            }
            return;
        }
        let records: Vec<DraftRecord> = state
            .list
            .iter()
            .cloned()
            .map(DraftRecord::new)
            .collect();
        *self.drafts.borrow_mut() = records;
        self.stack.set_visible_child_name("main");
        let mut active = DraftRecord::new(state.article.clone());
        active.dirty = false;
        if state.screen == "details" {
            self.details_visible.set(true);
            self.details_pane.set_visible(true);
        }
        if state.screen == "check" || state.screen == "offline" || state.screen == "conflict" {
            if state.screen != "offline" {
                self.details_visible.set(true);
                self.details_pane.set_visible(true);
            }
        }
        self.load_record(active);
        self.refresh_sidebar();
        if state.screen == "conflict" {
            self.conflict_bar.set_visible(true);
        }
        if state.screen == "offline" {
            self.set_status(&tr(
                "Offline: Entwurf liegt auf diesem Rechner",
                "Offline: draft lives on this computer",
            ));
        }
    }
}

/// Sign in from the login view: discover the site, then check the application
/// password. Runs in a worker thread; the UI updates when the result arrives.
impl App {
    pub fn sign_in_async(&self) {
        let input = self.login_site.text().to_string();
        let username = self.login_user.text().to_string();
        let password = self.login_pass.text().to_string();
        self.login_status.set_text(&tr("Verbinde …", "Connecting …"));
        self.signin_btn.set_sensitive(false);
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
                app.signin_btn.set_sensitive(true);
                match result {
                    Ok((client, site, user)) => {
                        *app.client.borrow_mut() = client;
                        app.login_status.set_text("");
                        app.login_pass.set_text("");
                        tracing_note(&site.name, &user.username);
                        app.enter_workspace();
                    }
                    Err(err) => {
                        app.login_status
                            .set_text(&err.user_message(english()));
                    }
                }
            },
        );
    }

    pub fn sign_out(&self) {
        self.client.borrow_mut().sign_out();
        self.stack.set_visible_child_name("login");
        self.login_pass.set_text("");
        self.sidebar_account.set_text("");
        self.set_status("");
    }
}

fn tracing_note(_site: &str, _user: &str) {}

/// Helper used by details and editor panes to build a small field block.
pub fn field(label_text: &str, entry: &Entry) -> Box {
    let column = Box::new(Orientation::Vertical, 3);
    let label = Label::new(Some(label_text));
    label.set_xalign(0.0);
    style(&label, "pica-field-label");
    label.set_mnemonic_widget(Some(entry));
    column.pack_start(&label, false, false, 0);
    column.pack_start(entry, false, false, 0);
    column
}

pub fn text_view(value: &str, css: &str) -> TextView {
    let view = TextView::new();
    view.set_wrap_mode(gtk::WrapMode::WordChar);
    view.set_accepts_tab(false);
    view.set_left_margin(4);
    view.set_right_margin(4);
    view.set_top_margin(2);
    view.set_bottom_margin(2);
    style(&view, css);
    if let Some(buffer) = view.buffer() {
        buffer.set_text(value);
    }
    view
}

pub fn fit_view(view: &TextView, text: &str) {
    let lines = text.lines().count().max(1);
    let height = 10 + lines as i32 * 20;
    view.set_size_request(-1, height.clamp(30, 600));
}

pub fn scroll_wrap(child: &impl IsA<gtk::Widget>) -> gtk::ScrolledWindow {
    let scroll = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
    scroll.set_policy(PolicyType::Never, PolicyType::Automatic);
    scroll.set_max_content_height(280);
    scroll.set_propagate_natural_height(true);
    scroll.add(child);
    scroll
}

