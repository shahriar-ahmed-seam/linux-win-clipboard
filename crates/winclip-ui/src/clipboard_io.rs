use crate::daemon_client::DaemonClient;
use std::fs;
use std::io::Write;
use std::process::{Command, Stdio};
use winclip_core::{ClipboardItem, ContentKind};

/// Put a clipboard history item onto the live system clipboard, preserving full MIME types:
/// - RichText: sets BOTH `text/html` and `text/plain;charset=utf-8` unless `plain_only == true` ("Paste as text"!).
/// - Text / Color: sets `text/plain;charset=utf-8`.
/// - Image: sets `image/png` from the persistent blob on disk.
/// - Files: sets `text/uri-list` + plain text fallback.
///
/// Uses GTK3 Clipboard directly (works natively on Wayland & X11 while our resident process stays alive!)
/// AND mirrors via `wl-copy` / `xclip` as a resilience safeguard.
pub fn write_item_to_clipboard(
    item: &ClipboardItem,
    plain_only: bool,
    daemon: &DaemonClient,
) {
    // Tell winclipd to ignore the immediate self-paste echo so we don't duplicate
    daemon.mark_self_paste(&item.content_hash);

    let clipboard = gtk::Clipboard::get(&gdk::SELECTION_CLIPBOARD);

    match item.kind {
        ContentKind::Image => {
            if let Some(ref path) = item.blob_path {
                if let Ok(bytes) = fs::read(path) {
                    set_multi_mime_gtk(&clipboard, vec![("image/png", bytes.clone())]);
                    spawn_wl_copy("image/png", bytes);
                }
            }
        }
        ContentKind::Files => {
            let uris = item.text_content.clone().unwrap_or_default();
            if !uris.is_empty() {
                set_multi_mime_gtk(&clipboard, vec![
                    ("text/uri-list", uris.as_bytes().to_vec()),
                    ("text/plain;charset=utf-8", uris.as_bytes().to_vec()),
                    ("UTF8_STRING", uris.as_bytes().to_vec()),
                ]);
                spawn_wl_copy("text/uri-list", uris.into_bytes());
            }
        }
        ContentKind::RichText => {
            let plain = item.text_content.clone().unwrap_or_default();
            if plain_only {
                clipboard.set_text(&plain);
                clipboard.store();
                spawn_wl_copy("text/plain;charset=utf-8", plain.into_bytes());
            } else if let Some(ref html) = item.html_content {
                set_multi_mime_gtk(&clipboard, vec![
                    ("text/html", html.as_bytes().to_vec()),
                    ("text/plain;charset=utf-8", plain.as_bytes().to_vec()),
                    ("UTF8_STRING", plain.as_bytes().to_vec()),
                    ("text/plain", plain.as_bytes().to_vec()),
                ]);
                // Note: gtk::Clipboard stays alive in our resident process and serves both text/html and text/plain!
            } else {
                clipboard.set_text(&plain);
                clipboard.store();
                spawn_wl_copy("text/plain;charset=utf-8", plain.into_bytes());
            }
        }
        ContentKind::Text | ContentKind::Color => {
            let text = item.text_content.clone().unwrap_or_default();
            clipboard.set_text(&text);
            clipboard.store();
            spawn_wl_copy("text/plain;charset=utf-8", text.into_bytes());
        }
    }
}

/// Put a plain text snippet (emoji, kaomoji, symbol, GIF URL) on the clipboard.
pub fn write_plain_text(text: &str, daemon: &DaemonClient) {
    let hash = blake3::hash(format!("text:{text}").as_bytes())
        .to_hex()
        .to_string();
    daemon.mark_self_paste(&hash);

    let clipboard = gtk::Clipboard::get(&gdk::SELECTION_CLIPBOARD);
    clipboard.set_text(text);
    clipboard.store();
    spawn_wl_copy("text/plain;charset=utf-8", text.as_bytes().to_vec());
}

/// Copy a cached GIF file as `image/gif` + `text/html` (`<img src="...">`) + `text/uri-list` + `text/plain` (URL).
pub fn write_gif_to_clipboard(path: &std::path::Path, url: &str, daemon: &DaemonClient) {
    let uri = format!("file://{}\r\n", path.to_string_lossy());
    let hash = blake3::hash(format!("files:{}", uri.trim()).as_bytes())
        .to_hex()
        .to_string();
    daemon.mark_self_paste(&hash);

    let escaped = url.replace('"', "&quot;");
    let html = format!("<img src=\"{escaped}\" alt=\"GIF\">");

    let clipboard = gtk::Clipboard::get(&gdk::SELECTION_CLIPBOARD);
    let mut payloads: Vec<(&'static str, Vec<u8>)> = vec![
        ("text/html", html.into_bytes()),
        ("text/uri-list", uri.as_bytes().to_vec()),
        ("text/plain;charset=utf-8", url.as_bytes().to_vec()),
        ("UTF8_STRING", url.as_bytes().to_vec()),
    ];
    if let Ok(gif_bytes) = fs::read(path) {
        payloads.insert(0, ("image/gif", gif_bytes));
    }
    set_multi_mime_gtk(&clipboard, payloads);
}

fn set_multi_mime_gtk(clipboard: &gtk::Clipboard, mimes: Vec<(&'static str, Vec<u8>)>) {
    let targets: Vec<gtk::TargetEntry> = mimes
        .iter()
        .enumerate()
        .map(|(i, (mime, _))| gtk::TargetEntry::new(mime, gtk::TargetFlags::empty(), i as u32))
        .collect();

    clipboard.set_with_data(&targets, move |_cb, selection_data, info| {
        if let Some((mime, bytes)) = mimes.get(info as usize) {
            let atom = gdk::Atom::intern(mime);
            selection_data.set(&atom, 8, bytes);
        }
    });
}

fn spawn_wl_copy(mime: &str, data: Vec<u8>) {
    if std::env::var("WAYLAND_DISPLAY").is_err() {
        return;
    }
    let mime = mime.to_string();
    std::thread::spawn(move || {
        if let Ok(mut child) = Command::new("wl-copy")
            .args(["--type", &mime])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(&data);
            }
        }
    });
}
