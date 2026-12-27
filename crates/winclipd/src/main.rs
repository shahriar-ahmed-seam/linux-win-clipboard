mod dbus_service;
mod paste;
mod watcher_wayland;
mod watcher_x11;
mod x11_clipboard_owner;

use anyhow::Result;
use clap::Parser;
use dbus_service::{DaemonState, WinClipDaemon};
use std::sync::Arc;
use tracing::{info, warn};
use winclip_core::ipc::{DAEMON_BUS_NAME, DAEMON_OBJECT_PATH};
use winclip_core::{ConfigStore, HistoryDb};
use zbus::Connection;

#[derive(Parser, Debug)]
#[command(name = "winclipd", about = "Always-on background clipboard history daemon")]
struct Args {
    /// Disable X11/XWayland XFixes fallback watcher
    #[arg(long)]
    no_x11_watcher: bool,

    /// Disable Wayland wl-paste watcher
    #[arg(long)]
    no_wayland_watcher: bool,
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "winclipd=info,winclip_core=info".into()),
        )
        .init();

    let args = Args::parse();

    let config_store = ConfigStore::open_default()?;
    let db = HistoryDb::open_default()?;
    let state = Arc::new(DaemonState::new(db, config_store));

    let daemon = WinClipDaemon::new(state.clone());

    let conn = Connection::session().await?;
    conn.object_server().at(DAEMON_OBJECT_PATH, daemon).await?;

    // Single-instance guarantee via D-Bus well-known name.
    match conn.request_name(DAEMON_BUS_NAME).await {
        Ok(_) => info!("winclipd acquired D-Bus name {DAEMON_BUS_NAME}"),
        Err(e) => {
            warn!("Another winclipd instance already owns {DAEMON_BUS_NAME} ({e}); exiting.");
            return Ok(());
        }
    }

    if !args.no_x11_watcher {
        let st = state.clone();
        let dbus_conn = conn.clone();
        let rt = tokio::runtime::Handle::current();
        std::thread::Builder::new()
            .name("x11-clipboard-watcher".into())
            .spawn(move || {
                watcher_x11::run_x11_watcher(st, dbus_conn, rt);
            })?;
    }

    if !args.no_wayland_watcher {
        let st = state.clone();
        let dbus_conn = conn.clone();
        tokio::spawn(async move {
            watcher_wayland::run_wayland_watcher(st, dbus_conn).await;
        });
    }

    info!("winclipd is running (SQLite WAL persistence active)");

    // Run until SIGINT or SIGTERM.
    let mut sigterm = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    tokio::select! {
        _ = tokio::signal::ctrl_c() => info!("Received SIGINT, shutting down winclipd"),
        _ = sigterm.recv() => info!("Received SIGTERM, shutting down winclipd"),
    }

    Ok(())
}
