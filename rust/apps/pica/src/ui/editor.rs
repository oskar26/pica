//! Editor canvas: title, byline, block cards, inline formatting toolbar.

use super::{btn, lbl, link_btn, text_entry, App};
use crate::blocks::{
    self, editable, editable_text, image_fields, inline_editable, raw_inner, set_editable_text,
    set_raw_inner, parse_inline, serialize_inline, InlineFormat, InlineKind,
};
use crate::i18n::{english, tr};
use finn_ui::gtk::{
    self, glib, prelude::*, Align, Box, Orientation, TextBuffer, TextTag, TextView,
};
use finn_ui::style;
use std::rc::Rc;

fn ensure_tag(buffer: &TextBuffer, kind: &InlineKind) -> gtk::TextTag {
    let name = match kind {
        InlineKind::Bold => "bold".to_string(),
        InlineKind::Italic => "italic".to_string(),
        InlineKind::Strike => "strike".to_string(),
        InlineKind::Link { url } => format!("link:{url}"),
        InlineKind::Mark => "mark".to_string(),
        InlineKind::Code => "code".to_string(),
        InlineKind::Sup => "sup".to_string(),
        InlineKind::Sub => "sub".to_string(),
    };
    let Some(table) = buffer.tag_table() else {
        let tag = TextTag::new(Some(&name));
        return tag;
    };
    let tag = if let Some(tag) = table.lookup(&name) {
        tag
    } else {
        let tag = TextTag::new(Some(&name));
        match kind {
            InlineKind::Bold => tag.set_weight(700),
            InlineKind::Italic => tag.set_style(gtk::pango::Style::Italic),
            InlineKind::Strike => tag.set_strikethrough(true),
            InlineKind::Link { .. } => {
                tag.set_underline(gtk::pango::Underline::Single);
                tag.set_foreground(Some("#007BFF"));
            }
            InlineKind::Mark => tag.set_background(Some("#BFDBFF")),
            InlineKind::Code => tag.set_family(Some("monospace")),
            InlineKind::Sup => tag.set_rise(6000),
            InlineKind::Sub => tag.set_rise(-3000),
        }
        table.add(&tag);
        tag
    };
    tag
}

fn format_kind(name: &str) -> Option<InlineKind> {
    match name {
        "bold" => Some(InlineKind::Bold),
        "italic" => Some(InlineKind::Italic),
        "strike" => Some(InlineKind::Strike),
        "mark" => Some(InlineKind::Mark),
        "code" => Some(InlineKind::Code),
        "sup" => Some(InlineKind::Sup),
        "sub" => Some(InlineKind::Sub),
        other => other
            .strip_prefix("link:")
            .map(|url| InlineKind::Link { url: url.to_string() }),
    }
}

fn buffer_formats(buffer: &TextBuffer) -> Vec<InlineFormat> {
    let mut out = Vec::new();
    let Some(table) = buffer.tag_table() else { return out };
    let mut names: Vec<String> = Vec::new();
    let mut iter = buffer.start_iter();
    while !iter.is_end() {
        for tag in iter.tags() {
            if let Some(name) = tag.name() {
                if !names.contains(&name.to_string()) {
                    names.push(name.to_string());
                }
            }
        }
        iter.forward_char();
    }
    for name in names {
        let Some(kind) = format_kind(&name) else { continue };
        let Some(tag) = table.lookup(&name) else { continue };
        let mut iter = buffer.start_iter();
        while !iter.is_end() {
            if iter.starts_tag(Some(&tag)) {
                let start = iter.offset();
                let mut end_iter = iter.clone();
                while !end_iter.is_end() && end_iter.has_tag(&tag) {
                    end_iter.forward_char();
                }
                let end = end_iter.offset();
                if end > start {
                    out.push(InlineFormat {
                        start: start as usize,
                        end: end as usize,
                        kind: kind.clone(),
                    });
                }
                iter = end_iter;
            } else {
                iter.forward_char();
            }
        }
    }
    out
}

fn buffer_text(buffer: &TextBuffer) -> String {
    let (start, end) = buffer.bounds();
    buffer.text(&start, &end, true).map(|g| g.to_string()).unwrap_or_default()
}

impl App {
    pub fn refresh_editor_meta(&self) {
        let Some(article) = self.current_article() else { return };
        let authors: Vec<String> = article
            .ppma_authors
            .iter()
            .map(|id| {
                self.cat
                    .borrow()
                    .authors
                    .iter()
                    .find(|t| t.id == *id || t.id + 4 == *id)
                    .map(|t| t.name.clone())
                    .unwrap_or_else(|| format!("Autor {id}"))
            })
            .collect();
        let authors = if authors.is_empty() {
            article
                .author_ids
                .iter()
                .map(|id| {
                    self.cat
                        .borrow()
                        .authors
                        .iter()
                        .find(|t| t.id == *id)
                        .map(|t| t.name.clone())
                        .unwrap_or_else(|| format!("Autor {id}"))
                })
                .collect::<Vec<_>>()
        } else {
            authors
        };
        let category = article
            .category_ids
            .iter()
            .map(|id| {
                self.cat
                    .borrow()
                    .categories
                    .iter()
                    .find(|t| t.id == *id)
                    .map(|t| t.name.clone())
                    .unwrap_or_else(|| format!("Kategorie {id}"))
            })
            .next()
            .unwrap_or_default();
        let mut by = String::new();
        if !authors.is_empty() {
            by.push_str(&format!("Von {}", authors.join(" und ")));
        }
        if !category.is_empty() {
            if !by.is_empty() {
                by.push_str(" · ");
            }
            by.push_str(&category);
        }
        self.byline.set_text(&by);
        let words = blocks::word_count(&self.blocks.borrow());
        let label = if words == 0 {
            format!("0 {}", tr("Wörter", "words"))
        } else if words < 200 {
            format!("< 1 {} · {} {}", tr("Min. Lesen", "min read"), words, tr("Wörter", "words"))
        } else {
            format!(
                "{} {} · {} {}",
                words / 200,
                tr("Min. Lesen", "min read"),
                words,
                tr("Wörter", "words")
            )
        };
        self.words_lbl.set_text(&label);
        let editable = article.is_editable_content();
        self.title_entry.set_sensitive(editable);
        self.readonly_banner.set_visible(!editable);
        if !editable {
            let banner_text = if article.read_only {
                tr(
                    "Nur lesbar: Layout aus Elementor. Bitte im Browser bearbeiten.",
                    "Read only: Elementor layout. Edit in the browser.",
                )
            } else if article.status == "publish" {
                tr(
                    "Nur lesbar: veröffentlichte Artikel werden im Browser bearbeitet.",
                    "Read only: published articles are edited in the browser.",
                )
            } else {
                tr(
                    "Nur lesbar: klassischer Inhalt wird im Browser bearbeitet.",
                    "Read only: classic content is edited in the browser.",
                )
            };
            if let Some(lbl) = self
                .readonly_banner
                .children()
                .first()
                .and_then(|w| w.downcast_ref::<gtk::Label>())
            {
                lbl.set_text(&banner_text);
            }
            self.readonly_banner.set_visible(true);
            for child in self.readonly_banner.children() {
                child.show_all();
            }
        }
    }

    pub fn active_toolbar(&self, index: usize) {
        self.active_block.set(index);
        let has_selection = self
            .selection
            .borrow()
            .map(|(a, b)| b > a)
            .unwrap_or(false);
        let doc_editable = self
            .current_article()
            .map(|a| a.is_editable_content())
            .unwrap_or(false);
        let show = doc_editable && (has_selection || self.preview);
        for (i, tb) in self.toolbars.borrow().iter().enumerate() {
            if i == index && show {
                tb.set_visible(true);
                tb.show_all();
            } else {
                tb.set_visible(false);
            }
        }
        for (i, card) in self.cards.borrow().iter().enumerate() {
            let ctx = card.style_context();
            if i == index && doc_editable {
                ctx.add_class("focused");
            } else {
                ctx.remove_class("focused");
            }
        }
    }

    pub fn rebuild_editor(&self) {
        for child in self.blocks_box.children() {
            self.blocks_box.remove(&child);
        }
        self.views.borrow_mut().clear();
        self.cards.borrow_mut().clear();
        self.toolbars.borrow_mut().clear();
        let snapshot = self.blocks.borrow().clone();
        let editable_doc = self
            .current_article()
            .map(|a| a.is_editable_content())
            .unwrap_or(false);
        for (index, block) in snapshot.iter().enumerate() {
            if block.is_free() && block.inner_html.trim().is_empty() {
                self.views.borrow_mut().push(None);
                continue;
            }
            let (card, view_opt, toolbar) = self.build_block(index, block, editable_doc);
            self.views.borrow_mut().push(view_opt);
            self.cards.borrow_mut().push(card.clone());
            self.toolbars.borrow_mut().push(toolbar.clone());
            self.blocks_box.pack_start(&card, false, false, 0);
        }
        let plus_row = Box::new(Orientation::Horizontal, 8);
        plus_row.set_margin_top(4);
        let plus = btn("+", "pica-plus-btn");
        plus.set_tooltip_text(Some(&tr("Block hinzufügen", "Add block")));
        if editable_doc {
            let app = self.clone();
            plus.connect_clicked(move |_| app.open_inserter_dialog());
        } else {
            plus.set_sensitive(false);
        }
        plus_row.pack_start(&plus, false, false, 0);
        self.blocks_box.pack_start(&plus_row, false, false, 0);
        self.blocks_box.show_all();
        self.refresh_editor_meta();
        for (i, card) in self.cards.borrow().iter().enumerate() {
            let _ = i;
            card.show_all();
        }
        if let Some(card) = self.cards.borrow().first() {
            card.style_context().add_class("focused");
        }
        self.active_toolbar(self.active_block.get());
    }

    fn build_block(
        &self,
        index: usize,
        block: &blocks::Block,
        doc_editable: bool,
    ) -> (Box, Option<TextView>, Box) {
        let card = Box::new(Orientation::Vertical, 4);
        style(&card, "pica-block");
        card.set_halign(gtk::Align::Fill);

        let toolbar = Box::new(Orientation::Horizontal, 2);
        style(&toolbar, "pica-toolbar");
        toolbar.set_halign(Align::Start);
        toolbar.set_size_request(-1, 30);

        let is_editable_block = editable(block) && doc_editable;
        if block.name == "core/list" && blocks::list_is_nested(block) {
            card.pack_start(&lbl(&tr("Liste", "List"), "pica-field-label"), false, false, 0);
            let lines = blocks::list_lines(&block.inner_html);
            let lines_rc = Rc::new(std::cell::RefCell::new(lines));
            if lines_rc.borrow().is_empty() {
                card.pack_start(&lbl(&tr("Leere Liste", "Empty list"), "pica-empty"), false, false, 0);
            }
            for item_index in 0..lines_rc.borrow().len() {
                let (lvl, marker, text) = {
                    let b = lines_rc.borrow();
                    (b[item_index].0, b[item_index].1.clone(), b[item_index].2.clone())
                };
                let row = Box::new(Orientation::Horizontal, 8);
                row.set_margin_start((lvl as i32) * 18);
                let marker_lbl = lbl(&marker, "pica-bullet");
                marker_lbl.set_size_request(14, -1);
                marker_lbl.set_halign(Align::Start);
                marker_lbl.set_valign(Align::Center);
                row.pack_start(&marker_lbl, false, false, 0);
                let entry = text_entry("", "pica-listitem");
                entry.set_text(&text);
                entry.set_hexpand(true);
                let app = self.clone();
                let lines_ref = lines_rc.clone();
                entry.connect_changed(move |e| {
                    if app.suppress.get() {
                        return;
                    }
                    let mut lines_now = lines_ref.borrow_mut();
                    if item_index < lines_now.len() {
                        lines_now[item_index].2 = e.text().to_string();
                    }
                    let lines_clone = lines_now.clone();
                    drop(lines_now);
                    {
                        let mut blocks = app.blocks.borrow_mut();
                        if let Some(block) = blocks.get_mut(index) {
                            blocks::set_list_lines(block, &lines_clone);
                        }
                    }
                    app.commit_blocks();
                });
                row.pack_start(&entry, true, true, 0);
                card.pack_start(&row, false, false, 0);
            }
            let add = link_btn(&format!("+ {}", tr("Punkt", "Item")), "pica-link");
            add.set_halign(Align::Start);
            add.set_margin_start(14);
            let app = self.clone();
            let lines_ref = lines_rc.clone();
            add.connect_clicked(move |_| {
                {
                    let mut lines_now = lines_ref.borrow_mut();
                    lines_now.push((0, "•".to_string(), String::new()));
                    let lines_clone = lines_now.clone();
                    drop(lines_now);
                    let mut blocks = app.blocks.borrow_mut();
                    if let Some(block) = blocks.get_mut(index) {
                        blocks::set_list_lines(block, &lines_clone);
                    }
                }
                app.commit_blocks();
                app.rebuild_editor();
            });
            card.pack_start(&add, false, false, 0);
            return (card, None, toolbar);
        }
        if block.is_free() || !editable(block) {
            style(&card, "pica-locked");
            if block.name != "core/footnotes" {
                let row = Box::new(Orientation::Horizontal, 6);
                row.pack_start(&lbl(&tr("Bleibt unverändert", "Stays unchanged"), "pica-locked-label"), true, true, 0);
                card.pack_start(&row, false, false, 0);
            }
            if block.name == "core/footnotes" {
                let article = self.current_article().unwrap_or_default();
                let text = if article.sources.is_empty() {
                    tr("Quellenliste (leer)", "Source list (empty)").to_string()
                } else {
                    article
                        .sources
                        .iter()
                        .enumerate()
                        .map(|(i, s)| {
                            let mut line = format!("[{}] {}", i + 1, s.title);
                            if !s.who.is_empty() {
                                line.push_str(&format!(", {}", s.who));
                            }
                            if !s.retrieved.is_empty() {
                                line.push_str(&format!(", {} {}", tr("abgerufen am", "retrieved"), s.retrieved));
                            }
                            if !s.link.is_empty() {
                                line.push_str(&format!(", {}", s.link));
                            }
                            line
                        })
                        .collect::<Vec<_>>()
                        .join("\n")
                };
                let body = lbl(&text, "pica-footnotes");
                body.set_line_wrap(true);
                card.pack_start(&body, false, false, 0);
                return (card, None, toolbar);
            }
            let preview = blocks::plain_text(&block.inner_html.replace("><", "> <"));
            let preview = preview.split_whitespace().collect::<Vec<_>>().join(" ");
            let text = if preview.is_empty() {
                tr("Wird unverändert zurückgeschrieben.", "Written back unchanged.").to_string()
            } else {
                let mut t: String = preview.chars().take(220).collect();
                if preview.chars().count() > 220 {
                    t.push('…');
                }
                t
            };
            let body = lbl(&text, "pica-block-text");
            body.set_line_wrap(true);
            card.pack_start(&body, false, false, 0);
            return (card, None, toolbar);
        }

        if block.name == "core/image" {
            let fields = image_fields(block);
            let imagebox = Box::new(Orientation::Vertical, 6);
            style(&imagebox, "pica-imageblock");
            let frame = Box::new(Orientation::Vertical, 0);
            style(&frame, "pica-imageframe");
            let name = fields
                .url
                .rsplit('/')
                .next()
                .filter(|s| !s.is_empty())
                .unwrap_or(if fields.alt.is_empty() { "Bild" } else { &fields.alt });
            let flabel = lbl(name, "");
            flabel.set_halign(Align::Center);
            flabel.set_valign(Align::Center);
            flabel.set_hexpand(true);
            flabel.set_vexpand(true);
            frame.pack_start(&flabel, true, true, 0);
            imagebox.pack_start(&frame, false, false, 0);
            self.attach_thumbnail(&frame, &fields.url, 692, 520);
            if !fields.caption.is_empty() {
                let cap = lbl(&fields.caption, "pica-acard-meta");
                cap.set_line_wrap(true);
                imagebox.pack_start(&cap, false, false, 0);
            }
            let credit = blocks::image_credit_line(
                &fields.credit_creator,
                &fields.credit_origin,
                &fields.credit_license,
            );
            if credit.is_empty() {
                let warn_row = Box::new(Orientation::Horizontal, 8);
                style(&warn_row, "pica-warning-row");
                warn_row.pack_start(
                    &lbl(&tr("Bildnachweis fehlt (Pflicht).", "Image credit missing (required)."), "pica-warn-text"),
                    true,
                    true,
                    0,
                );
                if doc_editable {
                    let fix = btn(&tr("Nachweis ergänzen", "Add credit"), "pica-link");
                    let app = self.clone();
                    fix.connect_clicked(move |_| app.open_image_dialog(Some(index)));
                    warn_row.pack_end(&fix, false, false, 0);
                }
                imagebox.pack_start(&warn_row, false, false, 0);
            } else {
                imagebox.pack_start(&lbl(&credit, "pica-ok-text"), false, false, 0);
            }
            let links = Box::new(Orientation::Horizontal, 8);
            if doc_editable {
                let pick = btn(&tr("Bild auswählen", "Choose image"), "pica-link");
                let app = self.clone();
                pick.connect_clicked(move |_| app.open_media_picker(Some(index)));
                links.pack_start(&pick, false, false, 0);
                if !credit.is_empty() {
                    let edit = btn(&tr("Nachweis bearbeiten", "Edit credit"), "pica-link");
                    let app = self.clone();
                    edit.connect_clicked(move |_| app.open_image_dialog(Some(index)));
                    links.pack_start(&edit, false, false, 0);
                }
            }
            imagebox.pack_start(&links, false, false, 0);
            card.pack_start(&toolbar, false, false, 0);
            self.fill_block_controls(&toolbar, index, None, doc_editable);
            card.pack_start(&imagebox, false, false, 0);
            card.set_margin_top(4);
            card.set_margin_bottom(4);
            return (card, None, toolbar);
        }

        if block.name == "core/separator" || block.name == "core/spacer" {
            card.pack_start(&toolbar, false, false, 0);
            self.fill_block_controls(&toolbar, index, None, doc_editable);
            let text = if block.name == "core/separator" {
                "————————————————".to_string()
            } else {
                let height = block.attr_str("height").unwrap_or("100px");
                format!("{} {height}", tr("Abstand", "Spacer"))
            };
            card.pack_start(&lbl(&text, "pica-sep"), false, false, 0);
            return (card, None, toolbar);
        }

        if block.name == "core/list" && editable(block) && doc_editable {
            let items = blocks::list_items(block);
            let ordered = block.attr_bool("ordered").unwrap_or(false);
            card.pack_start(&toolbar, false, false, 0);
            self.fill_block_controls(&toolbar, index, None, doc_editable);
            if items.is_empty() {
                card.pack_start(&lbl(&tr("Leere Liste", "Empty list"), "pica-empty"), false, false, 0);
            }
            for (item_index, item) in items.iter().enumerate() {
                let row = Box::new(Orientation::Horizontal, 8);
                let marker = if ordered {
                    format!("{}.", item_index + 1)
                } else {
                    "•".to_string()
                };
                let marker_lbl = lbl(&marker, "pica-bullet");
                marker_lbl.set_size_request(14, -1);
                marker_lbl.set_halign(Align::Start);
                marker_lbl.set_valign(Align::Center);
                let entry = text_entry("", "pica-listitem");
                entry.set_text(item);
                entry.set_hexpand(true);
                let app = self.clone();
                entry.connect_changed(move |e| {
                    if app.suppress.get() {
                        return;
                    }
                    {
                        let mut blocks = app.blocks.borrow_mut();
                        if let Some(block) = blocks.get_mut(index) {
                            let mut items = blocks::list_items(block);
                            if item_index < items.len() {
                                items[item_index] = e.text().to_string();
                                blocks::set_list_items(block, &items);
                            }
                        }
                    }
                    app.commit_blocks();
                });
                row.pack_start(&marker_lbl, false, false, 0);
                row.pack_start(&entry, true, true, 0);
                card.pack_start(&row, false, false, 0);
            }
            let add = link_btn(&format!("+ {}", tr("Punkt", "Item")), "pica-link");
            add.set_halign(Align::Start);
            let app = self.clone();
            add.connect_clicked(move |_| {
                {
                    let mut blocks = app.blocks.borrow_mut();
                    if let Some(block) = blocks.get_mut(index) {
                        let mut items = blocks::list_items(block);
                        items.push(String::new());
                        blocks::set_list_items(block, &items);
                    }
                }
                app.commit_blocks();
                app.rebuild_editor();
            });
            card.pack_start(&add, false, false, 0);
            return (card, None, toolbar);
        }

        let inline = inline_editable(block);
        let (text, formats) = if inline {
            parse_inline(&raw_inner(block))
        } else {
            (editable_text(block), Vec::new())
        };

        let view = TextView::new();
        view.set_wrap_mode(gtk::WrapMode::WordChar);
        view.set_accepts_tab(false);
        view.set_left_margin(2);
        view.set_right_margin(2);
        view.set_top_margin(2);
        view.set_bottom_margin(2);
        let mut css_class = "pica-block-text";
        match block.name.as_str() {
            "core/heading" => {
                let level = block.attr_i64("level").unwrap_or(2);
                css_class = if level <= 2 { "pica-h2" } else { "pica-h3" };
            }
            "core/quote" | "core/pullquote" => css_class = "pica-quote",
            "core/code" | "core/preformatted" | "core/verse" => css_class = "pica-code",
            _ => {}
        }
        style(&view, "pica-block-text");
        style(&view, css_class);
        view.set_editable(is_editable_block);
        view.set_cursor_visible(is_editable_block);
        card.pack_start(&toolbar, false, false, 0);
        if is_editable_block {
            self.fill_block_controls(&toolbar, index, Some(&view), doc_editable);
        }
        card.pack_start(&view, false, false, 0);
        if matches!(block.name.as_str(), "core/quote" | "core/pullquote") {
            if let Some(cite) = block.attr_str("citation").filter(|c| !c.is_empty()) {
                card.pack_start(&lbl(&format!("— {cite}"), "pica-acard-meta"), false, false, 0);
            }
        }

        let buffer = view.buffer().expect("text view buffer");
        self.suppress.set(true);
        buffer.set_text(&text);
        if inline {
            for f in &formats {
                let tag = ensure_tag(&buffer, &f.kind);
                let start = buffer.iter_at_offset(f.start.min(text.chars().count()) as i32);
                let end = buffer.iter_at_offset(f.end.min(text.chars().count()) as i32);
                buffer.apply_tag(&tag, &start, &end);
            }
        }
        self.suppress.set(false);

        let lines = text.lines().count().max(1) as i32;
        view.set_size_request(-1, (16 + lines * 20).clamp(28, 520));

        if is_editable_block {
            let app = self.clone();
            let buf = buffer.clone();
            let view_ref = view.clone();
            buf.connect_changed(move |b| {
                if app.suppress.get() {
                    return;
                }
                let text_now = buffer_text(b);
                {
                    let mut blocks = app.blocks.borrow_mut();
                    if let Some(block) = blocks.get_mut(index) {
                        if inline_editable(block) {
                            let formats = buffer_formats(b);
                            let html = serialize_inline(&text_now, &formats);
                            set_raw_inner(block, &html);
                        } else {
                            set_editable_text(block, &text_now);
                        }
                    }
                }
                let lines = text_now.lines().count().max(1) as i32;
                view_ref.set_size_request(-1, (16 + lines * 20).clamp(28, 520));
                app.commit_blocks();
            });
            let app = self.clone();
            let buf = buffer.clone();
            view.connect_focus_in_event(move |_, _| {
                if let Some((start, end)) = buf.selection_bounds() {
                    app.selection.borrow_mut().replace((start.offset() as usize, end.offset() as usize));
                } else {
                    app.selection.borrow_mut().replace((0, 0));
                }
                app.active_toolbar(index);
                glib::Propagation::Proceed
            });
            let app = self.clone();
            let buf = buffer.clone();
            buf.connect_mark_set(move |b, _, mark| {
                if app.active_block.get() != index {
                    return;
                }
                if mark.name().as_deref() == Some("insert")
                    || mark.name().as_deref() == Some("selection_bound")
                {
                    if let Some((start, end)) = b.selection_bounds() {
                        app.selection
                            .borrow_mut()
                            .replace((start.offset() as usize, end.offset() as usize));
                    }
                    app.active_toolbar(index);
                }
            });
        }
        (card, Some(view), toolbar)
    }

    /// Fills a block toolbar with the selection formatting and overflow menu,
    /// matching the classic bar: B I S | Link Markieren Fußnote | … .
    fn fill_block_controls(
        &self,
        toolbar: &Box,
        index: usize,
        view: Option<&TextView>,
        doc_editable: bool,
    ) {
        if !doc_editable {
            return;
        }
        let mut buffer_opt: Option<gtk::TextBuffer> = None;
        if let Some(view) = view {
            let buffer = view.buffer().expect("buffer");
            let formats: [(&str, InlineKind, &str); 6] = [
                ("B", InlineKind::Bold, "Fett"),
                ("I", InlineKind::Italic, "Kursiv"),
                ("S", InlineKind::Strike, "Durchgestrichen"),
                ("Link", InlineKind::Link { url: String::new() }, "Link einfügen"),
                ("Markieren", InlineKind::Mark, "Text markieren"),
                ("Fußnote", InlineKind::Sup, "Fußnote als Hochzahl"),
            ];
            for (fi, (label, kind, tip)) in formats.iter().enumerate() {
                if fi == 3 {
                    let sep = Box::new(Orientation::Vertical, 0);
                    style(&sep, "pica-toolbar-sep");
                    sep.set_size_request(1, 18);
                    toolbar.pack_start(&sep, false, false, 0);
                }
                let b = btn(label, "pica-toolbar-btn");
                b.set_tooltip_text(Some(tip));
                if matches!(kind, InlineKind::Link { .. }) {
                    let app = self.clone();
                    b.connect_clicked(move |_| app.open_link_dialog(index));
                } else {
                    let app = self.clone();
                    let buf = buffer.clone();
                    let kind = kind.clone();
                    b.connect_clicked(move |_| {
                        let Some((start, end)) = buf.selection_bounds() else {
                            return;
                        };
                        let tag = ensure_tag(&buf, &kind);
                        if start.has_tag(&tag) {
                            buf.remove_tag(&tag, &start, &end);
                        } else {
                            buf.apply_tag(&tag, &start, &end);
                        }
                        app.commit_blocks();
                    });
                }
                toolbar.pack_start(&b, false, false, 0);
            }
            let sep = Box::new(Orientation::Vertical, 0);
            style(&sep, "pica-toolbar-sep");
            sep.set_size_request(1, 18);
            toolbar.pack_start(&sep, false, false, 0);
            buffer_opt = Some(buffer);
        }
        let more = btn("…", "pica-toolbar-btn");
        more.set_tooltip_text(Some("Weitere Formatierungen"));
        let pop = gtk::Popover::new(Some(&more));
        style(&pop, "pica-popover");
        let pbox = Box::new(Orientation::Vertical, 2);
        pbox.set_margin_start(6);
        pbox.set_margin_end(6);
        pbox.set_margin_top(6);
        pbox.set_margin_bottom(6);
        if let Some(buffer) = buffer_opt {
            for (label, kind) in [
                ("Hochgestellt", InlineKind::Sup),
                ("Tiefgestellt", InlineKind::Sub),
                ("Inline-Code", InlineKind::Code),
            ] {
                let ib = btn(label, "pica-toolbar-btn");
                ib.set_halign(Align::Fill);
                let app = self.clone();
                let buf = buffer.clone();
                let pop_ref = pop.clone();
                ib.connect_clicked(move |_| {
                    pop_ref.popdown();
                    let Some((start, end)) = buf.selection_bounds() else {
                        return;
                    };
                    let tag = ensure_tag(&buf, &kind);
                    if start.has_tag(&tag) {
                        buf.remove_tag(&tag, &start, &end);
                    } else {
                        buf.apply_tag(&tag, &start, &end);
                    }
                    app.commit_blocks();
                });
                pbox.pack_start(&ib, false, false, 0);
            }
            let sep2 = gtk::Separator::new(Orientation::Horizontal);
            style(&sep2, "pica-hairline");
            pbox.pack_start(&sep2, false, false, 0);
        }
        let up = btn("Block nach oben", "pica-toolbar-btn");
        up.set_halign(Align::Fill);
        let app = self.clone();
        let pop_up = pop.clone();
        up.connect_clicked(move |_| {
            pop_up.popdown();
            app.move_block(index, true);
        });
        let down = btn("Block nach unten", "pica-toolbar-btn");
        down.set_halign(Align::Fill);
        let app = self.clone();
        let pop_down = pop.clone();
        down.connect_clicked(move |_| {
            pop_down.popdown();
            app.move_block(index, false);
        });
        let del = btn("Block löschen", "pica-toolbar-btn");
        del.set_halign(Align::Fill);
        style(&del, "pica-danger");
        let app = self.clone();
        let pop_del = pop.clone();
        del.connect_clicked(move |_| {
            pop_del.popdown();
            app.delete_block(index);
        });
        pbox.pack_start(&up, false, false, 0);
        pbox.pack_start(&down, false, false, 0);
        pbox.pack_start(&del, false, false, 0);
        pop.add(&pbox);
        let pop_ref = pop.clone();
        more.connect_clicked(move |_| {
            pop_ref.popup();
        });
        toolbar.pack_start(&more, false, false, 0);
    }

    pub fn commit_blocks(&self) {
        let content = blocks::serialize_blocks(&self.blocks.borrow());
        if let Some(mut article) = self.current_article() {
            article.content = content;
            self.set_article(article);
        }
        self.touch_edit();
        self.refresh_editor_meta();
    }

    pub fn move_block(&self, index: usize, up: bool) {
        let target = if up {
            index.checked_sub(1)
        } else {
            Some(index + 1)
        };
        let Some(target) = target else { return };
        let mut blocks = self.blocks.borrow_mut();
        if target >= blocks.len() {
            return;
        }
        blocks.swap(index, target);
        drop(blocks);
        self.commit_blocks();
        self.rebuild_editor();
    }

    pub fn delete_block(&self, index: usize) {
        {
            let mut blocks = self.blocks.borrow_mut();
            if index >= blocks.len() {
                return;
            }
            blocks.remove(index);
        }
        self.commit_blocks();
        self.rebuild_editor();
    }

    pub fn insert_block(&self, kind: blocks::NewBlockKind) {
        let block = kind.create();
        let insert_at = (self.active_block.get() + 1).min(self.blocks.borrow().len());
        self.blocks.borrow_mut().insert(insert_at, block);
        self.commit_blocks();
        self.rebuild_editor();
    }

    /// Add a superscript marker at the active block's caret (for footnotes).
    pub fn insert_superscript(&self, index: usize, text: &str) {
        let view = self.views.borrow().get(index).cloned().flatten();
        if let Some(view) = view {
            let buffer = view.buffer().expect("buffer");
            let tag = ensure_tag(&buffer, &InlineKind::Sup);
            buffer.insert(&mut buffer.end_iter(), text);
            let end = buffer.end_iter();
            let chars = text.chars().count() as i32;
            let start = buffer.iter_at_offset((end.offset() - chars).max(0));
            buffer.apply_tag(&tag, &start, &end);
        }
    }
}
