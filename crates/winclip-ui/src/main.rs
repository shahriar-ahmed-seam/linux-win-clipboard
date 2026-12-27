mod clipboard_io;
mod clipboard_view;
mod daemon_client;
mod emoji_view;
mod gif_view;
mod icons;
mod kaomoji_view;
mod recent_view;
mod settings_window;
mod symbols_view;
mod theme;
mod tray;
mod window;

use clap::{Parser, Subcommand};
use daemon_client::{runtime, DaemonClient};
use gio::prelude::*;
use gtk::prelude::*;
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::time::Duration;
use tracing::{info, warn};
use tray::TrayIcon;
use winclip_core::ipc::{
    DAEMON_BUS_NAME, DAEMON_INTERFACE, DAEMON_OBJECT_PATH, PORTAL_BUS_NAME, PORTAL_OBJECT_PATH,
    PORTAL_SETTINGS_IFACE, UI_APP_ID, UI_BUS_NAME, UI_OBJECT_PATH,
};
use window::{MainPanel, PanelTab};
use zbus::{interface, Connection, MatchRule, MessageStream};

#[derive(Parser, Debug)]
#[command(
    name = "winclip",
    about = "Windows 11-exact Clipboard History, Emoji, GIF, Kaomoji & Symbols panel for Linux"
)]
struct Cli {
    /// Start silently resident in background (for autostart / systemd)
    #[arg(long)]
    hidden: bool,

    /// Initial tab to display (clipboard, emoji, gif, kaomoji, symbols, recent)
    #[arg(long, default_value = "clipboard")]
    tab: String,

    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Toggle the floating clipboard panel (bind Super+V to `winclip toggle`)
    Toggle {
        #[arg(long, default_value = "clipboard")]
        tab: String,
    },
    /// Show the floating panel on a specific tab
    Show {
        #[arg(long, default_value = "clipboard")]
        tab: String,
    },
    /// Open Windows-style Clipboard Settings
    Settings,
}

enum UiEvent {
    Toggle(PanelTab),
    Show(PanelTab),
    Hide,
    OpenSettings,
    HistoryChanged,
    SettingsChanged,
    SystemThemeChanged,
}

struct UiDbusService {
    tx: async_channel::Sender<UiEvent>,
}

#[interface(name = "io.github.winclip.UI")]
impl UiDbusService {
    async fn ping(&self) -> String {
        "ok".to_string()
    }

    async fn toggle(&self, tab: String) -> bool {
        let _ = self.tx.send(UiEvent::Toggle(PanelTab::from_name(&tab))).await;
        true
    }

    async fn show(&self, tab: String) -> bool {
        let _ = self.tx.send(UiEvent::Show(PanelTab::from_name(&tab))).await;
        true
    }

    async fn hide(&self) -> bool {
        let _ = self.tx.send(UiEvent::Hide).await;
        true
    }

    async fn open_settings(&self) -> bool {
        let _ = self.tx.send(UiEvent::OpenSettings).await;
        true
    }
}

fn ensure_daemon_running(daemon: &DaemonClient) {
    if daemon.is_daemon_alive() {
        return;
    }

    // Attempt to locate winclipd next to our binary or in PATH
    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("winclipd"));
        }
    }
    candidates.push(std::path::PathBuf::from("winclipd"));

    for bin in candidates {
        if Command::new(&bin)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .is_ok()
        {
            for _ in 0..25 {
                if daemon.is_daemon_alive() {
                    info!("Auto-started winclipd daemon");
                    return;
                }
                std::thread::sleep(Duration::from_millis(40));
            }
            break;
        }
    }
}

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "winclip=info".into()),
        )
        .init();

    let cli = Cli::parse();

    // Fast path:
    // 1. On GNOME Wayland with our native St.Widget extension active -> toggle directly inside GNOME Shell
    //    (zero focus loss, caret-anchored positioning, native Clutter auto-paste!)
    // 2. Otherwise -> signal the resident Rust GTK3 fallback UI over D-Bus!
    match &cli.command {
        Some(Commands::Toggle { tab }) => {
            if DaemonClient::send_gnome_overlay_toggle(tab).is_ok() {
                return;
            }
            if DaemonClient::send_ui_toggle(tab).is_ok() {
                return;
            }
            run_resident(false, PanelTab::from_name(tab), false);
            return;
        }
        Some(Commands::Show { tab }) => {
            if DaemonClient::send_gnome_overlay_show(tab).is_ok() {
                return;
            }
            if DaemonClient::send_ui_show(tab).is_ok() {
                return;
            }
            run_resident(false, PanelTab::from_name(tab), false);
            return;
        }
        Some(Commands::Settings) => {
            if DaemonClient::send_ui_open_settings().is_ok() {
                return;
            }
            run_resident(true, PanelTab::Clipboard, true);
            return;
        }
        None => {
            if !cli.hidden {
                if DaemonClient::send_gnome_overlay_toggle(&cli.tab).is_ok() {
                    return;
                }
                if DaemonClient::send_ui_toggle(&cli.tab).is_ok() {
                    return;
                }
            }
            run_resident(cli.hidden, PanelTab::from_name(&cli.tab), false);
        }
    }
}

fn run_resident(start_hidden: bool, initial_tab: PanelTab, open_settings_on_start: bool) {
    let daemon = DaemonClient::new();
    ensure_daemon_running(&daemon);

    let app = gtk::Application::new(Some(UI_APP_ID), gio::ApplicationFlags::NON_UNIQUE);

    let (tx, rx) = async_channel::unbounded::<UiEvent>();

    // Background D-Bus task: exports `io.github.winclip.UI` + subscribes to daemon & system theme signals!
    let tx_dbus = tx.clone();
    runtime().spawn(async move {
        if let Err(e) = run_dbus_listeners(tx_dbus).await {
            warn!("D-Bus UI listener ended: {e:#}");
        }
    });

    let rx_cell = std::cell::RefCell::new(Some(rx));

    app.connect_activate(move |app| {
        // Keep resident GTK application alive even when all windows are hidden!
        let hold_guard = app.hold();
        std::mem::forget(hold_guard);

        let panel = MainPanel::new(app, daemon.clone());

        // Optional top-bar tray indicator (HIDDEN by default to match built-in Windows 11!)
        let init_settings = daemon.get_settings();
        let tray = {
            let p_clip = Rc::downgrade(&panel);
            let p_emoji = Rc::downgrade(&panel);
            let p_hist = Rc::downgrade(&panel);
            let p_clear = Rc::downgrade(&panel);
            let p_set = Rc::downgrade(&panel);
            let app_quit = app.clone();
            let d_hist = daemon.clone();
            let d_clear = daemon.clone();

            Rc::new(TrayIcon::new(
                init_settings.show_tray_icon,
                init_settings.history_enabled,
                Rc::new(move || {
                    if let Some(p) = p_clip.upgrade() {
                        p.show_panel(PanelTab::Clipboard);
                    }
                }),
                Rc::new(move || {
                    if let Some(p) = p_emoji.upgrade() {
                        p.show_panel(PanelTab::Emoji);
                    }
                }),
                Rc::new(move |enabled| {
                    let _ = d_hist.set_history_enabled(enabled);
                    if let Some(p) = p_hist.upgrade() {
                        p.refresh_active_tab();
                        p.settings_window.load_into_widgets();
                    }
                }),
                Rc::new(move || {
                    let _ = d_clear.clear_unpinned();
                    if let Some(p) = p_clear.upgrade() {
                        p.refresh_active_tab();
                    }
                }),
                Rc::new(move || {
                    if let Some(p) = p_set.upgrade() {
                        p.hide_panel();
                        p.settings_window.open();
                    }
                }),
                Rc::new(move || {
                    app_quit.quit();
                }),
            ))
        };

        // Sync tray checkbox & visibility whenever settings change inside panel or settings window
        {
            let tray_c = tray.clone();
            let d_sync = daemon.clone();
            panel.set_on_settings_synced(move |enabled| {
                tray_c.sync_history_enabled(enabled);
                tray_c.set_visible(d_sync.get_settings().show_tray_icon);
            });
        }

        // Attach D-Bus event channel to GTK main loop
        if let Some(rx) = rx_cell.borrow_mut().take() {
            let p_ref = panel.clone();
            let tray_ref = tray.clone();
            let d_ref = daemon.clone();
            glib::MainContext::default().spawn_local(async move {
                while let Ok(ev) = rx.recv().await {
                    match ev {
                        UiEvent::Toggle(tab) => p_ref.toggle_panel(tab),
                        UiEvent::Show(tab) => p_ref.show_panel(tab),
                        UiEvent::Hide => p_ref.hide_panel(),
                        UiEvent::OpenSettings => {
                            p_ref.hide_panel();
                            p_ref.settings_window.open();
                        }
                        UiEvent::HistoryChanged => {
                            if p_ref.window.is_visible() {
                                p_ref.refresh_active_tab();
                            }
                        }
                        UiEvent::SettingsChanged => {
                            let s = d_ref.get_settings();
                            p_ref.apply_theme();
                            tray_ref.sync_history_enabled(s.history_enabled);
                            tray_ref.set_visible(s.show_tray_icon);
                            if p_ref.window.is_visible() {
                                p_ref.refresh_active_tab();
                            }
                            if p_ref.settings_window.window.is_visible() {
                                p_ref.settings_window.load_into_widgets();
                            }
                        }
                        UiEvent::SystemThemeChanged => {
                            p_ref.apply_theme();
                        }
                    }
                }
            });
        }

        // Periodic lightweight fallback check for system theme changes (covers non-portal DEs)
        {
            let p_weak = Rc::downgrade(&panel);
            glib::timeout_add_seconds_local(3, move || {
                if let Some(p) = p_weak.upgrade() {
                    p.apply_theme();
                    glib::ControlFlow::Continue
                } else {
                    glib::ControlFlow::Break
                }
            });
        }

        if open_settings_on_start {
            panel.settings_window.open();
        } else if !start_hidden {
            panel.show_panel(initial_tab);
        }

        // Keep tray alive for app lifetime
        std::mem::forget(tray);
    });

    // Pass empty args to GTK so our clap flags aren't rejected by GtkApplication
    let empty_args: &[String] = &[];
    app.run_with_args(empty_args);
}

async fn run_dbus_listeners(tx: async_channel::Sender<UiEvent>) -> anyhow::Result<()> {
    let conn = Connection::session().await?;

    let svc = UiDbusService { tx: tx.clone() };
    conn.object_server().at(UI_OBJECT_PATH, svc).await?;
    conn.request_name(UI_BUS_NAME).await?;
    info!("winclip UI listening on D-Bus {UI_BUS_NAME}");

    // Subscribe to winclipd HistoryChanged & SettingsChanged + XDG Portal SettingChanged
    let dbus_proxy = zbus::fdo::DBusProxy::new(&conn).await?;

    let rule_hist = MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .sender(DAEMON_BUS_NAME)?
        .interface(DAEMON_INTERFACE)?
        .path(DAEMON_OBJECT_PATH)?
        .build();
    let _ = dbus_proxy.add_match_rule(rule_hist).await;

    let rule_portal = MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .sender(PORTAL_BUS_NAME)?
        .interface(PORTAL_SETTINGS_IFACE)?
        .path(PORTAL_OBJECT_PATH)?
        .member("SettingChanged")?
        .build();
    let _ = dbus_proxy.add_match_rule(rule_portal).await;

    let mut stream = MessageStream::from(&conn);
    use futures_util::StreamExt;
    while let Some(msg_res) = stream.next().await {
        let Ok(msg) = msg_res else { continue };
        let header = msg.header();
        let Some(member) = header.member() else {
            continue;
        };
        let iface = header.interface().map(|i| i.as_str()).unwrap_or("");
        match (iface, member.as_str()) {
            (DAEMON_INTERFACE, "HistoryChanged") => {
                let _ = tx.send(UiEvent::HistoryChanged).await;
            }
            (DAEMON_INTERFACE, "SettingsChanged") => {
                let _ = tx.send(UiEvent::SettingsChanged).await;
            }
            (PORTAL_SETTINGS_IFACE, "SettingChanged") => {
                let _ = tx.send(UiEvent::SystemThemeChanged).await;
            }
            _ => {}
        }
    }

    Ok(())
}
