use crate::clipboard_io;
use crate::daemon_client::DaemonClient;
use gtk::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use winclip_core::data::symbols::{list_symbols, SymbolCategory};
use winclip_core::RecentKind;

pub struct SymbolsView {
    pub root: gtk::Box,
    pub search_entry: gtk::Entry,
    flow: gtk::FlowBox,
    cat_buttons: Rc<RefCell<Vec<(SymbolCategory, gtk::Button)>>>,
    active_cat: Rc<Cell<SymbolCategory>>,
    daemon: DaemonClient,
    on_hide_and_paste: Rc<dyn Fn()>,
}

impl SymbolsView {
    pub fn new(daemon: DaemonClient, on_hide_and_paste: Rc<dyn Fn()>) -> Rc<Self> {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        root.set_vexpand(true);
        root.set_hexpand(true);

        let top_row = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        top_row.style_context().add_class("win11-search-box");
        let search_entry = gtk::Entry::new();
        search_entry.style_context().add_class("win11-search-entry");
        search_entry.set_placeholder_text(Some("Search symbols..."));
        search_entry.set_hexpand(true);
        top_row.pack_start(&search_entry, true, true, 0);
        root.pack_start(&top_row, false, false, 4);

        let scrolled = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
        scrolled.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        scrolled.set_overlay_scrolling(true);
        scrolled.set_vexpand(true);

        let flow = gtk::FlowBox::new();
        flow.set_selection_mode(gtk::SelectionMode::None);
        flow.set_max_children_per_line(8);
        flow.set_min_children_per_line(8);
        flow.set_homogeneous(true);
        flow.set_row_spacing(4);
        flow.set_column_spacing(4);
        flow.set_margin_start(12);
        flow.set_margin_end(12);
        flow.set_margin_bottom(8);
        scrolled.add(&flow);
        root.pack_start(&scrolled, true, true, 0);

        let cat_bar = gtk::Box::new(gtk::Orientation::Horizontal, 2);
        cat_bar.style_context().add_class("win11-cat-bar");
        cat_bar.set_homogeneous(true);

        let cat_buttons = Rc::new(RefCell::new(Vec::new()));
        let active_cat = Rc::new(Cell::new(SymbolCategory::GeneralPunctuation));

        for &(cat, label, tooltip) in SymbolCategory::TABS {
            let btn = gtk::Button::with_label(label);
            btn.style_context().add_class("win11-cat-btn");
            btn.set_tooltip_text(Some(tooltip));
            cat_bar.pack_start(&btn, true, true, 0);
            cat_buttons.borrow_mut().push((cat, btn));
        }
        root.pack_end(&cat_bar, false, false, 0);

        let view = Rc::new(Self {
            root,
            search_entry,
            flow,
            cat_buttons,
            active_cat,
            daemon,
            on_hide_and_paste,
        });

        for (cat, btn) in view.cat_buttons.borrow().iter() {
            let v = Rc::downgrade(&view);
            let cat = *cat;
            btn.connect_clicked(move |_| {
                if let Some(v) = v.upgrade() {
                    v.active_cat.set(cat);
                    v.search_entry.set_text("");
                    v.refresh();
                }
            });
        }

        {
            let v = Rc::downgrade(&view);
            view.search_entry.connect_changed(move |_| {
                if let Some(v) = v.upgrade() {
                    v.refresh();
                }
            });
        }

        view
    }

    pub fn refresh(self: &Rc<Self>) {
        let query = self.search_entry.text().to_string();
        let cat = self.active_cat.get();

        for (c, btn) in self.cat_buttons.borrow().iter() {
            let ctx = btn.style_context();
            if query.trim().is_empty() && *c == cat {
                ctx.add_class("active");
            } else {
                ctx.remove_class("active");
            }
        }

        for child in self.flow.children() {
            self.flow.remove(&child);
        }

        for entry in list_symbols(Some(cat), &query) {
            let btn = gtk::Button::with_label(entry.glyph);
            btn.style_context().add_class("win11-symbol-btn");
            btn.set_tooltip_text(Some(entry.name));
            let d = self.daemon.clone();
            let cb = self.on_hide_and_paste.clone();
            let glyph = entry.glyph.to_string();
            let name = entry.name.to_string();
            btn.connect_clicked(move |_| {
                let settings = d.get_settings();
                d.record_recent(RecentKind::Symbol, &glyph, &name);
                clipboard_io::write_plain_text(&glyph, &d);
                cb();
                if settings.auto_paste {
                    d.trigger_paste_async();
                }
            });
            self.flow.add(&btn);
        }

        self.root.show_all();
    }
}
