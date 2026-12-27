use crate::daemon_client::DaemonClient;
use crate::icons::{make_icon, FluentIcon};
use crate::theme::ResolvedTheme;
use gtk::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;
use winclip_core::{GifProvider, HistoryRetention, Settings, ThemeMode};

pub struct SettingsWindow {
    pub window: gtk::Window,
    history_switch: gtk::Switch,
    history_state_lbl: gtk::Label,
    clear_btn: gtk::Button,
    counts_lbl: gtk::Label,
    retention_combo: gtk::ComboBoxText,
    theme_combo: gtk::ComboBoxText,
    auto_paste_switch: gtk::Switch,
    move_top_switch: gtk::Switch,
    cursor_pos_switch: gtk::Switch,
    clear_boot_switch: gtk::Switch,
    exclude_files_switch: gtk::Switch,
    show_tray_switch: gtk::Switch,
    ignore_pw_switch: gtk::Switch,
    excluded_entry: gtk::Entry,
    gif_provider_combo: gtk::ComboBoxText,
    gif_key_entry: gtk::Entry,
    status_lbl: gtk::Label,
    daemon: DaemonClient,
    suppress_save: Rc<RefCell<bool>>,
    on_changed: Rc<dyn Fn()>,
}

impl SettingsWindow {
    pub fn new(
        daemon: DaemonClient,
        theme: Rc<RefCell<ResolvedTheme>>,
        on_changed: Rc<dyn Fn()>,
    ) -> Rc<Self> {
        let window = gtk::Window::new(gtk::WindowType::Toplevel);
        window.set_title("Clipboard Settings");
        window.set_default_size(640, 560);
        window.set_position(gtk::WindowPosition::Center);
        window.set_role("winclip-settings");
        window.style_context().add_class("winclip-settings");

        let root = gtk::Box::new(gtk::Orientation::Horizontal, 0);

        // Left sidebar matching Windows Settings Screenshot 1
        let sidebar = gtk::Box::new(gtk::Orientation::Vertical, 6);
        sidebar.style_context().add_class("settings-sidebar");
        sidebar.set_size_request(180, -1);

        let sys_lbl = gtk::Label::new(Some("System"));
        sys_lbl.set_halign(gtk::Align::Start);
        sys_lbl.set_margin_start(10);
        sys_lbl.set_margin_bottom(8);
        sys_lbl.style_context().add_class("win11-header-title");
        sidebar.pack_start(&sys_lbl, false, false, 0);

        let nav_item = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        nav_item.style_context().add_class("settings-nav-active");
        nav_item.pack_start(
            &make_icon(FluentIcon::TabClipboard, 18, 18, theme.clone()),
            false,
            false,
            0,
        );
        let nav_lbl = gtk::Label::new(Some("Clipboard"));
        nav_lbl.set_halign(gtk::Align::Start);
        nav_item.pack_start(&nav_lbl, true, true, 0);
        sidebar.pack_start(&nav_item, false, false, 0);

        let status_lbl = gtk::Label::new(Some(""));
        status_lbl.style_context().add_class("settings-desc");
        status_lbl.set_line_wrap(true);
        status_lbl.set_xalign(0.0);
        status_lbl.set_margin_start(8);
        status_lbl.set_margin_end(8);
        sidebar.pack_end(&status_lbl, false, false, 8);

        root.pack_start(&sidebar, false, false, 0);

        // Right scrollable content pane (exact Windows Clipboard Settings flow!)
        let scrolled = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
        scrolled.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        scrolled.set_hexpand(true);
        scrolled.set_vexpand(true);

        let content = gtk::Box::new(gtk::Orientation::Vertical, 18);
        content.set_margin_start(28);
        content.set_margin_end(28);
        content.set_margin_top(22);
        content.set_margin_bottom(24);

        // Page Header
        let header_box = gtk::Box::new(gtk::Orientation::Vertical, 6);
        let title = gtk::Label::new(Some("Clipboard"));
        title.style_context().add_class("settings-title");
        title.set_halign(gtk::Align::Start);
        let subtitle = gtk::Label::new(Some(
            "When you copy or cut something, it's copied to the clipboard for you to paste.",
        ));
        subtitle.style_context().add_class("settings-desc");
        subtitle.set_halign(gtk::Align::Start);
        subtitle.set_line_wrap(true);
        subtitle.set_xalign(0.0);
        header_box.pack_start(&title, false, false, 0);
        header_box.pack_start(&subtitle, false, false, 0);
        content.pack_start(&header_box, false, false, 0);

        // Section 1: Clipboard history (Screenshot 1 exact section!)
        let sec1 = gtk::Box::new(gtk::Orientation::Vertical, 6);
        let s1_title = gtk::Label::new(Some("Clipboard history"));
        s1_title.style_context().add_class("settings-h2");
        s1_title.set_halign(gtk::Align::Start);
        let s1_desc = gtk::Label::new(Some(
            "Save multiple items to the clipboard to use later. Press Super + V to view your clipboard history and paste from it.",
        ));
        s1_desc.style_context().add_class("settings-desc");
        s1_desc.set_halign(gtk::Align::Start);
        s1_desc.set_line_wrap(true);
        s1_desc.set_xalign(0.0);

        let switch_row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        switch_row.set_margin_top(4);
        let history_switch = gtk::Switch::new();
        history_switch.set_valign(gtk::Align::Center);
        let history_state_lbl = gtk::Label::new(Some("On"));
        history_state_lbl.set_valign(gtk::Align::Center);
        switch_row.pack_start(&history_switch, false, false, 0);
        switch_row.pack_start(&history_state_lbl, false, false, 0);

        sec1.pack_start(&s1_title, false, false, 0);
        sec1.pack_start(&s1_desc, false, false, 0);
        sec1.pack_start(&switch_row, false, false, 0);
        content.pack_start(&sec1, false, false, 0);

        // Section 2: Clear clipboard data (Screenshot 1 exact section!)
        let sec2 = gtk::Box::new(gtk::Orientation::Vertical, 6);
        let s2_title = gtk::Label::new(Some("Clear clipboard data"));
        s2_title.style_context().add_class("settings-h2");
        s2_title.set_halign(gtk::Align::Start);
        let s2_desc = gtk::Label::new(Some(
            "Clear everything (except pinned items) on this device.",
        ));
        s2_desc.style_context().add_class("settings-desc");
        s2_desc.set_halign(gtk::Align::Start);

        let clear_row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        clear_row.set_margin_top(4);
        let clear_btn = gtk::Button::with_label("Clear");
        clear_btn.style_context().add_class("win11-clear-btn");
        clear_btn.set_size_request(96, 30);
        let counts_lbl = gtk::Label::new(Some(""));
        counts_lbl.style_context().add_class("settings-desc");
        clear_row.pack_start(&clear_btn, false, false, 0);
        clear_row.pack_start(&counts_lbl, false, false, 0);

        sec2.pack_start(&s2_title, false, false, 0);
        sec2.pack_start(&s2_desc, false, false, 0);
        sec2.pack_start(&clear_row, false, false, 0);
        content.pack_start(&sec2, false, false, 0);

        // Section 3: Persistence & Behavior
        let sec3 = gtk::Box::new(gtk::Orientation::Vertical, 10);
        let s3_title = gtk::Label::new(Some("History & behavior"));
        s3_title.style_context().add_class("settings-h2");
        s3_title.set_halign(gtk::Align::Start);
        sec3.pack_start(&s3_title, false, false, 0);

        let card3 = gtk::Box::new(gtk::Orientation::Vertical, 10);
        card3.style_context().add_class("settings-card");

        // Retention ("never forgets")
        let retention_combo = gtk::ComboBoxText::new();
        retention_combo.append(Some("unlimited"), "Unlimited (Never forgets)");
        retention_combo.append(Some("cap25"), "25 items (Stock Windows)");
        retention_combo.append(Some("cap100"), "100 items");
        retention_combo.append(Some("cap500"), "500 items");
        retention_combo.append(Some("cap2000"), "2,000 items");
        card3.pack_start(&labeled_row("History retention", &retention_combo), false, false, 0);

        // Theme (System default)
        let theme_combo = gtk::ComboBoxText::new();
        theme_combo.append(Some("system"), "System (Default)");
        theme_combo.append(Some("light"), "Light");
        theme_combo.append(Some("dark"), "Dark");
        card3.pack_start(&labeled_row("App theme", &theme_combo), false, false, 0);

        let auto_paste_switch = gtk::Switch::new();
        card3.pack_start(
            &labeled_row("Auto-paste on selection", &auto_paste_switch),
            false,
            false,
            0,
        );

        let move_top_switch = gtk::Switch::new();
        card3.pack_start(
            &labeled_row("Move pasted item to top", &move_top_switch),
            false,
            false,
            0,
        );

        let cursor_pos_switch = gtk::Switch::new();
        card3.pack_start(
            &labeled_row("Anchor panel at text caret / cursor", &cursor_pos_switch),
            false,
            false,
            0,
        );

        let clear_boot_switch = gtk::Switch::new();
        card3.pack_start(
            &labeled_row("Clear unpinned items on reboot (stock Windows)", &clear_boot_switch),
            false,
            false,
            0,
        );

        let exclude_files_switch = gtk::Switch::new();
        card3.pack_start(
            &labeled_row("Exclude file copies from history (CF_HDROP)", &exclude_files_switch),
            false,
            false,
            0,
        );

        let show_tray_switch = gtk::Switch::new();
        card3.pack_start(
            &labeled_row("Show top-bar tray icon (off in Windows 11)", &show_tray_switch),
            false,
            false,
            0,
        );

        sec3.pack_start(&card3, false, false, 0);
        content.pack_start(&sec3, false, false, 0);

        // Section 4: Privacy & GIF Provider
        let sec4 = gtk::Box::new(gtk::Orientation::Vertical, 10);
        let s4_title = gtk::Label::new(Some("Privacy & GIFs"));
        s4_title.style_context().add_class("settings-h2");
        s4_title.set_halign(gtk::Align::Start);
        sec4.pack_start(&s4_title, false, false, 0);

        let card4 = gtk::Box::new(gtk::Orientation::Vertical, 10);
        card4.style_context().add_class("settings-card");

        let ignore_pw_switch = gtk::Switch::new();
        card4.pack_start(
            &labeled_row("Ignore password manager secrets", &ignore_pw_switch),
            false,
            false,
            0,
        );

        let excluded_entry = gtk::Entry::new();
        excluded_entry.style_context().add_class("win11-search-entry");
        excluded_entry.set_placeholder_text(Some("keepassxc, bitwarden, 1password"));
        card4.pack_start(
            &labeled_vertical("Excluded apps (comma-separated)", &excluded_entry),
            false,
            false,
            0,
        );

        let gif_provider_combo = gtk::ComboBoxText::new();
        gif_provider_combo.append(Some("klipy"), "Klipy (Recommended)");
        gif_provider_combo.append(Some("giphy"), "GIPHY");
        card4.pack_start(
            &labeled_row("GIF provider", &gif_provider_combo),
            false,
            false,
            0,
        );

        let gif_key_entry = gtk::Entry::new();
        gif_key_entry.style_context().add_class("win11-search-entry");
        gif_key_entry.set_placeholder_text(Some("Optional free Klipy / GIPHY API key"));
        gif_key_entry.set_visibility(false);
        card4.pack_start(
            &labeled_vertical("GIF API key", &gif_key_entry),
            false,
            false,
            0,
        );

        sec4.pack_start(&card4, false, false, 0);
        content.pack_start(&sec4, false, false, 0);

        scrolled.add(&content);
        root.pack_start(&scrolled, true, true, 0);
        window.add(&root);

        // Hide instead of destroying on close so resident app can re-open cleanly
        window.connect_delete_event(|w, _| {
            w.hide();
            glib::Propagation::Stop
        });

        let sw = Rc::new(Self {
            window,
            history_switch,
            history_state_lbl,
            clear_btn,
            counts_lbl,
            retention_combo,
            theme_combo,
            auto_paste_switch,
            move_top_switch,
            cursor_pos_switch,
            clear_boot_switch,
            exclude_files_switch,
            show_tray_switch,
            ignore_pw_switch,
            excluded_entry,
            gif_provider_combo,
            gif_key_entry,
            status_lbl,
            daemon,
            suppress_save: Rc::new(RefCell::new(false)),
            on_changed,
        });

        sw.connect_signals();
        sw
    }

    fn connect_signals(self: &Rc<Self>) {
        let bind_save = |sw: &Rc<Self>| {
            let weak = Rc::downgrade(sw);
            move || {
                if let Some(s) = weak.upgrade() {
                    s.save_from_widgets();
                }
            }
        };

        {
            let save = bind_save(self);
            let lbl = self.history_state_lbl.clone();
            self.history_switch.connect_state_set(move |_, active| {
                lbl.set_text(if active { "On" } else { "Off" });
                save();
                glib::Propagation::Proceed
            });
        }

        {
            let weak = Rc::downgrade(self);
            self.clear_btn.connect_clicked(move |_| {
                if let Some(s) = weak.upgrade() {
                    let _ = s.daemon.clear_unpinned();
                    s.refresh_counts();
                    (s.on_changed)();
                }
            });
        }

        {
            let save = bind_save(self);
            self.retention_combo.connect_changed(move |_| save());
        }
        {
            let save = bind_save(self);
            self.theme_combo.connect_changed(move |_| save());
        }
        {
            let save = bind_save(self);
            self.auto_paste_switch.connect_state_set(move |_, _| {
                save();
                glib::Propagation::Proceed
            });
        }
        {
            let save = bind_save(self);
            self.move_top_switch.connect_state_set(move |_, _| {
                save();
                glib::Propagation::Proceed
            });
        }
        {
            let save = bind_save(self);
            self.cursor_pos_switch.connect_state_set(move |_, _| {
                save();
                glib::Propagation::Proceed
            });
        }
        {
            let save = bind_save(self);
            self.clear_boot_switch.connect_state_set(move |_, _| {
                save();
                glib::Propagation::Proceed
            });
        }
        {
            let save = bind_save(self);
            self.exclude_files_switch.connect_state_set(move |_, _| {
                save();
                glib::Propagation::Proceed
            });
        }
        {
            let save = bind_save(self);
            self.show_tray_switch.connect_state_set(move |_, _| {
                save();
                glib::Propagation::Proceed
            });
        }
        {
            let save = bind_save(self);
            self.ignore_pw_switch.connect_state_set(move |_, _| {
                save();
                glib::Propagation::Proceed
            });
        }
        {
            let save = bind_save(self);
            self.excluded_entry.connect_changed(move |_| save());
        }
        {
            let weak = Rc::downgrade(self);
            self.gif_provider_combo.connect_changed(move |_| {
                if let Some(s) = weak.upgrade() {
                    if !*s.suppress_save.borrow() {
                        // Switch visible key text when switching provider
                        let cur = s.daemon.get_settings();
                        *s.suppress_save.borrow_mut() = true;
                        match s.gif_provider_combo.active_id().as_deref() {
                            Some("giphy") => s.gif_key_entry.set_text(&cur.giphy_api_key),
                            _ => s.gif_key_entry.set_text(&cur.klipy_api_key),
                        }
                        *s.suppress_save.borrow_mut() = false;
                        s.save_from_widgets();
                    }
                }
            });
        }
        {
            let save = bind_save(self);
            self.gif_key_entry.connect_changed(move |_| save());
        }
    }

    pub fn open(self: &Rc<Self>) {
        self.load_into_widgets();
        self.window.show_all();
        self.window.present();
    }

    pub fn load_into_widgets(&self) {
        *self.suppress_save.borrow_mut() = true;
        let s: Settings = self.daemon.get_settings();

        self.history_switch.set_active(s.history_enabled);
        self.history_state_lbl
            .set_text(if s.history_enabled { "On" } else { "Off" });

        let ret_id = match s.retention {
            HistoryRetention::Unlimited => "unlimited",
            HistoryRetention::Cap25 => "cap25",
            HistoryRetention::Cap100 => "cap100",
            HistoryRetention::Cap500 => "cap500",
            HistoryRetention::Cap2000 => "cap2000",
        };
        self.retention_combo.set_active_id(Some(ret_id));

        let theme_id = match s.theme_mode {
            ThemeMode::System => "system",
            ThemeMode::Light => "light",
            ThemeMode::Dark => "dark",
        };
        self.theme_combo.set_active_id(Some(theme_id));

        self.auto_paste_switch.set_active(s.auto_paste);
        self.move_top_switch.set_active(s.move_pasted_to_top);
        self.cursor_pos_switch.set_active(s.open_near_cursor);
        self.clear_boot_switch.set_active(s.clear_unpinned_on_boot);
        self.exclude_files_switch.set_active(s.exclude_file_copies);
        self.show_tray_switch.set_active(s.show_tray_icon);
        self.ignore_pw_switch.set_active(s.ignore_password_managers);
        self.excluded_entry.set_text(&s.excluded_apps.join(", "));

        let prov_id = match s.gif_provider {
            GifProvider::Klipy => "klipy",
            GifProvider::Giphy => "giphy",
        };
        self.gif_provider_combo.set_active_id(Some(prov_id));
        match s.gif_provider {
            GifProvider::Klipy => self.gif_key_entry.set_text(&s.klipy_api_key),
            GifProvider::Giphy => self.gif_key_entry.set_text(&s.giphy_api_key),
        }

        self.refresh_counts();

        let daemon_ok = self.daemon.is_daemon_alive();
        let ext_ok = self.daemon.gnome_extension_available();
        self.status_lbl.set_text(&format!(
            "Daemon: {}\nGNOME Bridge: {}",
            if daemon_ok { "Running" } else { "Offline" },
            if ext_ok { "Active (Native)" } else { "Fallback" }
        ));

        *self.suppress_save.borrow_mut() = false;
    }

    fn refresh_counts(&self) {
        let (total, pinned) = self.daemon.get_counts();
        self.counts_lbl
            .set_text(&format!("{total} saved ({pinned} pinned)"));
        self.clear_btn.set_sensitive(total > pinned);
    }

    fn save_from_widgets(&self) {
        if *self.suppress_save.borrow() {
            return;
        }
        let mut s = self.daemon.get_settings();
        s.history_enabled = self.history_switch.is_active();
        s.retention = match self.retention_combo.active_id().as_deref() {
            Some("cap25") => HistoryRetention::Cap25,
            Some("cap100") => HistoryRetention::Cap100,
            Some("cap500") => HistoryRetention::Cap500,
            Some("cap2000") => HistoryRetention::Cap2000,
            _ => HistoryRetention::Unlimited,
        };
        s.theme_mode = match self.theme_combo.active_id().as_deref() {
            Some("light") => ThemeMode::Light,
            Some("dark") => ThemeMode::Dark,
            _ => ThemeMode::System,
        };
        s.auto_paste = self.auto_paste_switch.is_active();
        s.move_pasted_to_top = self.move_top_switch.is_active();
        s.open_near_cursor = self.cursor_pos_switch.is_active();
        s.clear_unpinned_on_boot = self.clear_boot_switch.is_active();
        s.exclude_file_copies = self.exclude_files_switch.is_active();
        s.show_tray_icon = self.show_tray_switch.is_active();
        s.ignore_password_managers = self.ignore_pw_switch.is_active();
        s.excluded_apps = self
            .excluded_entry
            .text()
            .split(',')
            .map(|x| x.trim().to_string())
            .filter(|x| !x.is_empty())
            .collect();
        s.gif_provider = match self.gif_provider_combo.active_id().as_deref() {
            Some("giphy") => GifProvider::Giphy,
            _ => GifProvider::Klipy,
        };
        let key = self.gif_key_entry.text().trim().to_string();
        match s.gif_provider {
            GifProvider::Klipy => s.klipy_api_key = key,
            GifProvider::Giphy => s.giphy_api_key = key,
        }

        let _ = self.daemon.update_settings(&s);
        self.refresh_counts();
        (self.on_changed)();
    }
}

fn labeled_row<W: IsA<gtk::Widget>>(label: &str, control: &W) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    let lbl = gtk::Label::new(Some(label));
    lbl.set_halign(gtk::Align::Start);
    lbl.set_valign(gtk::Align::Center);
    row.pack_start(&lbl, true, true, 0);
    control.set_valign(gtk::Align::Center);
    row.pack_end(control, false, false, 0);
    row
}

fn labeled_vertical<W: IsA<gtk::Widget>>(label: &str, control: &W) -> gtk::Box {
    let col = gtk::Box::new(gtk::Orientation::Vertical, 4);
    let lbl = gtk::Label::new(Some(label));
    lbl.set_halign(gtk::Align::Start);
    lbl.style_context().add_class("settings-desc");
    col.pack_start(&lbl, false, false, 0);
    col.pack_start(control, false, false, 0);
    col
}
