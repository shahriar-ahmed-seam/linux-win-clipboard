use crate::clipboard_io;
use crate::daemon_client::DaemonClient;
use crate::icons::{make_icon, FluentIcon};
use crate::theme::ResolvedTheme;
use gtk::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use winclip_core::model::parse_hex_color;
use winclip_core::{ClipboardItem, ContentKind, Settings};

pub struct ClipboardView {
    pub root: gtk::Box,
    header_bar: gtk::Box,
    clear_btn: gtk::Button,
    search_revealer: gtk::Revealer,
    pub search_entry: gtk::Entry,
    stack: gtk::Stack,
    cards_box: gtk::Box,
    scrolled: gtk::ScrolledWindow,
    items: Rc<RefCell<Vec<ClipboardItem>>>,
    selected_idx: Rc<Cell<usize>>,
    card_widgets: Rc<RefCell<Vec<gtk::EventBox>>>,
    daemon: DaemonClient,
    theme: Rc<RefCell<ResolvedTheme>>,
    popover_open: Rc<Cell<bool>>,
    on_hide_and_paste: Rc<dyn Fn()>,
    on_settings_changed: Rc<dyn Fn()>,
}

impl ClipboardView {
    pub fn new(
        daemon: DaemonClient,
        theme: Rc<RefCell<ResolvedTheme>>,
        popover_open: Rc<Cell<bool>>,
        on_hide_and_paste: Rc<dyn Fn()>,
        on_settings_changed: Rc<dyn Fn()>,
    ) -> Rc<Self> {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        root.set_vexpand(true);
        root.set_hexpand(true);

        // Header bar: "Clipboard" on left, "Clear all" on right (exact Windows 11)
        let header_bar = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        header_bar.style_context().add_class("win11-header-bar");

        let title = gtk::Label::new(Some("Clipboard"));
        title.style_context().add_class("win11-header-title");
        title.set_halign(gtk::Align::Start);
        title.set_valign(gtk::Align::Center);
        header_bar.pack_start(&title, false, false, 0);

        let clear_btn = gtk::Button::with_label("Clear all");
        clear_btn.style_context().add_class("win11-clear-btn");
        clear_btn.set_valign(gtk::Align::Center);
        clear_btn.set_tooltip_text(Some("Clear all unpinned items (pinned items stay)"));
        header_bar.pack_end(&clear_btn, false, false, 0);

        root.pack_start(&header_bar, false, false, 0);

        // Slim revealable search bar (hidden at rest so UI matches Windows 11 pixel-for-pixel;
        // slides open automatically when typing or pressing Ctrl+F / '/')
        let search_revealer = gtk::Revealer::new();
        search_revealer.set_transition_type(gtk::RevealerTransitionType::SlideDown);
        search_revealer.set_transition_duration(110);
        search_revealer.set_reveal_child(false);

        let search_wrap = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        search_wrap.style_context().add_class("win11-search-box");
        let search_entry = gtk::Entry::new();
        search_entry.style_context().add_class("win11-search-entry");
        search_entry.set_placeholder_text(Some("Search clipboard history..."));
        search_entry.set_hexpand(true);
        search_wrap.pack_start(&search_entry, true, true, 0);
        search_revealer.add(&search_wrap);
        root.pack_start(&search_revealer, false, false, 0);

        // Content stack: "list" | "empty" | "off"
        let stack = gtk::Stack::new();
        stack.set_vexpand(true);
        stack.set_hexpand(true);
        stack.set_transition_type(gtk::StackTransitionType::Crossfade);
        stack.set_transition_duration(90);

        // 1. Scrollable list of Windows 11 cards
        let scrolled = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
        scrolled.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        scrolled.set_overlay_scrolling(true);
        scrolled.set_vexpand(true);

        let cards_box = gtk::Box::new(gtk::Orientation::Vertical, 6);
        cards_box.set_margin_start(12);
        cards_box.set_margin_end(12);
        cards_box.set_margin_top(0);
        cards_box.set_margin_bottom(12);
        scrolled.add(&cards_box);
        stack.add_named(&scrolled, "list");

        // 2. Empty state (Windows 11 exact copy)
        let empty_box = gtk::Box::new(gtk::Orientation::Vertical, 8);
        empty_box.set_valign(gtk::Align::Center);
        empty_box.set_halign(gtk::Align::Center);
        empty_box.set_margin_start(28);
        empty_box.set_margin_end(28);
        let empty_icon = make_icon(FluentIcon::SmilingClipboard, 64, 72, theme.clone());
        empty_icon.set_halign(gtk::Align::Center);
        let empty_title = gtk::Label::new(Some("Nothing here"));
        empty_title.style_context().add_class("win11-empty-title");
        let empty_desc = gtk::Label::new(Some(
            "You'll see your clipboard history here once you've copied something.",
        ));
        empty_desc.style_context().add_class("win11-empty-desc");
        empty_desc.set_line_wrap(true);
        empty_desc.set_justify(gtk::Justification::Center);
        empty_desc.set_max_width_chars(34);
        empty_box.pack_start(&empty_icon, false, false, 4);
        empty_box.pack_start(&empty_title, false, false, 2);
        empty_box.pack_start(&empty_desc, false, false, 0);
        stack.add_named(&empty_box, "empty");

        // 3. History Off state (exact Screenshot 3: "Can't show history" + "Turn on" button!)
        let off_box = gtk::Box::new(gtk::Orientation::Vertical, 10);
        off_box.set_valign(gtk::Align::Center);
        off_box.set_halign(gtk::Align::Center);
        off_box.set_margin_start(28);
        off_box.set_margin_end(28);

        let off_icon = make_icon(FluentIcon::SmilingClipboard, 72, 82, theme.clone());
        off_icon.set_halign(gtk::Align::Center);

        let off_title = gtk::Label::new(Some("Can't show history"));
        off_title.style_context().add_class("win11-empty-title");

        let off_desc = gtk::Label::new(Some(
            "See all your copied items in one place!\nTurn on clipboard history now.",
        ));
        off_desc.style_context().add_class("win11-empty-desc");
        off_desc.set_line_wrap(true);
        off_desc.set_justify(gtk::Justification::Center);

        let turn_on_btn = gtk::Button::with_label("Turn on");
        turn_on_btn.style_context().add_class("win11-primary-btn");
        turn_on_btn.set_halign(gtk::Align::Center);
        turn_on_btn.set_margin_top(6);

        off_box.pack_start(&off_icon, false, false, 4);
        off_box.pack_start(&off_title, false, false, 0);
        off_box.pack_start(&off_desc, false, false, 0);
        off_box.pack_start(&turn_on_btn, false, false, 4);
        stack.add_named(&off_box, "off");

        root.pack_start(&stack, true, true, 0);

        let view = Rc::new(Self {
            root,
            header_bar,
            clear_btn,
            search_revealer,
            search_entry,
            stack,
            cards_box,
            scrolled,
            items: Rc::new(RefCell::new(Vec::new())),
            selected_idx: Rc::new(Cell::new(0)),
            card_widgets: Rc::new(RefCell::new(Vec::new())),
            daemon,
            theme,
            popover_open,
            on_hide_and_paste,
            on_settings_changed,
        });

        // Wire Clear all button (clears unpinned items, preserves pinned)
        {
            let v = Rc::downgrade(&view);
            view.clear_btn.connect_clicked(move |_| {
                if let Some(v) = v.upgrade() {
                    let _ = v.daemon.clear_unpinned();
                    v.refresh();
                }
            });
        }

        // Wire "Turn on" button in Off state (Screenshot 3)
        {
            let v = Rc::downgrade(&view);
            turn_on_btn.connect_clicked(move |_| {
                if let Some(v) = v.upgrade() {
                    let _ = v.daemon.set_history_enabled(true);
                    (v.on_settings_changed)();
                    v.refresh();
                }
            });
        }

        // Wire live search entry
        {
            let v = Rc::downgrade(&view);
            view.search_entry.connect_changed(move |_| {
                if let Some(v) = v.upgrade() {
                    v.selected_idx.set(0);
                    v.refresh();
                }
            });
        }

        view
    }

    pub fn open_search_with(&self, initial_char: Option<char>) {
        self.search_revealer.set_reveal_child(true);
        if let Some(ch) = initial_char {
            let mut cur = self.search_entry.text().to_string();
            cur.push(ch);
            self.search_entry.set_text(&cur);
            self.search_entry.set_position(-1);
        }
        self.search_entry.grab_focus();
    }

    pub fn close_search_if_open(&self) -> bool {
        if self.search_revealer.reveals_child() {
            self.search_entry.set_text("");
            self.search_revealer.set_reveal_child(false);
            true
        } else {
            false
        }
    }

    pub fn move_selection(&self, delta: isize) {
        let len = self.items.borrow().len();
        if len == 0 {
            return;
        }
        let cur = self.selected_idx.get() as isize;
        let next = (cur + delta).clamp(0, (len - 1) as isize) as usize;
        self.selected_idx.set(next);
        self.update_selection_visuals();
        self.scroll_selected_into_view();
    }

    pub fn paste_selected(&self, plain_only: bool) {
        let idx = self.selected_idx.get();
        let item = self.items.borrow().get(idx).cloned();
        if let Some(item) = item {
            self.activate_item(&item, plain_only, true);
        }
    }

    pub fn toggle_pin_selected(self: &Rc<Self>) {
        let idx = self.selected_idx.get();
        let id = self.items.borrow().get(idx).map(|i| i.id);
        if let Some(id) = id {
            let _ = self.daemon.toggle_pin(id);
            self.refresh();
        }
    }

    pub fn delete_selected(self: &Rc<Self>) {
        let idx = self.selected_idx.get();
        let id = self.items.borrow().get(idx).map(|i| i.id);
        if let Some(id) = id {
            let _ = self.daemon.delete_item(id);
            self.refresh();
        }
    }

    fn activate_item(&self, item: &ClipboardItem, plain_only: bool, allow_auto_paste: bool) {
        let settings: Settings = self.daemon.get_settings();
        clipboard_io::write_item_to_clipboard(item, plain_only, &self.daemon);
        if settings.move_pasted_to_top {
            self.daemon.touch_item(item.id);
        }
        (self.on_hide_and_paste)();
        if allow_auto_paste && settings.auto_paste {
            self.daemon.trigger_paste_async();
        }
    }

    pub fn refresh(self: &Rc<Self>) {
        let settings = self.daemon.get_settings();
        if !settings.history_enabled {
            self.header_bar.set_visible(false);
            self.search_revealer.set_reveal_child(false);
            self.stack.set_visible_child_name("off");
            self.root.show_all();
            self.header_bar.set_visible(false);
            return;
        }

        self.header_bar.set_visible(true);
        let query = self.search_entry.text().to_string();
        let items = self.daemon.list_items(&query, 100, 0).unwrap_or_default();

        let has_unpinned = items.iter().any(|i| !i.pinned);
        self.clear_btn.set_sensitive(has_unpinned);

        if items.is_empty() {
            *self.items.borrow_mut() = Vec::new();
            self.card_widgets.borrow_mut().clear();
            self.stack.set_visible_child_name("empty");
            self.root.show_all();
            return;
        }

        let prev_sel = self.selected_idx.get();
        let clamped_sel = prev_sel.min(items.len().saturating_sub(1));
        self.selected_idx.set(clamped_sel);

        // Clear existing card children
        for child in self.cards_box.children() {
            self.cards_box.remove(&child);
        }
        self.card_widgets.borrow_mut().clear();

        for (idx, item) in items.iter().enumerate() {
            let card = self.build_card(idx, item);
            self.cards_box.pack_start(&card, false, false, 0);
            self.card_widgets.borrow_mut().push(card);
        }

        *self.items.borrow_mut() = items;
        self.stack.set_visible_child_name("list");
        self.root.show_all();
        self.update_selection_visuals();
    }

    fn build_card(self: &Rc<Self>, idx: usize, item: &ClipboardItem) -> gtk::EventBox {
        let card_eb = gtk::EventBox::new();
        card_eb.set_visible_window(false);
        card_eb.set_above_child(false);
        card_eb.add_events(
            gdk::EventMask::ENTER_NOTIFY_MASK
                | gdk::EventMask::LEAVE_NOTIFY_MASK
                | gdk::EventMask::BUTTON_PRESS_MASK
                | gdk::EventMask::BUTTON_RELEASE_MASK,
        );

        let card_box = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        card_box.style_context().add_class("win11-card");
        if item.kind == ContentKind::Image {
            card_box.style_context().add_class("image-card");
        }
        card_box.set_hexpand(true);

        // Left content area
        let content_box = gtk::Box::new(gtk::Orientation::Vertical, 4);
        content_box.set_hexpand(true);
        content_box.set_valign(gtk::Align::Start);

        match item.kind {
            ContentKind::Image => {
                let thumb_loaded = item
                    .thumb_path
                    .as_deref()
                    .or(item.blob_path.as_deref())
                    .and_then(|p| gdk_pixbuf::Pixbuf::from_file_at_scale(p, 268, 96, true).ok());

                if let Some(pixbuf) = thumb_loaded {
                    let tw = pixbuf.width();
                    let th = pixbuf.height();
                    let area = gtk::DrawingArea::new();
                    area.set_size_request(tw, th);
                    area.set_halign(gtk::Align::Start);
                    area.set_valign(gtk::Align::Center);
                    let theme_c = self.theme.clone();
                    area.connect_draw(move |_, cr| {
                        let w = tw as f64;
                        let h = th as f64;
                        let r = 4.0;
                        let pi = std::f64::consts::PI;
                        cr.new_sub_path();
                        cr.arc(w - r, r, r, -pi / 2.0, 0.0);
                        cr.arc(w - r, h - r, r, 0.0, pi / 2.0);
                        cr.arc(r, h - r, r, pi / 2.0, pi);
                        cr.arc(r, r, r, pi, 3.0 * pi / 2.0);
                        cr.close_path();

                        cr.save().ok();
                        cr.clip();
                        gdk::prelude::GdkContextExt::set_source_pixbuf(cr, &pixbuf, 0.0, 0.0);
                        let _ = cr.paint();
                        cr.restore().ok();

                        let is_dark = theme_c.borrow().is_dark;
                        if is_dark {
                            cr.set_source_rgba(1.0, 1.0, 1.0, 0.14);
                        } else {
                            cr.set_source_rgba(0.0, 0.0, 0.0, 0.12);
                        }
                        cr.set_line_width(1.0);
                        cr.new_sub_path();
                        cr.arc(w - r, r, r, -pi / 2.0, 0.0);
                        cr.arc(w - r, h - r, r, 0.0, pi / 2.0);
                        cr.arc(r, h - r, r, pi / 2.0, pi);
                        cr.arc(r, r, r, pi, 3.0 * pi / 2.0);
                        cr.close_path();
                        let _ = cr.stroke();
                        glib::Propagation::Proceed
                    });
                    content_box.pack_start(&area, false, false, 0);
                } else {
                    let lbl = gtk::Label::new(Some(&item.preview_text));
                    lbl.style_context().add_class("win11-card-text");
                    lbl.set_halign(gtk::Align::Start);
                    content_box.pack_start(&lbl, false, false, 0);
                }
            }
            ContentKind::Color => {
                let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
                row.set_valign(gtk::Align::Center);
                if let Some((r, g, b)) = item
                    .text_content
                    .as_deref()
                    .and_then(parse_hex_color)
                {
                    let swatch = gtk::DrawingArea::new();
                    swatch.set_size_request(18, 18);
                    swatch.connect_draw(move |_, cr| {
                        cr.set_source_rgb(r, g, b);
                        cr.rectangle(1.0, 1.0, 16.0, 16.0);
                        let _ = cr.fill();
                        cr.set_source_rgba(0.5, 0.5, 0.5, 0.45);
                        cr.set_line_width(1.0);
                        cr.rectangle(0.5, 0.5, 17.0, 17.0);
                        let _ = cr.stroke();
                        glib::Propagation::Proceed
                    });
                    row.pack_start(&swatch, false, false, 0);
                }
                let lbl = gtk::Label::new(Some(&item.preview_text));
                lbl.style_context().add_class("win11-card-text");
                lbl.set_halign(gtk::Align::Start);
                row.pack_start(&lbl, false, false, 0);
                content_box.pack_start(&row, false, false, 2);
            }
            ContentKind::Files => {
                let row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
                let fi = make_icon(FluentIcon::FileItem, 18, 18, self.theme.clone());
                row.pack_start(&fi, false, false, 0);
                let lbl = gtk::Label::new(Some(&item.preview_text));
                lbl.style_context().add_class("win11-card-text");
                lbl.set_halign(gtk::Align::Start);
                lbl.set_xalign(0.0);
                lbl.set_line_wrap(true);
                lbl.set_line_wrap_mode(pango::WrapMode::WordChar);
                lbl.set_lines(3);
                lbl.set_ellipsize(pango::EllipsizeMode::End);
                row.pack_start(&lbl, true, true, 0);
                content_box.pack_start(&row, false, false, 0);
            }
            ContentKind::Text | ContentKind::RichText => {
                // Clean multi-line preview (up to 3 lines, wrapping URLs cleanly like Screenshots 2 & 4)
                let display_text = item.preview_text.replace('\r', "");
                let lbl = gtk::Label::new(Some(&display_text));
                lbl.style_context().add_class("win11-card-text");
                lbl.set_halign(gtk::Align::Start);
                lbl.set_xalign(0.0);
                lbl.set_yalign(0.0);
                lbl.set_line_wrap(true);
                lbl.set_line_wrap_mode(pango::WrapMode::WordChar);
                lbl.set_lines(3);
                lbl.set_ellipsize(pango::EllipsizeMode::End);
                lbl.set_max_width_chars(34);
                content_box.pack_start(&lbl, false, false, 0);
            }
        }

        card_box.pack_start(&content_box, true, true, 0);

        // Right action column (top: `...`, bottom: pushpin — EXACT Windows 11 layout!)
        let actions_col = gtk::Box::new(gtk::Orientation::Vertical, 0);
        actions_col.set_size_request(32, -1);
        actions_col.set_valign(gtk::Align::Fill);

        // Top-right: `...` More options button
        let more_btn = gtk::Button::new();
        more_btn.style_context().add_class("win11-card-action");
        more_btn.set_tooltip_text(Some("See more"));
        more_btn.set_focus_on_click(false);
        more_btn.add(&make_icon(FluentIcon::MoreDots, 16, 16, self.theme.clone()));
        actions_col.pack_start(&more_btn, false, false, 0);

        // Spacer pushes pin to exact bottom-right corner
        let spacer = gtk::Box::new(gtk::Orientation::Vertical, 0);
        spacer.set_vexpand(true);
        actions_col.pack_start(&spacer, true, true, 0);

        // Bottom-right: Pushpin icon button (outline vs solid filled!)
        let pin_btn = gtk::Button::new();
        pin_btn.style_context().add_class("win11-card-action");
        pin_btn.set_tooltip_text(Some(if item.pinned { "Unpin item" } else { "Pin item" }));
        pin_btn.set_focus_on_click(false);
        let pin_icon_kind = if item.pinned {
            FluentIcon::PinFilled
        } else {
            FluentIcon::PinOutline
        };
        pin_btn.add(&make_icon(pin_icon_kind, 16, 16, self.theme.clone()));
        actions_col.pack_end(&pin_btn, false, false, 0);

        card_box.pack_end(&actions_col, false, false, 0);
        card_eb.add(&card_box);

        // Click on card -> paste item (Shift+Click = Paste as plain text, exact Windows 11!)
        {
            let v = Rc::downgrade(self);
            let item_clone = item.clone();
            card_eb.connect_button_release_event(move |_, ev| {
                if ev.button() == 1 {
                    let shift = ev.state().contains(gdk::ModifierType::SHIFT_MASK);
                    if let Some(v) = v.upgrade() {
                        v.selected_idx.set(idx);
                        v.update_selection_visuals();
                        v.activate_item(&item_clone, shift, true);
                    }
                    return glib::Propagation::Stop;
                }
                glib::Propagation::Proceed
            });
        }

        // Hover highlights card cleanly
        {
            let v = Rc::downgrade(self);
            card_eb.connect_enter_notify_event(move |_, _| {
                if let Some(v) = v.upgrade() {
                    if !v.popover_open.get() {
                        v.selected_idx.set(idx);
                        v.update_selection_visuals();
                    }
                }
                glib::Propagation::Proceed
            });
        }

        // Pin button click
        {
            let v = Rc::downgrade(self);
            let item_id = item.id;
            pin_btn.connect_clicked(move |_| {
                if let Some(v) = v.upgrade() {
                    let _ = v.daemon.toggle_pin(item_id);
                    v.refresh();
                }
            });
        }

        // `...` More options popover (exact Windows 11 options!)
        {
            let v = Rc::downgrade(self);
            let item_clone = item.clone();
            let theme_rc = self.theme.clone();
            let pop_flag = self.popover_open.clone();
            more_btn.connect_clicked(move |btn| {
                let Some(v) = v.upgrade() else { return };
                let pop = gtk::Popover::new(Some(btn));
                pop.style_context().add_class("win11-popover");
                pop.set_position(gtk::PositionType::Bottom);

                let menu_box = gtk::Box::new(gtk::Orientation::Vertical, 2);
                menu_box.set_size_request(156, -1);

                // 1. Paste as text (for Text / RichText / Color / Files)
                if item_clone.kind != ContentKind::Image {
                    let btn_plain = make_menu_row(
                        FluentIcon::PasteAsText,
                        "Paste as text",
                        theme_rc.clone(),
                        false,
                    );
                    let v2 = Rc::downgrade(&v);
                    let ic = item_clone.clone();
                    let pop_w = pop.downgrade();
                    btn_plain.connect_clicked(move |_| {
                        if let Some(p) = pop_w.upgrade() {
                            p.popdown();
                        }
                        let v3 = v2.clone();
                        let ic3 = ic.clone();
                        glib::idle_add_local_once(move || {
                            if let Some(v) = v3.upgrade() {
                                v.activate_item(&ic3, true, true);
                            }
                        });
                    });
                    menu_box.pack_start(&btn_plain, false, false, 0);
                }

                // 2. Copy only (no auto-paste)
                {
                    let btn_copy =
                        make_menu_row(FluentIcon::Copy, "Copy", theme_rc.clone(), false);
                    let v2 = Rc::downgrade(&v);
                    let ic = item_clone.clone();
                    let pop_w = pop.downgrade();
                    btn_copy.connect_clicked(move |_| {
                        if let Some(p) = pop_w.upgrade() {
                            p.popdown();
                        }
                        let v3 = v2.clone();
                        let ic3 = ic.clone();
                        glib::idle_add_local_once(move || {
                            if let Some(v) = v3.upgrade() {
                                v.activate_item(&ic3, false, false);
                            }
                        });
                    });
                    menu_box.pack_start(&btn_copy, false, false, 0);
                }

                // 3. Pin / Unpin
                {
                    let label = if item_clone.pinned { "Unpin" } else { "Pin" };
                    let icon = if item_clone.pinned {
                        FluentIcon::PinFilled
                    } else {
                        FluentIcon::PinOutline
                    };
                    let btn_pin = make_menu_row(icon, label, theme_rc.clone(), false);
                    let v2 = Rc::downgrade(&v);
                    let item_id = item_clone.id;
                    let pop_w = pop.downgrade();
                    btn_pin.connect_clicked(move |_| {
                        if let Some(p) = pop_w.upgrade() {
                            p.popdown();
                        }
                        if let Some(v) = v2.upgrade() {
                            let _ = v.daemon.toggle_pin(item_id);
                            v.refresh();
                        }
                    });
                    menu_box.pack_start(&btn_pin, false, false, 0);
                }

                // 4. Delete
                {
                    let btn_del =
                        make_menu_row(FluentIcon::Trash, "Delete", theme_rc.clone(), true);
                    let v2 = Rc::downgrade(&v);
                    let item_id = item_clone.id;
                    let pop_w = pop.downgrade();
                    btn_del.connect_clicked(move |_| {
                        if let Some(p) = pop_w.upgrade() {
                            p.popdown();
                        }
                        if let Some(v) = v2.upgrade() {
                            let _ = v.daemon.delete_item(item_id);
                            v.refresh();
                        }
                    });
                    menu_box.pack_start(&btn_del, false, false, 0);
                }

                pop.add(&menu_box);
                pop_flag.set(true);
                let pf = pop_flag.clone();
                pop.connect_closed(move |_| {
                    pf.set(false);
                });
                pop.show_all();
                pop.popup();
            });
        }

        card_eb
    }

    fn update_selection_visuals(&self) {
        let sel = self.selected_idx.get();
        let cards = self.card_widgets.borrow();
        for (i, eb) in cards.iter().enumerate() {
            if let Some(child) = eb.child() {
                let ctx = child.style_context();
                if i == sel {
                    ctx.add_class("selected");
                } else {
                    ctx.remove_class("selected");
                }
            }
        }
    }

    fn scroll_selected_into_view(&self) {
        let sel = self.selected_idx.get();
        let cards = self.card_widgets.borrow();
        let Some(card) = cards.get(sel) else { return };
        let alloc = card.allocation();
        let adj = self.scrolled.vadjustment();
        let top = alloc.y() as f64;
        let bottom = top + alloc.height() as f64;
        let view_top = adj.value();
        let view_bottom = view_top + adj.page_size();
        if top < view_top {
            adj.set_value((top - 8.0).max(0.0));
        } else if bottom > view_bottom {
            adj.set_value((bottom - adj.page_size() + 8.0).max(0.0));
        }
    }
}

fn make_menu_row(
    icon: FluentIcon,
    label: &str,
    theme: Rc<RefCell<ResolvedTheme>>,
    destructive: bool,
) -> gtk::Button {
    let btn = gtk::Button::new();
    btn.style_context().add_class("win11-menu-item");
    if destructive {
        btn.style_context().add_class("destructive");
    }
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    row.pack_start(&make_icon(icon, 16, 16, theme), false, false, 0);
    let lbl = gtk::Label::new(Some(label));
    lbl.set_halign(gtk::Align::Start);
    row.pack_start(&lbl, true, true, 0);
    btn.add(&row);
    btn
}
