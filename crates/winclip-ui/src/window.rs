use crate::clipboard_view::ClipboardView;
use crate::daemon_client::DaemonClient;
use crate::emoji_view::EmojiView;
use crate::gif_view::GifView;
use crate::icons::{make_icon, FluentIcon};
use crate::kaomoji_view::KaomojiView;
use crate::recent_view::RecentView;
use crate::settings_window::SettingsWindow;
use crate::symbols_view::SymbolsView;
use crate::theme::{build_css, ResolvedTheme};
use gtk::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

/// Exact Windows 11 Input Host (`Win + V`) logical dimensions: 360 x 440 px.
pub const PANEL_WIDTH: i32 = 360;
pub const PANEL_HEIGHT: i32 = 440;
/// Outer transparent shadow margin so rounded corners + soft Fluent drop shadow never clip.
const SHADOW_PAD: i32 = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelTab {
    Recent,
    Emoji,
    Gif,
    Kaomoji,
    Symbols,
    Clipboard,
}

impl PanelTab {
    pub fn from_name(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "recent" | "home" => PanelTab::Recent,
            "emoji" | "emojis" => PanelTab::Emoji,
            "gif" | "gifs" => PanelTab::Gif,
            "kaomoji" => PanelTab::Kaomoji,
            "symbol" | "symbols" => PanelTab::Symbols,
            _ => PanelTab::Clipboard,
        }
    }

    pub fn stack_name(self) -> &'static str {
        match self {
            PanelTab::Recent => "recent",
            PanelTab::Emoji => "emoji",
            PanelTab::Gif => "gif",
            PanelTab::Kaomoji => "kaomoji",
            PanelTab::Symbols => "symbols",
            PanelTab::Clipboard => "clipboard",
        }
    }

    pub const ALL: &'static [(PanelTab, FluentIcon, &'static str)] = &[
        (PanelTab::Recent, FluentIcon::TabRecent, "Most recently used"),
        (PanelTab::Emoji, FluentIcon::TabEmoji, "Emoji"),
        (PanelTab::Gif, FluentIcon::TabGif, "GIF"),
        (PanelTab::Kaomoji, FluentIcon::TabKaomoji, "Kaomoji"),
        (PanelTab::Symbols, FluentIcon::TabSymbols, "Symbols"),
        (PanelTab::Clipboard, FluentIcon::TabClipboard, "Clipboard history"),
    ];
}

pub struct MainPanel {
    pub window: gtk::ApplicationWindow,
    pub settings_window: Rc<SettingsWindow>,
    stack: gtk::Stack,
    nav_indicators: Vec<(PanelTab, gtk::Box)>,
    active_tab: Rc<Cell<PanelTab>>,
    clipboard_view: Rc<ClipboardView>,
    recent_view: Rc<RecentView>,
    emoji_view: Rc<EmojiView>,
    gif_view: Rc<GifView>,
    kaomoji_view: Rc<KaomojiView>,
    symbols_view: Rc<SymbolsView>,
    daemon: DaemonClient,
    theme: Rc<RefCell<ResolvedTheme>>,
    css_provider: gtk::CssProvider,
    popover_open: Rc<Cell<bool>>,
    dragging: Rc<Cell<bool>>,
    shown_at: Rc<Cell<Option<Instant>>>,
    on_settings_synced: Rc<RefCell<Option<Box<dyn Fn(bool)>>>>,
}

impl MainPanel {
    pub fn new(app: &gtk::Application, daemon: DaemonClient) -> Rc<Self> {
        let initial_settings = daemon.get_settings();
        let resolved = ResolvedTheme::resolve(initial_settings.theme_mode);
        let theme = Rc::new(RefCell::new(resolved.clone()));

        let css_provider = gtk::CssProvider::new();
        let _ = css_provider.load_from_data(build_css(&resolved).as_bytes());
        if let Some(screen) = gdk::Screen::default() {
            gtk::StyleContext::add_provider_for_screen(
                &screen,
                &css_provider,
                gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
            );
        }

        let window = gtk::ApplicationWindow::new(app);
        window.set_title("Clipboard");
        window.set_role("winclip-panel");
        window.set_decorated(false);
        window.set_resizable(false);
        window.set_skip_taskbar_hint(true);
        window.set_skip_pager_hint(true);
        window.set_keep_above(true);
        window.set_app_paintable(true);
        window.set_default_size(PANEL_WIDTH + SHADOW_PAD * 2, PANEL_HEIGHT + SHADOW_PAD * 2);
        window.set_size_request(PANEL_WIDTH + SHADOW_PAD * 2, PANEL_HEIGHT + SHADOW_PAD * 2);
        window.style_context().add_class("winclip-root");

        // Enable real RGBA alpha channel for crisp rounded corners + soft drop shadow
        if let Some(screen) = gtk::prelude::GtkWindowExt::screen(&window) {
            if let Some(visual) = screen.rgba_visual() {
                window.set_visual(Some(&visual));
            }
        }
        window.connect_draw(|_, cr| {
            cr.set_operator(cairo::Operator::Source);
            cr.set_source_rgba(0.0, 0.0, 0.0, 0.0);
            let _ = cr.paint();
            cr.set_operator(cairo::Operator::Over);
            glib::Propagation::Proceed
        });

        // Outer transparent shadow padding frame
        let outer = gtk::Box::new(gtk::Orientation::Vertical, 0);
        outer.set_margin_start(SHADOW_PAD);
        outer.set_margin_end(SHADOW_PAD);
        outer.set_margin_top(SHADOW_PAD);
        outer.set_margin_bottom(SHADOW_PAD);

        // Exact 360 x 440 Windows 11 rounded panel surface
        let panel = gtk::Box::new(gtk::Orientation::Vertical, 0);
        panel.style_context().add_class("win11-panel");
        panel.set_size_request(PANEL_WIDTH, PANEL_HEIGHT);
        panel.set_vexpand(true);
        panel.set_hexpand(true);

        // 1. Top Chrome Bar: Draggable center pill handle + Close `×` button (exact Screenshots 2 & 4!)
        let drag_eb = gtk::EventBox::new();
        drag_eb.set_visible_window(false);
        drag_eb.add_events(gdk::EventMask::BUTTON_PRESS_MASK);
        let drag_bar = gtk::Overlay::new();
        drag_bar.style_context().add_class("win11-drag-bar");
        drag_bar.set_size_request(-1, 24);

        let pill = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        pill.style_context().add_class("win11-drag-pill");
        pill.set_halign(gtk::Align::Center);
        pill.set_valign(gtk::Align::Center);
        drag_bar.add(&pill);

        let close_btn = gtk::Button::new();
        close_btn.style_context().add_class("win11-close-btn");
        close_btn.set_halign(gtk::Align::End);
        close_btn.set_valign(gtk::Align::Center);
        close_btn.set_focus_on_click(false);
        close_btn.set_tooltip_text(Some("Close (Esc)"));
        close_btn.add(&make_icon(FluentIcon::Close, 16, 16, theme.clone()));
        drag_bar.add_overlay(&close_btn);

        drag_eb.add(&drag_bar);
        panel.pack_start(&drag_eb, false, false, 0);

        // 2. 6-Icon Windows 11 Top Navigation Bar with 3px accent underline indicator!
        let nav_bar = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        nav_bar.style_context().add_class("win11-nav-bar");
        nav_bar.set_homogeneous(true);

        let mut nav_buttons: Vec<(PanelTab, gtk::Button)> = Vec::new();
        let mut nav_indicators: Vec<(PanelTab, gtk::Box)> = Vec::new();

        for &(tab, icon_kind, tooltip) in PanelTab::ALL {
            let btn = gtk::Button::new();
            btn.style_context().add_class("win11-nav-btn");
            btn.set_focus_on_click(false);
            btn.set_tooltip_text(Some(tooltip));

            let col = gtk::Box::new(gtk::Orientation::Vertical, 2);
            col.set_halign(gtk::Align::Center);
            col.set_valign(gtk::Align::Center);

            let icon = make_icon(icon_kind, 20, 18, theme.clone());
            col.pack_start(&icon, false, false, 0);

            let ind = gtk::Box::new(gtk::Orientation::Horizontal, 0);
            ind.style_context().add_class("win11-nav-indicator");
            ind.set_halign(gtk::Align::Center);
            col.pack_end(&ind, false, false, 0);

            btn.add(&col);
            nav_bar.pack_start(&btn, true, true, 0);
            nav_buttons.push((tab, btn));
            nav_indicators.push((tab, ind));
        }
        panel.pack_start(&nav_bar, false, false, 0);

        // 3. Content Stack for all 6 tabs
        let stack = gtk::Stack::new();
        stack.set_vexpand(true);
        stack.set_hexpand(true);
        stack.set_transition_type(gtk::StackTransitionType::Crossfade);
        stack.set_transition_duration(80);
        panel.pack_start(&stack, true, true, 0);

        outer.add(&panel);
        window.add(&outer);

        let popover_open = Rc::new(Cell::new(false));
        let dragging = Rc::new(Cell::new(false));
        let shown_at = Rc::new(Cell::new(None));
        let active_tab = Rc::new(Cell::new(PanelTab::Clipboard));
        let on_settings_synced: Rc<RefCell<Option<Box<dyn Fn(bool)>>>> = Rc::new(RefCell::new(None));

        // Hide callback for Clipboard History tab; non-Clipboard pickers stay open for multi-insert!
        let win_for_hide = window.downgrade();
        let on_hide_and_paste: Rc<dyn Fn()> = Rc::new(move || {
            if let Some(w) = win_for_hide.upgrade() {
                w.hide();
            }
        });
        let on_keep_open_paste: Rc<dyn Fn()> = Rc::new(|| {});

        // Placeholder late-bound callbacks via weak self
        let self_slot: Rc<RefCell<Option<Rc<Self>>>> = Rc::new(RefCell::new(None));

        let slot_settings = self_slot.clone();
        let on_settings_changed: Rc<dyn Fn()> = Rc::new(move || {
            if let Some(mp) = slot_settings.borrow().as_ref() {
                mp.apply_theme();
                mp.refresh_active_tab();
                let enabled = mp.daemon.get_settings().history_enabled;
                if let Some(cb) = mp.on_settings_synced.borrow().as_ref() {
                    cb(enabled);
                }
            }
        });

        let slot_open_settings = self_slot.clone();
        let on_open_settings: Rc<dyn Fn()> = Rc::new(move || {
            if let Some(mp) = slot_open_settings.borrow().as_ref() {
                mp.window.hide();
                mp.settings_window.open();
            }
        });

        let clipboard_view = ClipboardView::new(
            daemon.clone(),
            theme.clone(),
            popover_open.clone(),
            on_hide_and_paste.clone(),
            on_settings_changed.clone(),
        );
        let recent_view = RecentView::new(daemon.clone(), on_keep_open_paste.clone());
        let emoji_view = EmojiView::new(daemon.clone(), on_keep_open_paste.clone());
        let gif_view = GifView::new(
            daemon.clone(),
            on_keep_open_paste.clone(),
            on_open_settings.clone(),
        );
        let kaomoji_view = KaomojiView::new(daemon.clone(), on_keep_open_paste.clone());
        let symbols_view = SymbolsView::new(daemon.clone(), on_keep_open_paste.clone());

        stack.add_named(&recent_view.root, PanelTab::Recent.stack_name());
        stack.add_named(&emoji_view.root, PanelTab::Emoji.stack_name());
        stack.add_named(&gif_view.root, PanelTab::Gif.stack_name());
        stack.add_named(&kaomoji_view.root, PanelTab::Kaomoji.stack_name());
        stack.add_named(&symbols_view.root, PanelTab::Symbols.stack_name());
        stack.add_named(&clipboard_view.root, PanelTab::Clipboard.stack_name());

        let settings_window =
            SettingsWindow::new(daemon.clone(), theme.clone(), on_settings_changed.clone());

        let mp = Rc::new(Self {
            window,
            settings_window,
            stack,
            nav_indicators,
            active_tab,
            clipboard_view,
            recent_view,
            emoji_view,
            gif_view,
            kaomoji_view,
            symbols_view,
            daemon,
            theme,
            css_provider,
            popover_open,
            dragging,
            shown_at,
            on_settings_synced,
        });
        *self_slot.borrow_mut() = Some(mp.clone());

        // Wire Close button
        {
            let w = mp.window.downgrade();
            close_btn.connect_clicked(move |_| {
                if let Some(w) = w.upgrade() {
                    w.hide();
                }
            });
        }

        // Wire drag handle (native Wayland & X11 window move drag!)
        {
            let w = mp.window.downgrade();
            let drag_flag = mp.dragging.clone();
            drag_eb.connect_button_press_event(move |_, ev| {
                if ev.button() == 1 {
                    if let Some(w) = w.upgrade() {
                        drag_flag.set(true);
                        let (rx, ry) = ev.root();
                        w.begin_move_drag(1, rx as i32, ry as i32, ev.time());
                        let df = drag_flag.clone();
                        glib::timeout_add_local_once(Duration::from_millis(400), move || {
                            df.set(false);
                        });
                    }
                    return glib::Propagation::Stop;
                }
                glib::Propagation::Proceed
            });
        }

        // Wire 6 tab buttons
        for (tab, btn) in nav_buttons {
            let weak = Rc::downgrade(&mp);
            btn.connect_clicked(move |_| {
                if let Some(mp) = weak.upgrade() {
                    mp.select_tab(tab);
                }
            });
        }

        // Never destroy the resident window on Alt+F4 / close; just hide
        mp.window.connect_delete_event(|w, _| {
            w.hide();
            glib::Propagation::Stop
        });

        // Auto-dismiss when clicking outside (exact Windows 11 flyout behavior)
        {
            let weak = Rc::downgrade(&mp);
            mp.window.connect_focus_out_event(move |w, _| {
                if let Some(mp) = weak.upgrade() {
                    if mp.popover_open.get() || mp.dragging.get() {
                        return glib::Propagation::Proceed;
                    }
                    if let Some(ts) = mp.shown_at.get() {
                        if ts.elapsed() < Duration::from_millis(220) {
                            return glib::Propagation::Proceed;
                        }
                    }
                    // Save position when user dragged it (on X11)
                    let (px, py) = w.position();
                    if px > 0 || py > 0 {
                        let mut s = mp.daemon.get_settings();
                        if !s.open_near_cursor {
                            s.last_pos_x = Some(px);
                            s.last_pos_y = Some(py);
                            let _ = mp.daemon.update_settings(&s);
                        }
                    }
                    w.hide();
                }
                glib::Propagation::Proceed
            });
        }

        // Full Windows 11 keyboard navigation
        {
            let weak = Rc::downgrade(&mp);
            mp.window.connect_key_press_event(move |w, ev| {
                let Some(mp) = weak.upgrade() else {
                    return glib::Propagation::Proceed;
                };
                let key = ev.keyval();
                let state = ev.state();
                let ctrl = state.contains(gdk::ModifierType::CONTROL_MASK);
                let shift = state.contains(gdk::ModifierType::SHIFT_MASK);

                // Ctrl+, opens Settings window
                if ctrl && key == gdk::keys::constants::comma {
                    w.hide();
                    mp.settings_window.open();
                    return glib::Propagation::Stop;
                }

                // Esc closes search first, else closes panel
                if key == gdk::keys::constants::Escape {
                    if mp.active_tab.get() == PanelTab::Clipboard
                        && mp.clipboard_view.close_search_if_open()
                    {
                        mp.clipboard_view.refresh();
                        return glib::Propagation::Stop;
                    }
                    w.hide();
                    return glib::Propagation::Stop;
                }

                // Tab cycles between the 6 tabs cleanly when holding Ctrl
                if ctrl && key == gdk::keys::constants::Tab {
                    let order = [
                        PanelTab::Recent,
                        PanelTab::Emoji,
                        PanelTab::Gif,
                        PanelTab::Kaomoji,
                        PanelTab::Symbols,
                        PanelTab::Clipboard,
                    ];
                    let cur = order
                        .iter()
                        .position(|t| *t == mp.active_tab.get())
                        .unwrap_or(5);
                    let next = if shift {
                        (cur + order.len() - 1) % order.len()
                    } else {
                        (cur + 1) % order.len()
                    };
                    mp.select_tab(order[next]);
                    return glib::Propagation::Stop;
                }

                if mp.active_tab.get() == PanelTab::Clipboard {
                    let search_focused = mp.clipboard_view.search_entry.has_focus();

                    match key {
                        k if k == gdk::keys::constants::Down => {
                            mp.clipboard_view.move_selection(1);
                            return glib::Propagation::Stop;
                        }
                        k if k == gdk::keys::constants::Up => {
                            mp.clipboard_view.move_selection(-1);
                            return glib::Propagation::Stop;
                        }
                        k if k == gdk::keys::constants::Return
                            || k == gdk::keys::constants::KP_Enter =>
                        {
                            mp.clipboard_view.paste_selected(shift);
                            return glib::Propagation::Stop;
                        }
                        k if k == gdk::keys::constants::Delete && !search_focused => {
                            mp.clipboard_view.delete_selected();
                            return glib::Propagation::Stop;
                        }
                        k if (ctrl && (k == gdk::keys::constants::f || k == gdk::keys::constants::F))
                            || (!search_focused && k == gdk::keys::constants::slash) =>
                        {
                            mp.clipboard_view.open_search_with(None);
                            return glib::Propagation::Stop;
                        }
                        k if !search_focused && !ctrl && (k == gdk::keys::constants::p || k == gdk::keys::constants::P) => {
                            // Allow quick keyboard pin with Ctrl+P (avoid hijacking typing 'p' to search!)
                            let _ = k;
                        }
                        _ => {}
                    }

                    // Ctrl+P toggles pin on selected item
                    if ctrl && (key == gdk::keys::constants::p || key == gdk::keys::constants::P) {
                        mp.clipboard_view.toggle_pin_selected();
                        return glib::Propagation::Stop;
                    }

                    // Type-to-search: typing any printable character opens slim search box cleanly
                    if !search_focused && !ctrl && !state.contains(gdk::ModifierType::MOD1_MASK) {
                        if let Some(ch) = key.to_unicode() {
                            if !ch.is_control() && !ch.is_whitespace() {
                                mp.clipboard_view.open_search_with(Some(ch));
                                return glib::Propagation::Stop;
                            }
                        }
                    }
                }

                glib::Propagation::Proceed
            });
        }

        // Default to Clipboard tab
        mp.select_tab(PanelTab::Clipboard);
        mp
    }

    pub fn set_on_settings_synced(&self, cb: impl Fn(bool) + 'static) {
        *self.on_settings_synced.borrow_mut() = Some(Box::new(cb));
    }

    pub fn apply_theme(&self) {
        let settings = self.daemon.get_settings();
        let next = ResolvedTheme::resolve(settings.theme_mode);
        let changed = *self.theme.borrow() != next;
        if changed {
            *self.theme.borrow_mut() = next.clone();
            let _ = self.css_provider.load_from_data(build_css(&next).as_bytes());
            self.window.queue_draw();
            self.settings_window.window.queue_draw();
        }
    }

    pub fn select_tab(self: &Rc<Self>, tab: PanelTab) {
        self.active_tab.set(tab);
        for (t, ind) in &self.nav_indicators {
            let ctx = ind.style_context();
            if *t == tab {
                ctx.add_class("active");
            } else {
                ctx.remove_class("active");
            }
        }
        self.stack.set_visible_child_name(tab.stack_name());
        self.refresh_active_tab();

        // Focus search entry on Emoji / GIF / Kaomoji / Symbols tabs
        match tab {
            PanelTab::Emoji => self.emoji_view.search_entry.grab_focus(),
            PanelTab::Gif => self.gif_view.search_entry.grab_focus(),
            PanelTab::Kaomoji => self.kaomoji_view.search_entry.grab_focus(),
            PanelTab::Symbols => self.symbols_view.search_entry.grab_focus(),
            PanelTab::Clipboard | PanelTab::Recent => {}
        }
    }

    pub fn refresh_active_tab(self: &Rc<Self>) {
        match self.active_tab.get() {
            PanelTab::Clipboard => self.clipboard_view.refresh(),
            PanelTab::Recent => self.recent_view.refresh(),
            PanelTab::Emoji => self.emoji_view.refresh(),
            PanelTab::Gif => self.gif_view.refresh(),
            PanelTab::Kaomoji => self.kaomoji_view.refresh(),
            PanelTab::Symbols => self.symbols_view.refresh(),
        }
    }

    pub fn show_panel(self: &Rc<Self>, tab: PanelTab) {
        self.apply_theme();
        self.clipboard_view.close_search_if_open();
        self.select_tab(tab);
        self.shown_at.set(Some(Instant::now()));

        let settings = self.daemon.get_settings();

        // X11 native positioning (cursor-clamped to active monitor)
        if std::env::var("WAYLAND_DISPLAY").is_err() {
            position_window_x11(&self.window, &settings);
        }

        self.window.show_all();
        // Keep clipboard search hidden until user types
        if tab == PanelTab::Clipboard {
            self.clipboard_view.refresh();
        }
        self.window.present_with_time(0);
        self.window.set_keep_above(true);

        // On GNOME Wayland, ask companion extension to place cleanly near cursor + always-on-top!
        self.daemon.gnome_position_window(
            settings.open_near_cursor,
            settings.last_pos_x.unwrap_or(-1),
            settings.last_pos_y.unwrap_or(-1),
        );
    }

    pub fn toggle_panel(self: &Rc<Self>, tab: PanelTab) {
        if self.window.is_visible() && self.active_tab.get() == tab {
            self.window.hide();
        } else {
            self.show_panel(tab);
        }
    }

    pub fn hide_panel(&self) {
        self.window.hide();
    }
}

fn position_window_x11(window: &gtk::ApplicationWindow, settings: &winclip_core::Settings) {
    let Some(display) = gdk::Display::default() else {
        return;
    };
    let Some(seat) = display.default_seat() else {
        return;
    };
    let Some(pointer) = seat.pointer() else {
        return;
    };
    let (_screen, mut x, mut y) = pointer.position();
    if !settings.open_near_cursor {
        if let (Some(sx), Some(sy)) = (settings.last_pos_x, settings.last_pos_y) {
            x = sx;
            y = sy;
        }
    } else {
        // Offset slightly from cursor like Windows 11 flyout
        x += 12;
        y += 12;
    }

    let win_w = PANEL_WIDTH + SHADOW_PAD * 2;
    let win_h = PANEL_HEIGHT + SHADOW_PAD * 2;

    if let Some(monitor) = display.monitor_at_point(x, y) {
        let geom = monitor.workarea();
        let max_x = geom.x() + geom.width() - win_w;
        let max_y = geom.y() + geom.height() - win_h;
        x = x.clamp(geom.x(), max_x.max(geom.x()));
        y = y.clamp(geom.y(), max_y.max(geom.y()));
    }
    window.move_(x, y);
}
