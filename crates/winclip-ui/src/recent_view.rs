use crate::clipboard_io;
use crate::daemon_client::DaemonClient;
use gtk::prelude::*;
use std::rc::Rc;
use winclip_core::RecentKind;

pub struct RecentView {
    pub root: gtk::Box,
    content_box: gtk::Box,
    daemon: DaemonClient,
    on_hide_and_paste: Rc<dyn Fn()>,
}

impl RecentView {
    pub fn new(daemon: DaemonClient, on_hide_and_paste: Rc<dyn Fn()>) -> Rc<Self> {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        root.set_vexpand(true);
        root.set_hexpand(true);

        let header = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        header.style_context().add_class("win11-header-bar");
        let title = gtk::Label::new(Some("Most recently used"));
        title.style_context().add_class("win11-header-title");
        header.pack_start(&title, false, false, 0);
        root.pack_start(&header, false, false, 0);

        let scrolled = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
        scrolled.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        scrolled.set_overlay_scrolling(true);
        scrolled.set_vexpand(true);

        let content_box = gtk::Box::new(gtk::Orientation::Vertical, 6);
        content_box.set_margin_start(12);
        content_box.set_margin_end(12);
        content_box.set_margin_bottom(12);
        scrolled.add(&content_box);
        root.pack_start(&scrolled, true, true, 0);

        Rc::new(Self {
            root,
            content_box,
            daemon,
            on_hide_and_paste,
        })
    }

    pub fn refresh(self: &Rc<Self>) {
        for child in self.content_box.children() {
            self.content_box.remove(&child);
        }

        let emojis = self.daemon.list_recent(Some(RecentKind::Emoji), 14);
        let kaomoji = self.daemon.list_recent(Some(RecentKind::Kaomoji), 6);
        let symbols = self.daemon.list_recent(Some(RecentKind::Symbol), 14);
        let clips = self.daemon.list_items("", 3, 0).unwrap_or_default();

        if emojis.is_empty() && kaomoji.is_empty() && symbols.is_empty() && clips.is_empty() {
            let empty = gtk::Label::new(Some(
                "Your most recently used emojis, kaomoji, symbols, and clips will appear here.",
            ));
            empty.style_context().add_class("win11-empty-desc");
            empty.set_line_wrap(true);
            empty.set_justify(gtk::Justification::Center);
            empty.set_margin_top(60);
            empty.set_margin_start(16);
            empty.set_margin_end(16);
            self.content_box.pack_start(&empty, false, false, 0);
            self.root.show_all();
            return;
        }

        // Recent Emojis
        let emoji_list: Vec<String> = if emojis.is_empty() {
            vec!["😀", "😂", "❤️", "👍", "🔥", "🎉", "🙏", "😊", "✨", "🚀", "😎", "🤔", "💯", "👏", "🙌", "😍"]
                .into_iter()
                .map(String::from)
                .collect()
        } else {
            emojis.into_iter().take(16).map(|r| r.value).collect()
        };

        let sec_e = gtk::Label::new(Some("Emojis"));
        sec_e.style_context().add_class("win11-section-label");
        sec_e.set_halign(gtk::Align::Start);
        self.content_box.pack_start(&sec_e, false, false, 0);

        let flow = gtk::FlowBox::new();
        flow.set_selection_mode(gtk::SelectionMode::None);
        flow.set_max_children_per_line(8);
        flow.set_min_children_per_line(8);
        flow.set_homogeneous(true);
        flow.set_row_spacing(4);
        flow.set_column_spacing(4);
        for glyph in emoji_list {
            let btn = gtk::Button::with_label(&glyph);
            btn.style_context().add_class("win11-emoji-btn");
            let d = self.daemon.clone();
            let cb = self.on_hide_and_paste.clone();
            let g = glyph.clone();
            btn.connect_clicked(move |_| {
                let settings = d.get_settings();
                d.record_recent(RecentKind::Emoji, &g, "");
                clipboard_io::write_plain_text(&g, &d);
                cb();
                if settings.auto_paste {
                    d.trigger_paste_async();
                }
            });
            flow.add(&btn);
        }
        self.content_box.pack_start(&flow, false, false, 0);

        if !kaomoji.is_empty() {
            let sec_k = gtk::Label::new(Some("Kaomoji"));
            sec_k.style_context().add_class("win11-section-label");
            sec_k.set_halign(gtk::Align::Start);
            self.content_box.pack_start(&sec_k, false, false, 0);

            let kflow = gtk::FlowBox::new();
            kflow.set_selection_mode(gtk::SelectionMode::None);
            kflow.set_max_children_per_line(3);
            kflow.set_min_children_per_line(3);
            kflow.set_homogeneous(true);
            kflow.set_row_spacing(6);
            kflow.set_column_spacing(6);
            for k in kaomoji {
                let btn = gtk::Button::with_label(&k.value);
                btn.style_context().add_class("win11-kaomoji-btn");
                let d = self.daemon.clone();
                let cb = self.on_hide_and_paste.clone();
                let val = k.value.clone();
                btn.connect_clicked(move |_| {
                    let settings = d.get_settings();
                    d.record_recent(RecentKind::Kaomoji, &val, "");
                    clipboard_io::write_plain_text(&val, &d);
                    cb();
                    if settings.auto_paste {
                        d.trigger_paste_async();
                    }
                });
                kflow.add(&btn);
            }
            self.content_box.pack_start(&kflow, false, false, 0);
        }

        if !symbols.is_empty() {
            let sec_s = gtk::Label::new(Some("Symbols"));
            sec_s.style_context().add_class("win11-section-label");
            sec_s.set_halign(gtk::Align::Start);
            self.content_box.pack_start(&sec_s, false, false, 0);

            let sflow = gtk::FlowBox::new();
            sflow.set_selection_mode(gtk::SelectionMode::None);
            sflow.set_max_children_per_line(8);
            sflow.set_min_children_per_line(8);
            sflow.set_homogeneous(true);
            sflow.set_row_spacing(4);
            sflow.set_column_spacing(4);
            for s in symbols {
                let btn = gtk::Button::with_label(&s.value);
                btn.style_context().add_class("win11-symbol-btn");
                let d = self.daemon.clone();
                let cb = self.on_hide_and_paste.clone();
                let val = s.value.clone();
                btn.connect_clicked(move |_| {
                    let settings = d.get_settings();
                    d.record_recent(RecentKind::Symbol, &val, "");
                    clipboard_io::write_plain_text(&val, &d);
                    cb();
                    if settings.auto_paste {
                        d.trigger_paste_async();
                    }
                });
                sflow.add(&btn);
            }
            self.content_box.pack_start(&sflow, false, false, 0);
        }

        if !clips.is_empty() {
            let sec_c = gtk::Label::new(Some("Recent clipboard"));
            sec_c.style_context().add_class("win11-section-label");
            sec_c.set_halign(gtk::Align::Start);
            self.content_box.pack_start(&sec_c, false, false, 0);

            for item in clips {
                let btn = gtk::Button::new();
                btn.style_context().add_class("win11-kaomoji-btn");
                let lbl = gtk::Label::new(Some(&item.preview_text.replace('\n', " ")));
                lbl.set_halign(gtk::Align::Start);
                lbl.set_xalign(0.0);
                lbl.set_ellipsize(pango::EllipsizeMode::End);
                lbl.set_max_width_chars(38);
                btn.add(&lbl);
                let d = self.daemon.clone();
                let cb = self.on_hide_and_paste.clone();
                btn.connect_clicked(move |_| {
                    let settings = d.get_settings();
                    clipboard_io::write_item_to_clipboard(&item, false, &d);
                    cb();
                    if settings.auto_paste {
                        d.trigger_paste_async();
                    }
                });
                self.content_box.pack_start(&btn, false, false, 0);
            }
        }

        self.root.show_all();
    }
}
