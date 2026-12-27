use crate::dbus_service::{emit_history_changed, DaemonState};
use std::process::Stdio;
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tracing::{debug, info};
use winclip_core::{ContentKind, IngestPayload};
use zbus::Connection;

/// Optional Wayland `wl-paste --watch` backend for wlroots / Hyprland / Sway / KDE compositors
/// that implement `zwlr_data_control_v1` or `ext_data_control_v1`.
/// On GNOME 46 Wayland (which doesn't expose data-control), this cleanly detects the
/// compositor limitation on startup and steps aside for the GNOME extension + XWayland bridge.
pub async fn run_wayland_watcher(state: Arc<DaemonState>, dbus_conn: Connection) {
    if std::env::var("WAYLAND_DISPLAY").is_err() {
        return;
    }

    let Ok(mut child) = Command::new("wl-paste")
        .args(["--watch", "echo", "WINCLIP_TICK"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    else {
        debug!("wl-paste not found; skipping Wayland data-control watcher");
        return;
    };

    let Some(stdout) = child.stdout.take() else {
        return;
    };
    let mut lines = BufReader::new(stdout).lines();

    // Wait briefly to see if wl-paste immediately exits with unsupported protocol error (e.g. GNOME)
    let first = tokio::select! {
        line = lines.next_line() => line,
        status = child.wait() => {
            debug!("wl-paste --watch not supported on this compositor ({status:?}); using GNOME extension / XFixes");
            return;
        }
    };

    if matches!(first, Ok(None) | Err(_)) {
        debug!("wl-paste --watch exited immediately (compositor lacks data-control)");
        return;
    }

    info!("Wayland data-control watcher active (wl-paste --watch)");

    loop {
        if !state.is_gnome_ext_active() && state.current_settings().history_enabled {
            if let Some(payload) = capture_via_wl_paste().await {
                if state.ingest_payload(payload).is_some() {
                    emit_history_changed(&dbus_conn).await;
                }
            }
        }

        match lines.next_line().await {
            Ok(Some(_)) => {}
            _ => break,
        }
    }
}

async fn capture_via_wl_paste() -> Option<IngestPayload> {
    let types_out = Command::new("wl-paste")
        .arg("--list-types")
        .output()
        .await
        .ok()?;
    if !types_out.status.success() {
        return None;
    }
    let types_str = String::from_utf8_lossy(&types_out.stdout);
    let mimes: Vec<&str> = types_str.lines().map(str::trim).collect();

    if mimes.iter().any(|m| {
        m.eq_ignore_ascii_case("x-kde-passwordManagerHint")
            || m.eq_ignore_ascii_case("application/x-nspasteboard-concealed")
    }) {
        return None;
    }

    if mimes.contains(&"text/uri-list") {
        if let Some(b) = wl_paste_type("text/uri-list").await {
            let s = String::from_utf8_lossy(&b).to_string();
            if !s.trim().is_empty() {
                return Some(IngestPayload {
                    kind: ContentKind::Files,
                    text: Some(s),
                    html: None,
                    mime_type: "text/uri-list".into(),
                    raw_bytes: None,
                    source_app: None,
                });
            }
        }
    }

    for mime in ["image/png", "image/jpeg", "image/webp", "image/bmp"] {
        if mimes.contains(&mime) {
            if let Some(b) = wl_paste_type(mime).await {
                if !b.is_empty() {
                    return Some(IngestPayload {
                        kind: ContentKind::Image,
                        text: None,
                        html: None,
                        mime_type: mime.into(),
                        raw_bytes: Some(b),
                        source_app: None,
                    });
                }
            }
        }
    }

    let text_bytes = wl_paste_type("text/plain;charset=utf-8")
        .await
        .or(wl_paste_type("text/plain").await)?;
    let text = String::from_utf8_lossy(&text_bytes).to_string();
    if text.trim().is_empty() {
        return None;
    }

    let html = if mimes.contains(&"text/html") {
        wl_paste_type("text/html")
            .await
            .map(|b| String::from_utf8_lossy(&b).to_string())
            .filter(|h| !h.trim().is_empty())
    } else {
        None
    };

    Some(IngestPayload {
        kind: if html.is_some() {
            ContentKind::RichText
        } else {
            ContentKind::Text
        },
        text: Some(text),
        html,
        mime_type: "text/plain;charset=utf-8".into(),
        raw_bytes: None,
        source_app: None,
    })
}

async fn wl_paste_type(mime: &str) -> Option<Vec<u8>> {
    let out = Command::new("wl-paste")
        .args(["--no-newline", "--type", mime])
        .output()
        .await
        .ok()?;
    if out.status.success() {
        Some(out.stdout)
    } else {
        None
    }
}
