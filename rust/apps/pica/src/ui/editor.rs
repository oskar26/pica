//! Block editor: one glass card per block, inserter popover, locked boxes.

use super::*;
use crate::blocks::{
    self, editable, editable_text, kind_label, Block, NewBlockKind, INSERTER_KINDS,
};

impl App {
    pub fn commit_block_edits(&self) {
        let content = blocks::serialize_blocks(&self.blocks.borrow());
        if let Some(record) = self.current.borrow_mut().as_mut() {
            record.article.content = content;
        }
        self.touch_edit();
    }

    pub fn rebuild_blocks(&self) {
        for child in self.blocks_box.children() {
            self.blocks_box.remove(&child);
        }
        let snapshot = self.blocks.borrow().clone();
        for (index, block) in snapshot.iter().enumerate() {
            if block.is_free() && block.inner_html.trim().is_empty() {
                continue;
            }
            let card = self.build_block_card(index, block);
            self.blocks_box.pack_start(&card, false, false, 0);
        }
        let inserter = self.build_inserter();
        let row = Box::new(Orientation::Horizontal, 8);
        row.set_margin_top(4);
        row.pack_start(&inserter, false, false, 0);
        self.blocks_box.pack_start(&row, false, false, 0);
        self.blocks_box.show_all();
    }

    fn icon_button(&self, label: &str, tooltip: &str) -> Button {
        let button = Button::with_label(label);
        button.set_focus_on_click(false);
        button.set_tooltip_text(Some(tooltip));
        style(&button, "pica-icon-btn");
        button
    }

    fn build_block_card(&self, index: usize, block: &Block) -> Box {
        let card = Box::new(Orientation::Vertical, 4);
        style(&card, "pica-block-card");
        if block.dirty {
            card.style_context().add_class("dirty");
        }
        let editable_block = editable(block);
        if !editable_block {
            card.style_context().add_class("locked");
        }

        let header = Box::new(Orientation::Horizontal, 4);
        let mut kind = kind_label(&block.name, english()).to_string();
        if block.name == "core/heading" {
            let level = block.attr_i64("level").unwrap_or(2).clamp(1, 6);
            kind = format!("{kind} H{level}");
        }
        if block.name == "core/list" && block.attr_bool("ordered").unwrap_or(false) {
            kind.push_str(" · 1.");
        }
        let kind_lbl = Label::new(Some(&kind));
        kind_lbl.set_xalign(0.0);
        style(&kind_lbl, "pica-block-kind");
        header.pack_start(&kind_lbl, false, false, 0);
        header.pack_start(&Box::new(Orientation::Horizontal, 0), true, true, 0);

        if !editable_block {
            let locked = Label::new(Some(&tr("Gesperrt", "Locked")));
            style(&locked, "pica-card-meta");
            header.pack_end(&locked, false, false, 0);
        } else {
            if block.name == "core/heading" {
                let level = block.attr_i64("level").unwrap_or(2).clamp(1, 6);
                let button = self.icon_button(
                    &format!("H{level}"),
                    &tr("Überschriftstufe wechseln", "Change heading level"),
                );
                let app = self.clone();
                button.connect_clicked(move |_| {
                    let next = {
                        let blocks = app.blocks.borrow();
                        let current = blocks
                            .get(index)
                            .and_then(|b| b.attr_i64("level"))
                            .unwrap_or(2);
                        match current {
                            2 => 3,
                            3 => 4,
                            _ => 2,
                        }
                    };
                    {
                        let mut blocks = app.blocks.borrow_mut();
                        if let Some(b) = blocks.get_mut(index) {
                            blocks::set_heading_level(b, next);
                        }
                    }
                    app.commit_block_edits();
                    app.rebuild_blocks();
                });
                header.pack_end(&button, false, false, 0);
            }
            if block.name == "core/list" {
                let ordered = block.attr_bool("ordered").unwrap_or(false);
                let button = self.icon_button(
                    if ordered { "1." } else { "•" },
                    &tr("Listentyp wechseln", "Toggle list type"),
                );
                let app = self.clone();
                button.connect_clicked(move |_| {
                    {
                        let mut blocks = app.blocks.borrow_mut();
                        if let Some(b) = blocks.get_mut(index) {
                            blocks::toggle_list_ordered(b);
                        }
                    }
                    app.commit_block_edits();
                    app.rebuild_blocks();
                });
                header.pack_end(&button, false, false, 0);
            }
            let up = self.icon_button("↑", &tr("Nach oben", "Move up"));
            let app = self.clone();
            up.connect_clicked(move |_| app.move_block(index, true));
            header.pack_end(&up, false, false, 0);

            let down = self.icon_button("↓", &tr("Nach unten", "Move down"));
            let app = self.clone();
            down.connect_clicked(move |_| app.move_block(index, false));
            header.pack_end(&down, false, false, 0);

            let delete = self.icon_button("×", &tr("Block löschen", "Delete block"));
            let app = self.clone();
            delete.connect_clicked(move |_| app.delete_block(index));
            header.pack_end(&delete, false, false, 0);
        }
        card.pack_start(&header, false, false, 0);

        if !editable_block {
            let preview = blocks::plain_text(&block.inner_html.replace("><", "> <"));
            let preview = preview.split_whitespace().collect::<Vec<_>>().join(" ");
            let text = if preview.is_empty() {
                tr(
                    "Wird unverändert zurückgeschrieben.",
                    "Written back unchanged.",
                )
            } else {
                let mut text: String = preview.chars().take(180).collect();
                if preview.chars().count() > 180 {
                    text.push('…');
                }
                text
            };
            let source = Label::new(Some(&text));
            source.set_xalign(0.0);
            source.set_line_wrap(true);
            source.set_selectable(true);
            style(&source, "pica-block-source");
            card.pack_start(&source, false, false, 0);
            return card;
        }

        match block.name.as_str() {
            "core/separator" => {
                let line = Label::new(Some("———————"));
                line.set_xalign(0.0);
                style(&line, "pica-block-source");
                card.pack_start(&line, false, false, 0);
            }
            "core/spacer" => {
                let height = block.attr_str("height").unwrap_or("100px");
                let label = Label::new(Some(&format!("Abstand {height}")));
                label.set_xalign(0.0);
                style(&label, "pica-block-source");
                card.pack_start(&label, false, false, 0);
            }
            _ => {
                let text = editable_text(block);
                let view = text_view(&text, "pica-block-text");
                fit_view(&view, &text);
                if let Some(buffer) = view.buffer() {
                    let app = self.clone();
                    let card_ref = card.clone();
                    let view_ref = view.clone();
                    buffer.connect_changed(move |buffer| {
                        if app.suppress.get() {
                            return;
                        }
                        let (start, end) = buffer.bounds();
                        let text = buffer
                            .text(&start, &end, true)
                            .map(|g| g.to_string())
                            .unwrap_or_default();
                        {
                            let mut blocks = app.blocks.borrow_mut();
                            if let Some(b) = blocks.get_mut(index) {
                                blocks::set_editable_text(b, &text);
                            }
                        }
                        card_ref.style_context().add_class("dirty");
                        fit_view(&view_ref, &text);
                        app.commit_block_edits();
                    });
                }
                card.pack_start(&view, false, false, 0);
            }
        }
        card
    }

    fn move_block(&self, index: usize, up: bool) {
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
        if !editable(&blocks[index]) || !editable(&blocks[target]) {
            drop(blocks);
            self.set_status(&tr(
                "Gesperrte Blöcke werden nicht verschoben",
                "Locked blocks are not moved",
            ));
            return;
        }
        blocks.swap(index, target);
        drop(blocks);
        self.commit_block_edits();
        self.rebuild_blocks();
    }

    fn delete_block(&self, index: usize) {
        {
            let mut blocks = self.blocks.borrow_mut();
            if index >= blocks.len() || !editable(&blocks[index]) {
                return;
            }
            blocks.remove(index);
        }
        self.commit_block_edits();
        self.rebuild_blocks();
    }

    pub fn append_block(&self, kind: NewBlockKind) {
        let block = kind.create();
        self.blocks.borrow_mut().push(block);
        self.commit_block_edits();
        self.rebuild_blocks();
    }

    fn build_inserter(&self) -> gtk::MenuButton {
        let menu_button = gtk::MenuButton::new();
        menu_button.set_label(&tr("+ Block", "+ Block"));
        menu_button.set_focus_on_click(false);
        style(&menu_button, "pica-action-btn");
        let popover = gtk::Popover::new(Some(&menu_button));
        let list = Box::new(Orientation::Vertical, 4);
        list.set_margin_start(8);
        list.set_margin_end(8);
        list.set_margin_top(8);
        list.set_margin_bottom(8);
        for kind in INSERTER_KINDS {
            let button = Button::with_label(kind.label(english()));
            button.set_relief(gtk::ReliefStyle::None);
            button.set_focus_on_click(false);
            style(&button, "pica-action-btn");
            let app = self.clone();
            let popover_ref = popover.clone();
            let kind = *kind;
            button.connect_clicked(move |_| {
                popover_ref.popdown();
                app.append_block(kind);
            });
            list.pack_start(&button, false, false, 0);
        }
        popover.add(&list);
        menu_button.set_popover(Some(&popover));
        menu_button
    }
}
