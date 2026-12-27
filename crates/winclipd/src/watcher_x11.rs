use crate::dbus_service::{emit_history_changed, DaemonState};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tracing::{debug, info, warn};
use winclip_core::ContentKind;
use winclip_core::IngestPayload;
use x11rb::connection::Connection;
use x11rb::protocol::xfixes::{self, ConnectionExt as XFixesExt, SelectionEventMask};
use x11rb::protocol::xproto::{
    Atom, AtomEnum, ConnectionExt as XProtoExt, CreateWindowAux, EventMask, Property, WindowClass,
};
use x11rb::protocol::Event;
use x11rb::rust_connection::RustConnection;
use zbus::Connection as DbusConnection;

struct Atoms {
    clipboard: Atom,
    targets: Atom,
    utf8_string: Atom,
    text_plain_utf8: Atom,
    text_html: Atom,
    text_uri_list: Atom,
    image_png: Atom,
    image_jpeg: Atom,
    image_webp: Atom,
    image_bmp: Atom,
    incr: Atom,
    property: Atom,
    kde_password_hint: Atom,
    nspasteboard_concealed: Atom,
    net_active_window: Atom,
    wm_class: Atom,
}

impl Atoms {
    fn intern(conn: &RustConnection) -> Option<Self> {
        let a = |name: &[u8]| -> Option<Atom> {
            conn.intern_atom(false, name).ok()?.reply().ok().map(|r| r.atom)
        };
        Some(Self {
            clipboard: a(b"CLIPBOARD")?,
            targets: a(b"TARGETS")?,
            utf8_string: a(b"UTF8_STRING")?,
            text_plain_utf8: a(b"text/plain;charset=utf-8")?,
            text_html: a(b"text/html")?,
            text_uri_list: a(b"text/uri-list")?,
            image_png: a(b"image/png")?,
            image_jpeg: a(b"image/jpeg")?,
            image_webp: a(b"image/webp")?,
            image_bmp: a(b"image/bmp")?,
            incr: a(b"INCR")?,
            property: a(b"WINCLIP_SEL_DATA")?,
            kde_password_hint: a(b"x-kde-passwordManagerHint")?,
            nspasteboard_concealed: a(b"application/x-nspasteboard-concealed")?,
            net_active_window: a(b"_NET_ACTIVE_WINDOW")?,
            wm_class: a(b"WM_CLASS")?,
        })
    }
}

/// Pure Rust event-driven XFixes clipboard monitor.
/// Works on native X11 AND on GNOME Wayland via Mutter's XWayland clipboard bridge!
/// Yields automatically when the native GNOME Shell extension is sending heartbeats.
pub fn run_x11_watcher(
    state: Arc<DaemonState>,
    dbus_conn: DbusConnection,
    rt: tokio::runtime::Handle,
) {
    loop {
        match run_x11_loop(&state, &dbus_conn, &rt) {
            Ok(()) => break,
            Err(e) => {
                warn!("X11/XWayland clipboard watcher disconnected ({e}); retrying in 3s");
                std::thread::sleep(Duration::from_secs(3));
            }
        }
    }
}

fn run_x11_loop(
    state: &Arc<DaemonState>,
    dbus_conn: &DbusConnection,
    rt: &tokio::runtime::Handle,
) -> anyhow::Result<()> {
    let (conn, screen_num) = RustConnection::connect(None)?;
    let root = conn.setup().roots[screen_num].root;

    // Initialize XFixes extension (required before select_selection_input).
    let version = conn.xfixes_query_version(5, 0)?.reply()?;
    info!(
        "X11/XWayland XFixes watcher active (v{}.{})",
        version.major_version, version.minor_version
    );

    let atoms = Atoms::intern(&conn)
        .ok_or_else(|| anyhow::anyhow!("Failed to intern X11 clipboard atoms"))?;

    // Create an invisible helper window to receive SelectionNotify transfers.
    let win = conn.generate_id()?;
    conn.create_window(
        x11rb::COPY_DEPTH_FROM_PARENT,
        win,
        root,
        0,
        0,
        1,
        1,
        0,
        WindowClass::INPUT_OUTPUT,
        0,
        &CreateWindowAux::new().event_mask(EventMask::PROPERTY_CHANGE),
    )?;

    conn.xfixes_select_selection_input(
        root,
        atoms.clipboard,
        SelectionEventMask::SET_SELECTION_OWNER,
    )?;
    conn.flush()?;

    // Perform an initial one-time capture of whatever is currently on the clipboard (if enabled)
    // so starting the daemon immediately remembers the current clipboard.
    if !state.is_gnome_ext_active() {
        if let Some(payload) = capture_clipboard(&conn, root, win, &atoms) {
            if state.ingest_payload(payload).is_some() {
                let c = dbus_conn.clone();
                rt.spawn(async move {
                    emit_history_changed(&c).await;
                });
            }
        }
    }

    let mut last_event = Instant::now() - Duration::from_secs(1);

    loop {
        let ev = conn.wait_for_event()?;
        if let Event::XfixesSelectionNotify(sev) = ev {
            if sev.selection != atoms.clipboard {
                continue;
            }
            if sev.subtype != xfixes::SelectionEvent::SET_SELECTION_OWNER {
                continue;
            }
            if sev.owner == x11rb::NONE || sev.owner == win {
                continue;
            }

            // Debounce tiny burst notifications (e.g. some browsers set selection twice within 25ms)
            if last_event.elapsed() < Duration::from_millis(40) {
                continue;
            }
            last_event = Instant::now();

            // Yield to native GNOME Shell extension when active so we never double-ingest.
            if state.is_gnome_ext_active() {
                debug!("GNOME extension active; XFixes yielding");
                continue;
            }

            if !state.current_settings().history_enabled {
                continue;
            }

            // Small settle delay for slow XWayland bridges (e.g. Chromium images)
            std::thread::sleep(Duration::from_millis(30));

            if let Some(payload) = capture_clipboard(&conn, root, win, &atoms) {
                if state.ingest_payload(payload).is_some() {
                    let c = dbus_conn.clone();
                    rt.spawn(async move {
                        emit_history_changed(&c).await;
                    });
                }
            }
        }
    }
}

fn capture_clipboard(
    conn: &RustConnection,
    root: u32,
    win: u32,
    atoms: &Atoms,
) -> Option<IngestPayload> {
    let target_bytes = request_selection(conn, win, atoms, atoms.targets)?;
    let targets: Vec<Atom> = target_bytes
        .chunks_exact(4)
        .map(|c| u32::from_ne_bytes([c[0], c[1], c[2], c[3]]))
        .collect();

    if targets.is_empty() {
        return None;
    }

    // Password-manager hint check (KeePassXC, Bitwarden, etc.)
    if targets.contains(&atoms.kde_password_hint)
        || targets.contains(&atoms.nspasteboard_concealed)
    {
        debug!("Sensitive clipboard hint detected; ignoring");
        return None;
    }

    let source_app = get_active_window_class(conn, root, atoms);

    // 1. Files (URI list)
    if targets.contains(&atoms.text_uri_list) {
        if let Some(bytes) = request_selection(conn, win, atoms, atoms.text_uri_list) {
            if let Ok(s) = String::from_utf8(bytes) {
                if !s.trim().is_empty() {
                    return Some(IngestPayload {
                        kind: ContentKind::Files,
                        text: Some(s),
                        html: None,
                        mime_type: "text/uri-list".into(),
                        raw_bytes: None,
                        source_app,
                    });
                }
            }
        }
    }

    // 2. Images (PNG preferred, then JPEG/WebP/BMP)
    let image_candidates = [
        (atoms.image_png, "image/png"),
        (atoms.image_jpeg, "image/jpeg"),
        (atoms.image_webp, "image/webp"),
        (atoms.image_bmp, "image/bmp"),
    ];
    for (atom, mime) in image_candidates {
        if targets.contains(&atom) {
            if let Some(bytes) = request_selection(conn, win, atoms, atom) {
                if !bytes.is_empty() {
                    return Some(IngestPayload {
                        kind: ContentKind::Image,
                        text: None,
                        html: None,
                        mime_type: mime.into(),
                        raw_bytes: Some(bytes),
                        source_app,
                    });
                }
            }
        }
    }

    // 3. Text (+ optional HTML for Rich Text + Windows "Paste as text" support)
    let text_atom = if targets.contains(&atoms.utf8_string) {
        Some(atoms.utf8_string)
    } else if targets.contains(&atoms.text_plain_utf8) {
        Some(atoms.text_plain_utf8)
    } else if targets.contains(&(AtomEnum::STRING.into())) {
        Some(AtomEnum::STRING.into())
    } else {
        None
    }?;

    let text_bytes = request_selection(conn, win, atoms, text_atom)?;
    let text = String::from_utf8_lossy(&text_bytes).to_string();
    if text.trim().is_empty() {
        return None;
    }

    let html = if targets.contains(&atoms.text_html) {
        request_selection(conn, win, atoms, atoms.text_html)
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
        source_app,
    })
}

fn request_selection(
    conn: &RustConnection,
    win: u32,
    atoms: &Atoms,
    target: Atom,
) -> Option<Vec<u8>> {
    let _ = conn.delete_property(win, atoms.property);
    conn.convert_selection(
        win,
        atoms.clipboard,
        target,
        atoms.property,
        x11rb::CURRENT_TIME,
    )
    .ok()?;
    conn.flush().ok()?;

    let deadline = Instant::now() + Duration::from_millis(1200);
    while Instant::now() < deadline {
        if let Ok(Some(ev)) = conn.poll_for_event() {
            if let Event::SelectionNotify(sn) = ev {
                if sn.selection == atoms.clipboard && sn.target == target {
                    if sn.property == x11rb::NONE {
                        return None;
                    }
                    let reply = conn
                        .get_property(true, win, atoms.property, AtomEnum::ANY, 0, u32::MAX / 4)
                        .ok()?
                        .reply()
                        .ok()?;

                    if reply.type_ == atoms.incr {
                        return read_incr_selection(conn, win, atoms);
                    }
                    return Some(reply.value);
                }
            }
        } else {
            std::thread::sleep(Duration::from_millis(4));
        }
    }
    None
}

fn read_incr_selection(conn: &RustConnection, win: u32, atoms: &Atoms) -> Option<Vec<u8>> {
    let mut data = Vec::new();
    let deadline = Instant::now() + Duration::from_secs(4);
    while Instant::now() < deadline {
        if let Ok(Some(ev)) = conn.poll_for_event() {
            if let Event::PropertyNotify(pn) = ev {
                if pn.window == win
                    && pn.atom == atoms.property
                    && pn.state == Property::NEW_VALUE
                {
                    let reply = conn
                        .get_property(true, win, atoms.property, AtomEnum::ANY, 0, u32::MAX / 4)
                        .ok()?
                        .reply()
                        .ok()?;
                    if reply.value.is_empty() {
                        return Some(data);
                    }
                    data.extend_from_slice(&reply.value);
                    // Cap INCR transfer at 32 MB to stay safe
                    if data.len() > 32 * 1024 * 1024 {
                        return None;
                    }
                }
            }
        } else {
            std::thread::sleep(Duration::from_millis(2));
        }
    }
    if data.is_empty() {
        None
    } else {
        Some(data)
    }
}

fn get_active_window_class(conn: &RustConnection, root: u32, atoms: &Atoms) -> Option<String> {
    let reply = conn
        .get_property(false, root, atoms.net_active_window, AtomEnum::WINDOW, 0, 1)
        .ok()?
        .reply()
        .ok()?;
    let active_win = reply.value32()?.next()?;
    if active_win == 0 {
        return None;
    }
    let cls = conn
        .get_property(false, active_win, atoms.wm_class, AtomEnum::STRING, 0, 128)
        .ok()?
        .reply()
        .ok()?;
    let raw = String::from_utf8_lossy(&cls.value);
    let parts: Vec<&str> = raw.split('\0').filter(|s| !s.is_empty()).collect();
    parts.last().map(|s| s.to_string())
}
