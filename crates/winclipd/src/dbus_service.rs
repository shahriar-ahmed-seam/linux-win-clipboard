use crate::paste;
use crate::x11_clipboard_owner::MultiMimeClipboard;
use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::{FromRawFd, OwnedFd};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::task::JoinHandle;
use tracing::{debug, error, info, warn};
use winclip_core::data::emojis::{list_emojis, EmojiCategory};
use winclip_core::data::kaomoji::{list_kaomoji, KaomojiCategory};
use winclip_core::data::symbols::{list_symbols, SymbolCategory};
use winclip_core::gif::{download_cached_gif, fetch_gifs, resolve_gif_key};
use winclip_core::ipc::DAEMON_OBJECT_PATH;
use winclip_core::{
    ClipboardItem, ConfigStore, ContentKind, HistoryDb, IngestPayload, RecentKind, Settings,
};
use zbus::zvariant::OwnedFd as ZbusOwnedFd;
use zbus::{interface, object_server::SignalContext, Connection};

struct PendingIngest {
    source_app: Option<String>,
    max_bytes: usize,
    readers: HashMap<String, JoinHandle<Result<Vec<u8>, String>>>,
    created_at: Instant,
}

/// Tracks self-paste echo suppression, pending FD-passing ingests, and GNOME Shell extension presence.
pub struct DaemonState {
    pub db: Mutex<HistoryDb>,
    pub config_store: ConfigStore,
    pub settings: Mutex<Settings>,
    suppress_until: Mutex<Option<(String, Instant)>>,
    gnome_ext_heartbeat: Mutex<Option<Instant>>,
    pending_ingests: Mutex<HashMap<u64, PendingIngest>>,
    next_ingest_id: AtomicU64,
    pub multi_mime_clipboard: MultiMimeClipboard,
}

impl DaemonState {
    pub fn new(db: HistoryDb, config_store: ConfigStore) -> Self {
        let settings = config_store.load();

        // Optional stock-Windows behavior: clear unpinned items only if boot_id changed
        // AND user enabled `clear_unpinned_on_boot` (default is false = "never forgets").
        if settings.clear_unpinned_on_boot {
            if let Ok(boot_id) = std::fs::read_to_string("/proc/sys/kernel/random/boot_id") {
                let boot_id = boot_id.trim();
                if let Ok(data_dir) = ConfigStore::data_dir() {
                    let sentinel = data_dir.join(".last_boot_id");
                    let prev = std::fs::read_to_string(&sentinel).unwrap_or_default();
                    if prev.trim() != boot_id {
                        let _ = db.clear_unpinned();
                        let _ = std::fs::write(&sentinel, boot_id);
                        info!("Cleared unpinned history on new boot (pinned items preserved)");
                    }
                }
            }
        }

        Self {
            db: Mutex::new(db),
            config_store,
            settings: Mutex::new(settings),
            suppress_until: Mutex::new(None),
            gnome_ext_heartbeat: Mutex::new(None),
            pending_ingests: Mutex::new(HashMap::new()),
            next_ingest_id: AtomicU64::new(1),
            multi_mime_clipboard: MultiMimeClipboard::start(),
        }
    }

    pub fn current_settings(&self) -> Settings {
        self.settings.lock().unwrap().clone()
    }

    pub fn record_gnome_ext_heartbeat(&self) {
        *self.gnome_ext_heartbeat.lock().unwrap() = Some(Instant::now());
    }

    pub fn is_gnome_ext_active(&self) -> bool {
        if let Some(ts) = *self.gnome_ext_heartbeat.lock().unwrap() {
            ts.elapsed() < Duration::from_secs(12)
        } else {
            false
        }
    }

    pub fn mark_self_paste(&self, content_hash: String) {
        *self.suppress_until.lock().unwrap() =
            Some((content_hash, Instant::now() + Duration::from_secs(3)));
    }

    fn is_app_excluded(&self, settings: &Settings, source_app: Option<&str>) -> bool {
        let Some(app) = source_app else {
            return false;
        };
        let app_lower = app.to_ascii_lowercase();
        if app_lower.contains("winclip") {
            return true;
        }
        settings
            .excluded_apps
            .iter()
            .any(|ex| !ex.trim().is_empty() && app_lower.contains(&ex.to_ascii_lowercase()))
    }

    fn is_suppressed(&self, payload: &IngestPayload) -> bool {
        let mut guard = self.suppress_until.lock().unwrap();
        let Some((ref suppressed_hash, deadline)) = *guard else {
            return false;
        };
        if Instant::now() > deadline {
            *guard = None;
            return false;
        }
        let candidate_hash = match payload.kind {
            ContentKind::Image => payload
                .raw_bytes
                .as_deref()
                .map(|b| blake3::hash(b).to_hex().to_string()),
            ContentKind::Files => payload.text.as_deref().map(|t| {
                blake3::hash(format!("files:{}", t.trim()).as_bytes())
                    .to_hex()
                    .to_string()
            }),
            ContentKind::Text | ContentKind::RichText | ContentKind::Color => {
                payload.text.as_deref().map(|t| {
                    blake3::hash(format!("text:{t}").as_bytes())
                        .to_hex()
                        .to_string()
                })
            }
        };

        if let Some(h) = candidate_hash {
            if &h == suppressed_hash {
                *guard = None;
                return true;
            }
        }
        false
    }

    pub fn ingest_payload(&self, payload: IngestPayload) -> Option<ClipboardItem> {
        let settings = self.current_settings();
        if !settings.history_enabled {
            debug!("Clipboard history disabled; ignoring capture");
            return None;
        }

        if settings.exclude_file_copies && payload.kind == ContentKind::Files {
            debug!("Skipping file copy (exclude_file_copies enabled)");
            return None;
        }

        if self.is_app_excluded(&settings, payload.source_app.as_deref()) {
            debug!("Skipping capture from excluded app: {:?}", payload.source_app);
            return None;
        }

        if self.is_suppressed(&payload) {
            debug!("Skipping self-pasted clipboard echo");
            return None;
        }

        let max_bytes = (settings.max_item_mb.max(1) as usize) * 1024 * 1024;
        let max_unpinned = settings.retention.max_unpinned();

        let db = self.db.lock().unwrap();
        match db.ingest(&payload, max_unpinned, max_bytes) {
            Ok(Some(item)) => {
                info!(
                    id = item.id,
                    kind = ?item.kind,
                    bytes = item.byte_size,
                    "Captured clipboard item"
                );
                Some(item)
            }
            Ok(None) => None,
            Err(e) => {
                warn!("Failed to ingest clipboard item: {e:#}");
                None
            }
        }
    }

    fn cleanup_stale_ingests(&self) {
        let mut map = self.pending_ingests.lock().unwrap();
        map.retain(|_, v| v.created_at.elapsed() < Duration::from_secs(10));
    }
}

/// Create a CLOEXEC Unix pipe `(read_end, write_end)`.
fn create_cloexec_pipe() -> std::io::Result<(OwnedFd, OwnedFd)> {
    let mut fds = [0 as libc::c_int; 2];
    let rc = unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_CLOEXEC) };
    if rc != 0 {
        return Err(std::io::Error::last_os_error());
    }
    let read_fd = unsafe { OwnedFd::from_raw_fd(fds[0]) };
    let write_fd = unsafe { OwnedFd::from_raw_fd(fds[1]) };
    Ok((read_fd, write_fd))
}

/// Choose only canonical Windows-compatible MIME types to pull (prevents render storms!).
fn select_canonical_mimes(offered: &[String], exclude_files: bool) -> Vec<String> {
    let has = |m: &str| offered.iter().any(|x| x == m);

    // File manager copies (Windows CF_HDROP): skip history if exclude_files is true
    let is_file_offer = has("text/uri-list")
        || has("x-special/gnome-copied-files")
        || has("application/vnd.portal.filetransfer");
    if is_file_offer {
        if exclude_files {
            return Vec::new();
        }
        if has("text/uri-list") {
            return vec!["text/uri-list".to_string()];
        }
        return Vec::new();
    }

    // Images: pick ONE in priority order (never trigger multiple encodings of one screenshot!)
    for img_mime in ["image/png", "image/bmp", "image/jpeg", "image/webp"] {
        if has(img_mime) {
            return vec![img_mime.to_string()];
        }
    }

    // Text + optional HTML (multi-payload entry for rich formatting + "Paste as text")
    let text_mime = ["text/plain;charset=utf-8", "UTF8_STRING", "text/plain"]
        .into_iter()
        .find(|m| has(m));
    if let Some(tm) = text_mime {
        let mut out = vec![tm.to_string()];
        if has("text/html") {
            out.push("text/html".to_string());
        }
        return out;
    }

    Vec::new()
}

pub async fn emit_history_changed(conn: &Connection) {
    if let Ok(iface_ref) = conn
        .object_server()
        .interface::<_, WinClipDaemon>(DAEMON_OBJECT_PATH)
        .await
    {
        if let Err(e) = WinClipDaemon::history_changed(iface_ref.signal_context()).await {
            error!("Failed to emit HistoryChanged signal: {e}");
        }
    }
}

pub struct WinClipDaemon {
    state: Arc<DaemonState>,
}

impl WinClipDaemon {
    pub fn new(state: Arc<DaemonState>) -> Self {
        Self { state }
    }
}

#[interface(name = "io.github.winclip.Daemon")]
impl WinClipDaemon {
    async fn ping(&self) -> String {
        "ok".to_string()
    }

    async fn notify_gnome_extension_heartbeat(&self) {
        self.state.record_gnome_ext_heartbeat();
    }

    /// Zero-Copy D-Bus + Unix FD-Passing Ingest Step 1:
    /// GNOME Shell sends `(source_app, offered_mimes, sensitive)`.
    /// Rust returns `(ingest_id, map<mime, write_fd>)` for ONLY the canonical MIMEs it wants.
    /// Zero payload bytes ever touch GJS strings or GC heap!
    async fn begin_ingest(
        &self,
        source_app: String,
        offered_mimes: Vec<String>,
        sensitive: bool,
    ) -> (u64, HashMap<String, ZbusOwnedFd>) {
        self.state.record_gnome_ext_heartbeat();
        self.state.cleanup_stale_ingests();

        let settings = self.state.current_settings();
        if !settings.history_enabled {
            return (0, HashMap::new());
        }
        if sensitive && settings.ignore_password_managers {
            debug!("BeginIngest: sensitive hint present, ignoring");
            return (0, HashMap::new());
        }
        let app_opt = if source_app.trim().is_empty() {
            None
        } else {
            Some(source_app.as_str())
        };
        if self.state.is_app_excluded(&settings, app_opt) {
            debug!("BeginIngest: excluded app {source_app}");
            return (0, HashMap::new());
        }

        let wanted = select_canonical_mimes(&offered_mimes, settings.exclude_file_copies);
        if wanted.is_empty() {
            return (0, HashMap::new());
        }

        let max_bytes = (settings.max_item_mb.max(1) as usize) * 1024 * 1024;
        let ingest_id = self.state.next_ingest_id.fetch_add(1, Ordering::Relaxed);
        let mut write_fds: HashMap<String, ZbusOwnedFd> = HashMap::new();
        let mut readers: HashMap<String, JoinHandle<Result<Vec<u8>, String>>> = HashMap::new();

        for mime in wanted {
            let Ok((read_fd, write_fd)) = create_cloexec_pipe() else {
                continue;
            };
            let limit = max_bytes;
            let handle = tokio::task::spawn_blocking(move || {
                let mut file = File::from(read_fd);
                let mut buf = Vec::new();
                let mut chunk = [0u8; 65536];
                loop {
                    match file.read(&mut chunk) {
                        Ok(0) => break,
                        Ok(n) => {
                            if buf.len() + n > limit {
                                return Err(format!("payload exceeds {} byte cap", limit));
                            }
                            buf.extend_from_slice(&chunk[..n]);
                        }
                        Err(e) => return Err(e.to_string()),
                    }
                }
                Ok(buf)
            });
            readers.insert(mime.clone(), handle);
            write_fds.insert(mime, ZbusOwnedFd::from(write_fd));
        }

        if write_fds.is_empty() {
            return (0, HashMap::new());
        }

        self.state.pending_ingests.lock().unwrap().insert(
            ingest_id,
            PendingIngest {
                source_app: app_opt.map(String::from),
                max_bytes,
                readers,
                created_at: Instant::now(),
            },
        );

        (ingest_id, write_fds)
    }

    /// Zero-Copy D-Bus + Unix FD-Passing Ingest Step 2:
    /// GNOME Shell notifies Rust that `transfer_async` completed for all pipes.
    /// Returns `(entry_id, canonical_mimes)` so GNOME Shell can reclaim if the source app closes!
    async fn commit_ingest(
        &self,
        #[zbus(signal_context)] ctxt: SignalContext<'_>,
        ingest_id: u64,
        statuses: HashMap<String, u32>,
    ) -> (i64, Vec<String>) {
        let Some(pending) = self.state.pending_ingests.lock().unwrap().remove(&ingest_id) else {
            return (0, Vec::new());
        };

        let mut buffers: HashMap<String, Vec<u8>> = HashMap::new();
        for (mime, handle) in pending.readers {
            let status_ok = statuses.get(&mime).copied().unwrap_or(0) == 0;
            if !status_ok {
                handle.abort();
                continue;
            }
            match tokio::time::timeout(Duration::from_secs(2), handle).await {
                Ok(Ok(Ok(bytes))) if !bytes.is_empty() && bytes.len() <= pending.max_bytes => {
                    buffers.insert(mime, bytes);
                }
                Ok(Ok(Err(reason))) => {
                    debug!("Pipe transfer rejected for {mime}: {reason}");
                }
                _ => {
                    debug!("Pipe transfer timed out or empty for {mime}");
                }
            }
        }

        if buffers.is_empty() {
            return (0, Vec::new());
        }

        let payload = if let Some(uri_bytes) = buffers.remove("text/uri-list") {
            IngestPayload {
                kind: ContentKind::Files,
                text: Some(String::from_utf8_lossy(&uri_bytes).to_string()),
                html: None,
                mime_type: "text/uri-list".to_string(),
                raw_bytes: None,
                source_app: pending.source_app,
            }
        } else if let Some((img_mime, img_bytes)) = ["image/png", "image/bmp", "image/jpeg", "image/webp"]
            .into_iter()
            .find_map(|m| buffers.remove(m).map(|b| (m, b)))
        {
            IngestPayload {
                kind: ContentKind::Image,
                text: None,
                html: None,
                mime_type: img_mime.to_string(),
                raw_bytes: Some(img_bytes),
                source_app: pending.source_app,
            }
        } else if let Some(text_bytes) = ["text/plain;charset=utf-8", "UTF8_STRING", "text/plain"]
            .into_iter()
            .find_map(|m| buffers.remove(m))
        {
            let text = String::from_utf8_lossy(&text_bytes).to_string();
            let html = buffers
                .remove("text/html")
                .map(|b| String::from_utf8_lossy(&b).to_string())
                .filter(|h| !h.trim().is_empty());
            IngestPayload {
                kind: if html.is_some() {
                    ContentKind::RichText
                } else {
                    ContentKind::Text
                },
                text: Some(text),
                html,
                mime_type: "text/plain;charset=utf-8".to_string(),
                raw_bytes: None,
                source_app: pending.source_app,
            }
        } else {
            return (0, Vec::new());
        };

        if let Some(item) = self.state.ingest_payload(payload) {
            let mimes = item.offered_mimes(false);
            let id = item.id;
            let _ = Self::history_changed(&ctxt).await;
            (id, mimes)
        } else {
            (0, Vec::new())
        }
    }

    /// Zero-Copy Delayed-Rendering Payload Streamer for `LazyRustSelectionSource`:
    /// Returns a read-end FD streaming the requested MIME payload for `entry_id`.
    async fn open_payload(&self, entry_id: i64, mime: String) -> zbus::fdo::Result<ZbusOwnedFd> {
        let item_opt = self
            .state
            .db
            .lock()
            .unwrap()
            .get_by_id(entry_id)
            .ok()
            .flatten();

        let (read_fd, write_fd) = create_cloexec_pipe()
            .map_err(|e| zbus::fdo::Error::Failed(format!("pipe2 failed: {e}")))?;

        let bytes: Vec<u8> = match item_opt {
            Some(item) => {
                if mime.starts_with("image/") {
                    item.blob_path
                        .as_deref()
                        .and_then(|p| std::fs::read(p).ok())
                        .unwrap_or_default()
                } else if mime == "text/html" {
                    item.html_content
                        .or(item.text_content)
                        .unwrap_or_default()
                        .into_bytes()
                } else {
                    item.text_content.unwrap_or_default().into_bytes()
                }
            }
            None => Vec::new(),
        };

        // Stream payload on a blocking thread so D-Bus returns the FD immediately without blocking on large buffers
        tokio::task::spawn_blocking(move || {
            let mut f = File::from(write_fd);
            let _ = f.write_all(&bytes);
        });

        Ok(ZbusOwnedFd::from(read_fd))
    }

    /// Set system clipboard with ALL MIME formats simultaneously via X11/XWayland bridge
    /// (e.g. BOTH `text/html` + `text/plain;charset=utf-8` + `UTF8_STRING` so rich editors get HTML
    /// while plain-text boxes and terminals get clean text).
    async fn set_clipboard_multi_mime(&self, entry_id: i64, plain_only: bool) -> bool {
        let item_opt = self
            .state
            .db
            .lock()
            .unwrap()
            .get_by_id(entry_id)
            .ok()
            .flatten();
        let Some(item) = item_opt else {
            return false;
        };

        self.state.mark_self_paste(item.content_hash.clone());
        let mut offers: Vec<(String, Vec<u8>)> = Vec::new();

        match item.kind {
            ContentKind::Image => {
                if let Some(ref p) = item.blob_path {
                    if let Ok(bytes) = std::fs::read(p) {
                        offers.push(("image/png".into(), bytes));
                    }
                }
            }
            ContentKind::Files => {
                let text = item.text_content.unwrap_or_default();
                if !plain_only {
                    offers.push(("text/uri-list".into(), text.as_bytes().to_vec()));
                }
                offers.push(("text/plain;charset=utf-8".into(), text.as_bytes().to_vec()));
                offers.push(("UTF8_STRING".into(), text.as_bytes().to_vec()));
                offers.push(("STRING".into(), text.as_bytes().to_vec()));
            }
            ContentKind::RichText => {
                let plain = item.text_content.unwrap_or_default();
                if !plain_only {
                    if let Some(html) = item.html_content {
                        offers.push(("text/html".into(), html.into_bytes()));
                    }
                }
                offers.push(("text/plain;charset=utf-8".into(), plain.as_bytes().to_vec()));
                offers.push(("UTF8_STRING".into(), plain.as_bytes().to_vec()));
                offers.push(("text/plain".into(), plain.as_bytes().to_vec()));
                offers.push(("STRING".into(), plain.as_bytes().to_vec()));
            }
            ContentKind::Text | ContentKind::Color => {
                let plain = item.text_content.unwrap_or_default();
                offers.push(("text/plain;charset=utf-8".into(), plain.as_bytes().to_vec()));
                offers.push(("UTF8_STRING".into(), plain.as_bytes().to_vec()));
                offers.push(("text/plain".into(), plain.as_bytes().to_vec()));
                offers.push(("STRING".into(), plain.as_bytes().to_vec()));
            }
        }

        if offers.is_empty() {
            return false;
        }
        self.state.multi_mime_clipboard.set_offer(offers)
    }

    /// Set clipboard for a GIF offering `image/gif` (raw bytes) + `text/html` (`<img src="...">`) + `text/plain` (URL).
    async fn set_clipboard_gif(&self, local_path: String, url: String) -> bool {
        let mut offers: Vec<(String, Vec<u8>)> = Vec::new();
        if !local_path.trim().is_empty() {
            if let Ok(bytes) = std::fs::read(&local_path) {
                if !bytes.is_empty() {
                    offers.push(("image/gif".into(), bytes));
                    let uri = format!("file://{local_path}\r\n");
                    offers.push(("text/uri-list".into(), uri.into_bytes()));
                }
            }
        }
        if !url.trim().is_empty() {
            let escaped = url.replace('"', "&quot;");
            let html = format!("<img src=\"{escaped}\" alt=\"GIF\">");
            offers.push(("text/html".into(), html.into_bytes()));
            offers.push(("text/plain;charset=utf-8".into(), url.as_bytes().to_vec()));
            offers.push(("UTF8_STRING".into(), url.as_bytes().to_vec()));
            offers.push(("text/plain".into(), url.as_bytes().to_vec()));
        }
        if offers.is_empty() {
            return false;
        }
        self.state.multi_mime_clipboard.set_offer(offers)
    }

    /// Return offered MIME list for a stored entry (`plain_only = true` for Shift+Click / Paste as text).
    async fn get_offered_mimes(&self, entry_id: i64, plain_only: bool) -> Vec<String> {
        let item_opt = self
            .state
            .db
            .lock()
            .unwrap()
            .get_by_id(entry_id)
            .ok()
            .flatten();
        item_opt
            .map(|i| i.offered_mimes(plain_only))
            .unwrap_or_default()
    }

    async fn list_items(&self, query: String, limit: u32, offset: u32) -> String {
        let db = self.state.db.lock().unwrap();
        match db.list(&query, limit as usize, offset as usize) {
            Ok(items) => serde_json::to_string(&items).unwrap_or_else(|_| "[]".to_string()),
            Err(e) => {
                error!("list_items failed: {e:#}");
                "[]".to_string()
            }
        }
    }

    async fn get_item(&self, id: i64) -> String {
        let db = self.state.db.lock().unwrap();
        match db.get_by_id(id) {
            Ok(item) => serde_json::to_string(&item).unwrap_or_else(|_| "null".to_string()),
            Err(_) => "null".to_string(),
        }
    }

    async fn get_counts(&self) -> (u32, u32) {
        let db = self.state.db.lock().unwrap();
        match db.count() {
            Ok((total, pinned)) => (total as u32, pinned as u32),
            Err(_) => (0, 0),
        }
    }

    async fn ingest_text(
        &self,
        #[zbus(signal_context)] ctxt: SignalContext<'_>,
        text: String,
        html: String,
        source_app: String,
    ) -> i64 {
        self.state.record_gnome_ext_heartbeat();
        let html_opt = if html.trim().is_empty() {
            None
        } else {
            Some(html)
        };
        let kind = if html_opt.is_some() {
            ContentKind::RichText
        } else {
            ContentKind::Text
        };
        let payload = IngestPayload {
            kind,
            text: Some(text),
            html: html_opt,
            mime_type: "text/plain;charset=utf-8".to_string(),
            raw_bytes: None,
            source_app: if source_app.is_empty() {
                None
            } else {
                Some(source_app)
            },
        };
        if let Some(item) = self.state.ingest_payload(payload) {
            let _ = Self::history_changed(&ctxt).await;
            item.id
        } else {
            0
        }
    }

    async fn ingest_files(
        &self,
        #[zbus(signal_context)] ctxt: SignalContext<'_>,
        uri_list: String,
        source_app: String,
    ) -> i64 {
        self.state.record_gnome_ext_heartbeat();
        let payload = IngestPayload {
            kind: ContentKind::Files,
            text: Some(uri_list),
            html: None,
            mime_type: "text/uri-list".to_string(),
            raw_bytes: None,
            source_app: if source_app.is_empty() {
                None
            } else {
                Some(source_app)
            },
        };
        if let Some(item) = self.state.ingest_payload(payload) {
            let _ = Self::history_changed(&ctxt).await;
            item.id
        } else {
            0
        }
    }

    async fn ingest_image(
        &self,
        #[zbus(signal_context)] ctxt: SignalContext<'_>,
        png_bytes: Vec<u8>,
        mime_type: String,
        source_app: String,
    ) -> i64 {
        self.state.record_gnome_ext_heartbeat();
        let payload = IngestPayload {
            kind: ContentKind::Image,
            text: None,
            html: None,
            mime_type: if mime_type.is_empty() {
                "image/png".to_string()
            } else {
                mime_type
            },
            raw_bytes: Some(png_bytes),
            source_app: if source_app.is_empty() {
                None
            } else {
                Some(source_app)
            },
        };
        if let Some(item) = self.state.ingest_payload(payload) {
            let _ = Self::history_changed(&ctxt).await;
            item.id
        } else {
            0
        }
    }

    async fn mark_self_paste(&self, content_hash: String) {
        self.state.mark_self_paste(content_hash);
    }

    async fn touch_item(
        &self,
        #[zbus(signal_context)] ctxt: SignalContext<'_>,
        id: i64,
    ) -> bool {
        let ok = self.state.db.lock().unwrap().touch_item(id).unwrap_or(false);
        if ok {
            let _ = Self::history_changed(&ctxt).await;
        }
        ok
    }

    async fn toggle_pin(
        &self,
        #[zbus(signal_context)] ctxt: SignalContext<'_>,
        id: i64,
    ) -> bool {
        let res = self
            .state
            .db
            .lock()
            .unwrap()
            .toggle_pinned(id)
            .ok()
            .flatten();
        if let Some(new_state) = res {
            let _ = Self::history_changed(&ctxt).await;
            new_state
        } else {
            false
        }
    }

    async fn set_pin(
        &self,
        #[zbus(signal_context)] ctxt: SignalContext<'_>,
        id: i64,
        pinned: bool,
    ) -> bool {
        let ok = self
            .state
            .db
            .lock()
            .unwrap()
            .set_pinned(id, pinned)
            .unwrap_or(false);
        if ok {
            let _ = Self::history_changed(&ctxt).await;
        }
        ok
    }

    async fn delete_item(
        &self,
        #[zbus(signal_context)] ctxt: SignalContext<'_>,
        id: i64,
    ) -> bool {
        let ok = self
            .state
            .db
            .lock()
            .unwrap()
            .delete_item(id)
            .unwrap_or(false);
        if ok {
            let _ = Self::history_changed(&ctxt).await;
        }
        ok
    }

    async fn clear_unpinned(&self, #[zbus(signal_context)] ctxt: SignalContext<'_>) -> u32 {
        let n = self
            .state
            .db
            .lock()
            .unwrap()
            .clear_unpinned()
            .unwrap_or(0);
        if n > 0 {
            let _ = Self::history_changed(&ctxt).await;
        }
        n as u32
    }

    async fn get_settings(&self) -> String {
        let s = self.state.current_settings();
        serde_json::to_string(&s).unwrap_or_else(|_| "{}".to_string())
    }

    async fn update_settings(
        &self,
        #[zbus(signal_context)] ctxt: SignalContext<'_>,
        settings_json: String,
    ) -> bool {
        let Ok(new_settings) = serde_json::from_str::<Settings>(&settings_json) else {
            warn!("Received invalid settings JSON");
            return false;
        };
        if let Err(e) = self.state.config_store.save(&new_settings) {
            error!("Failed to save settings: {e:#}");
            return false;
        }
        let max_unpinned = new_settings.retention.max_unpinned();
        *self.state.settings.lock().unwrap() = new_settings;
        let _ = self.state.db.lock().unwrap().prune_unpinned(max_unpinned);
        let _ = Self::settings_changed(&ctxt).await;
        let _ = Self::history_changed(&ctxt).await;
        true
    }

    async fn set_history_enabled(
        &self,
        #[zbus(signal_context)] ctxt: SignalContext<'_>,
        enabled: bool,
    ) -> bool {
        let mut settings = self.state.current_settings();
        settings.history_enabled = enabled;
        if let Err(e) = self.state.config_store.save(&settings) {
            error!("Failed to save history_enabled toggle: {e:#}");
            return false;
        }
        *self.state.settings.lock().unwrap() = settings;
        let _ = Self::settings_changed(&ctxt).await;
        true
    }

    async fn set_emoji_skin_tone(
        &self,
        #[zbus(signal_context)] ctxt: SignalContext<'_>,
        tone: u8,
    ) -> bool {
        let mut settings = self.state.current_settings();
        settings.emoji_skin_tone = tone % 6;
        if self.state.config_store.save(&settings).is_err() {
            return false;
        }
        *self.state.settings.lock().unwrap() = settings;
        let _ = Self::settings_changed(&ctxt).await;
        true
    }

    async fn record_recent(&self, kind: String, value: String, label: String) {
        let k = RecentKind::from_db_str(&kind);
        let _ = self.state.db.lock().unwrap().record_recent(k, &value, &label);
    }

    async fn list_recent(&self, kind: String, limit: u32) -> String {
        let filter = if kind.is_empty() || kind == "all" {
            None
        } else {
            Some(RecentKind::from_db_str(&kind))
        };
        let db = self.state.db.lock().unwrap();
        match db.list_recent(filter, limit as usize) {
            Ok(list) => serde_json::to_string(&list).unwrap_or_else(|_| "[]".to_string()),
            Err(_) => "[]".to_string(),
        }
    }

    /// Rust-backed picker APIs so GNOME Shell's St.Widget overlay stays ultra-thin & instant!
    async fn list_emojis(&self, category: String, query: String, skin_tone: u8) -> String {
        let cat = EmojiCategory::from_key(&category);
        let items: Vec<_> = list_emojis(cat, &query, skin_tone)
            .into_iter()
            .take(240)
            .collect();
        serde_json::to_string(&items).unwrap_or_else(|_| "[]".to_string())
    }

    async fn list_kaomoji(&self, category: String, query: String) -> String {
        let cat = KaomojiCategory::from_key(&category);
        let items = list_kaomoji(cat, &query);
        serde_json::to_string(&items).unwrap_or_else(|_| "[]".to_string())
    }

    async fn list_symbols(&self, category: String, query: String) -> String {
        let cat = SymbolCategory::from_key(&category);
        let items = list_symbols(cat, &query);
        serde_json::to_string(&items).unwrap_or_else(|_| "[]".to_string())
    }

    async fn search_gifs(&self, query: String, limit: u32) -> String {
        let settings = self.state.current_settings();
        let Some((provider, key)) = resolve_gif_key(&settings) else {
            return r#"{"configured":false,"items":[]}"#.to_string();
        };
        match fetch_gifs(provider, &key, &query, limit.clamp(1, 24) as usize).await {
            Ok(items) => serde_json::json!({ "configured": true, "items": items }).to_string(),
            Err(e) => serde_json::json!({
                "configured": true,
                "error": e.to_string(),
                "items": []
            })
            .to_string(),
        }
    }

    async fn download_gif(&self, id: String, url: String) -> String {
        match download_cached_gif(&id, &url).await {
            Ok(path) => path.to_string_lossy().to_string(),
            Err(_) => String::new(),
        }
    }

    async fn open_settings_app(&self) -> bool {
        let mut candidates = Vec::new();
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                candidates.push(dir.join("winclip"));
            }
        }
        candidates.push(std::path::PathBuf::from("winclip"));
        for bin in candidates {
            if std::process::Command::new(&bin)
                .arg("settings")
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
                .is_ok()
            {
                return true;
            }
        }
        false
    }

    async fn trigger_paste(&self) -> bool {
        paste::trigger_paste().await
    }

    #[zbus(signal)]
    async fn history_changed(ctxt: &SignalContext<'_>) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn settings_changed(ctxt: &SignalContext<'_>) -> zbus::Result<()>;
}
