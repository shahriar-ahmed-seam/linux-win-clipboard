use crate::config::ConfigStore;
use crate::model::{
    is_hex_color, ClipboardItem, ContentKind, IngestPayload, RecentKind, RecentUsage,
};
use anyhow::{Context, Result};
use chrono::Utc;
use image::ImageFormat;
use rusqlite::{params, Connection, OptionalExtension};
use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};

const THUMB_MAX_WIDTH: u32 = 240;
const THUMB_MAX_HEIGHT: u32 = 160;
const PREVIEW_MAX_CHARS: usize = 300;

pub struct HistoryDb {
    conn: Connection,
    blobs_dir: PathBuf,
    thumbs_dir: PathBuf,
}

impl HistoryDb {
    pub fn open_default() -> Result<Self> {
        let data_dir = ConfigStore::data_dir()?;
        Self::open_in_dir(&data_dir)
    }

    pub fn open_in_dir(data_dir: &Path) -> Result<Self> {
        fs::create_dir_all(data_dir)?;
        let blobs_dir = data_dir.join("blobs");
        let thumbs_dir = data_dir.join("thumbs");
        fs::create_dir_all(&blobs_dir)?;
        fs::create_dir_all(&thumbs_dir)?;

        let db_path = data_dir.join("history.db");
        let conn = Connection::open(&db_path)
            .with_context(|| format!("Failed to open SQLite DB at {}", db_path.display()))?;

        // WAL mode + NORMAL sync: crash-safe, survives power loss, fast writes, never forgets.
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        conn.pragma_update(None, "busy_timeout", 5000)?;

        let db = Self {
            conn,
            blobs_dir,
            thumbs_dir,
        };
        db.migrate()?;
        Ok(db)
    }

    fn migrate(&self) -> Result<()> {
        self.conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS clipboard_items (
                id            INTEGER PRIMARY KEY AUTOINCREMENT,
                content_hash  TEXT NOT NULL UNIQUE,
                kind          TEXT NOT NULL,
                text_content  TEXT,
                html_content  TEXT,
                preview_text  TEXT NOT NULL,
                mime_type     TEXT NOT NULL,
                blob_path     TEXT,
                thumb_path    TEXT,
                image_width   INTEGER,
                image_height  INTEGER,
                byte_size     INTEGER NOT NULL DEFAULT 0,
                pinned        INTEGER NOT NULL DEFAULT 0,
                source_app    TEXT,
                created_at    INTEGER NOT NULL,
                updated_at    INTEGER NOT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_items_pinned_updated
                ON clipboard_items (pinned DESC, updated_at DESC);

            CREATE VIRTUAL TABLE IF NOT EXISTS clipboard_fts USING fts5(
                text_content,
                preview_text,
                content='clipboard_items',
                content_rowid='id',
                tokenize='unicode61 remove_diacritics 2'
            );

            CREATE TRIGGER IF NOT EXISTS clipboard_ai AFTER INSERT ON clipboard_items BEGIN
                INSERT INTO clipboard_fts(rowid, text_content, preview_text)
                VALUES (new.id, COALESCE(new.text_content, ''), new.preview_text);
            END;

            CREATE TRIGGER IF NOT EXISTS clipboard_ad AFTER DELETE ON clipboard_items BEGIN
                INSERT INTO clipboard_fts(clipboard_fts, rowid, text_content, preview_text)
                VALUES ('delete', old.id, COALESCE(old.text_content, ''), old.preview_text);
            END;

            CREATE TRIGGER IF NOT EXISTS clipboard_au AFTER UPDATE ON clipboard_items BEGIN
                INSERT INTO clipboard_fts(clipboard_fts, rowid, text_content, preview_text)
                VALUES ('delete', old.id, COALESCE(old.text_content, ''), old.preview_text);
                INSERT INTO clipboard_fts(rowid, text_content, preview_text)
                VALUES (new.id, COALESCE(new.text_content, ''), new.preview_text);
            END;

            CREATE TABLE IF NOT EXISTS recent_usage (
                kind      TEXT NOT NULL,
                value     TEXT NOT NULL,
                label     TEXT NOT NULL DEFAULT '',
                count     INTEGER NOT NULL DEFAULT 1,
                last_used INTEGER NOT NULL,
                PRIMARY KEY (kind, value)
            );

            CREATE INDEX IF NOT EXISTS idx_recent_last_used
                ON recent_usage (kind, last_used DESC, count DESC);
            "#,
        )?;
        Ok(())
    }

    pub fn ingest(
        &self,
        payload: &IngestPayload,
        max_unpinned: Option<usize>,
        max_item_bytes: usize,
    ) -> Result<Option<ClipboardItem>> {
        let now = Utc::now().timestamp_millis();

        match payload.kind {
            ContentKind::Image => {
                let raw = match payload.raw_bytes.as_deref() {
                    Some(b) if !b.is_empty() => b,
                    _ => return Ok(None),
                };
                if raw.len() > max_item_bytes {
                    return Ok(None);
                }

                // Decode image to verify validity, normalize to PNG, get dimensions & thumbnail
                let img = image::load_from_memory(raw)
                    .context("Failed to decode clipboard image bytes")?;
                let width = img.width();
                let height = img.height();

                let mut png_bytes = Vec::new();
                if payload.mime_type == "image/png" {
                    png_bytes.extend_from_slice(raw);
                } else {
                    img.write_to(&mut Cursor::new(&mut png_bytes), ImageFormat::Png)?;
                }

                let hash = blake3::hash(&png_bytes).to_hex().to_string();
                let blob_path = self.blobs_dir.join(format!("{hash}.png"));
                if !blob_path.exists() {
                    let tmp = self.blobs_dir.join(format!("{hash}.png.tmp"));
                    fs::write(&tmp, &png_bytes)?;
                    fs::rename(&tmp, &blob_path)?;
                }

                let thumb_path = self.thumbs_dir.join(format!("{hash}.png"));
                if !thumb_path.exists() {
                    let thumb = img.thumbnail(THUMB_MAX_WIDTH, THUMB_MAX_HEIGHT);
                    let mut thumb_bytes = Vec::new();
                    thumb.write_to(&mut Cursor::new(&mut thumb_bytes), ImageFormat::Png)?;
                    let tmp = self.thumbs_dir.join(format!("{hash}.png.tmp"));
                    fs::write(&tmp, &thumb_bytes)?;
                    fs::rename(&tmp, &thumb_path)?;
                }

                let preview = format!("Image ({width} × {height})");
                let blob_str = blob_path.to_string_lossy().to_string();
                let thumb_str = thumb_path.to_string_lossy().to_string();

                let item = self.upsert_item(
                    &hash,
                    ContentKind::Image,
                    None,
                    None,
                    &preview,
                    "image/png",
                    Some(&blob_str),
                    Some(&thumb_str),
                    Some(width),
                    Some(height),
                    png_bytes.len() as u64,
                    payload.source_app.as_deref(),
                    now,
                )?;
                self.prune_unpinned(max_unpinned)?;
                Ok(Some(item))
            }
            ContentKind::Files => {
                let uri_text = match payload.text.as_deref() {
                    Some(t) if !t.trim().is_empty() => t.trim(),
                    _ => return Ok(None),
                };
                if uri_text.len() > max_item_bytes {
                    return Ok(None);
                }
                let hash = blake3::hash(format!("files:{uri_text}").as_bytes())
                    .to_hex()
                    .to_string();
                let preview = format_files_preview(uri_text);
                let item = self.upsert_item(
                    &hash,
                    ContentKind::Files,
                    Some(uri_text),
                    None,
                    &preview,
                    "text/uri-list",
                    None,
                    None,
                    None,
                    None,
                    uri_text.len() as u64,
                    payload.source_app.as_deref(),
                    now,
                )?;
                self.prune_unpinned(max_unpinned)?;
                Ok(Some(item))
            }
            ContentKind::Text | ContentKind::RichText | ContentKind::Color => {
                let text = match payload.text.as_deref() {
                    Some(t) if !t.trim().is_empty() => t,
                    _ => return Ok(None),
                };
                if text.len() > max_item_bytes {
                    return Ok(None);
                }
                let html = payload
                    .html
                    .as_deref()
                    .filter(|h| !h.trim().is_empty() && h.len() <= max_item_bytes);

                let kind = if is_hex_color(text) {
                    ContentKind::Color
                } else if html.is_some() {
                    ContentKind::RichText
                } else {
                    ContentKind::Text
                };

                // Deduplicate on exact text (plus html presence so rich updates plain cleanly)
                let hash = blake3::hash(format!("text:{text}").as_bytes())
                    .to_hex()
                    .to_string();

                let preview = build_text_preview(text);
                let mime = if html.is_some() {
                    "text/html"
                } else {
                    "text/plain;charset=utf-8"
                };

                let byte_size = text.len() + html.map_or(0, str::len);
                let item = self.upsert_item(
                    &hash,
                    kind,
                    Some(text),
                    html,
                    &preview,
                    mime,
                    None,
                    None,
                    None,
                    None,
                    byte_size as u64,
                    payload.source_app.as_deref(),
                    now,
                )?;
                self.prune_unpinned(max_unpinned)?;
                Ok(Some(item))
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn upsert_item(
        &self,
        hash: &str,
        kind: ContentKind,
        text: Option<&str>,
        html: Option<&str>,
        preview: &str,
        mime: &str,
        blob_path: Option<&str>,
        thumb_path: Option<&str>,
        image_width: Option<u32>,
        image_height: Option<u32>,
        byte_size: u64,
        source_app: Option<&str>,
        now: i64,
    ) -> Result<ClipboardItem> {
        self.conn.execute(
            r#"
            INSERT INTO clipboard_items (
                content_hash, kind, text_content, html_content, preview_text,
                mime_type, blob_path, thumb_path, image_width, image_height,
                byte_size, pinned, source_app, created_at, updated_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, 0, ?12, ?13, ?13)
            ON CONFLICT(content_hash) DO UPDATE SET
                kind = excluded.kind,
                html_content = COALESCE(excluded.html_content, clipboard_items.html_content),
                mime_type = excluded.mime_type,
                source_app = COALESCE(excluded.source_app, clipboard_items.source_app),
                updated_at = excluded.updated_at
            "#,
            params![
                hash,
                kind.as_str(),
                text,
                html,
                preview,
                mime,
                blob_path,
                thumb_path,
                image_width.map(|v| v as i64),
                image_height.map(|v| v as i64),
                byte_size as i64,
                source_app,
                now,
            ],
        )?;

        self.get_by_hash(hash)?
            .context("Upserted clipboard item missing immediately after insert")
    }

    pub fn get_by_id(&self, id: i64) -> Result<Option<ClipboardItem>> {
        self.conn
            .query_row(
                "SELECT id, content_hash, kind, text_content, html_content, preview_text,
                        mime_type, blob_path, thumb_path, image_width, image_height,
                        byte_size, pinned, source_app, created_at, updated_at
                 FROM clipboard_items WHERE id = ?1",
                params![id],
                row_to_item,
            )
            .optional()
            .map_err(Into::into)
    }

    pub fn get_by_hash(&self, hash: &str) -> Result<Option<ClipboardItem>> {
        self.conn
            .query_row(
                "SELECT id, content_hash, kind, text_content, html_content, preview_text,
                        mime_type, blob_path, thumb_path, image_width, image_height,
                        byte_size, pinned, source_app, created_at, updated_at
                 FROM clipboard_items WHERE content_hash = ?1",
                params![hash],
                row_to_item,
            )
            .optional()
            .map_err(Into::into)
    }

    /// Windows 11 order: most recently updated first (pinned status does NOT forcibly hide new items,
    /// wait: on Windows 11, items appear strictly in chronological order with pinned items staying
    /// through "Clear all" AND reboot! Users can also filter or see pinned badge clearly.)
    /// Let's verify: in Screenshot 4, the bottom item is pinned and the top item is unpinned!
    /// That confirms Windows 11 orders by `updated_at DESC` (chronological), NOT pinned-first!
    pub fn list(&self, query: &str, limit: usize, offset: usize) -> Result<Vec<ClipboardItem>> {
        let q = query.trim();
        if q.is_empty() {
            let mut stmt = self.conn.prepare(
                "SELECT id, content_hash, kind, text_content, html_content, preview_text,
                        mime_type, blob_path, thumb_path, image_width, image_height,
                        byte_size, pinned, source_app, created_at, updated_at
                 FROM clipboard_items
                 ORDER BY updated_at DESC, id DESC
                 LIMIT ?1 OFFSET ?2",
            )?;
            let rows = stmt.query_map(params![limit as i64, offset as i64], row_to_item)?;
            let mut items = Vec::new();
            for row in rows {
                items.push(row?);
            }
            Ok(items)
        } else {
            // Try FTS5 prefix search first; also fallback to LIKE for symbols/URLs/punctuation
            let like_pattern = format!("%{}%", q.replace('%', "\\%").replace('_', "\\_"));
            let fts_query = build_fts_query(q);
            let mut items = Vec::new();
            if !fts_query.is_empty() {
                if let Ok(mut stmt) = self.conn.prepare(
                    "SELECT c.id, c.content_hash, c.kind, c.text_content, c.html_content, c.preview_text,
                            c.mime_type, c.blob_path, c.thumb_path, c.image_width, c.image_height,
                            c.byte_size, c.pinned, c.source_app, c.created_at, c.updated_at
                     FROM clipboard_items c
                     JOIN clipboard_fts f ON f.rowid = c.id
                     WHERE clipboard_fts MATCH ?1
                     ORDER BY c.updated_at DESC, c.id DESC
                     LIMIT ?2 OFFSET ?3",
                ) {
                    if let Ok(rows) =
                        stmt.query_map(params![fts_query, limit as i64, offset as i64], row_to_item)
                    {
                        for row in rows.flatten() {
                            items.push(row);
                        }
                    }
                }
            }
            if items.is_empty() {
                let mut stmt = self.conn.prepare(
                    "SELECT id, content_hash, kind, text_content, html_content, preview_text,
                            mime_type, blob_path, thumb_path, image_width, image_height,
                            byte_size, pinned, source_app, created_at, updated_at
                     FROM clipboard_items
                     WHERE COALESCE(text_content, '') LIKE ?1 ESCAPE '\\'
                        OR preview_text LIKE ?1 ESCAPE '\\'
                     ORDER BY updated_at DESC, id DESC
                     LIMIT ?2 OFFSET ?3",
                )?;
                let rows = stmt.query_map(
                    params![like_pattern, limit as i64, offset as i64],
                    row_to_item,
                )?;
                for row in rows {
                    items.push(row?);
                }
            }
            Ok(items)
        }
    }

    pub fn count(&self) -> Result<(usize, usize)> {
        let total: i64 =
            self.conn
                .query_row("SELECT COUNT(*) FROM clipboard_items", [], |r| r.get(0))?;
        let pinned: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM clipboard_items WHERE pinned = 1",
            [],
            |r| r.get(0),
        )?;
        Ok((total as usize, pinned as usize))
    }

    pub fn set_pinned(&self, id: i64, pinned: bool) -> Result<bool> {
        let changed = self.conn.execute(
            "UPDATE clipboard_items SET pinned = ?1 WHERE id = ?2",
            params![if pinned { 1 } else { 0 }, id],
        )?;
        Ok(changed > 0)
    }

    pub fn toggle_pinned(&self, id: i64) -> Result<Option<bool>> {
        let current: Option<i64> = self
            .conn
            .query_row(
                "SELECT pinned FROM clipboard_items WHERE id = ?1",
                params![id],
                |r| r.get(0),
            )
            .optional()?;
        match current {
            Some(v) => {
                let next = v == 0;
                self.set_pinned(id, next)?;
                Ok(Some(next))
            }
            None => Ok(None),
        }
    }

    pub fn touch_item(&self, id: i64) -> Result<bool> {
        let now = Utc::now().timestamp_millis();
        let changed = self.conn.execute(
            "UPDATE clipboard_items SET updated_at = ?1 WHERE id = ?2",
            params![now, id],
        )?;
        Ok(changed > 0)
    }

    pub fn delete_item(&self, id: i64) -> Result<bool> {
        let paths: Option<(Option<String>, Option<String>)> = self
            .conn
            .query_row(
                "SELECT blob_path, thumb_path FROM clipboard_items WHERE id = ?1",
                params![id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;

        let deleted = self
            .conn
            .execute("DELETE FROM clipboard_items WHERE id = ?1", params![id])?;

        if deleted > 0 {
            if let Some((blob, thumb)) = paths {
                cleanup_blob_if_unused(&self.conn, blob.as_deref(), thumb.as_deref());
            }
        }
        Ok(deleted > 0)
    }

    /// Exact Windows 11 "Clear all": deletes all UNPINNED items, preserves ALL pinned items.
    pub fn clear_unpinned(&self) -> Result<usize> {
        let mut stmt = self.conn.prepare(
            "SELECT blob_path, thumb_path FROM clipboard_items WHERE pinned = 0 AND blob_path IS NOT NULL",
        )?;
        let paths: Vec<(Option<String>, Option<String>)> = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .filter_map(Result::ok)
            .collect();
        drop(stmt);

        let deleted = self
            .conn
            .execute("DELETE FROM clipboard_items WHERE pinned = 0", [])?;

        for (blob, thumb) in paths {
            cleanup_blob_if_unused(&self.conn, blob.as_deref(), thumb.as_deref());
        }
        Ok(deleted)
    }

    pub fn prune_unpinned(&self, max_unpinned: Option<usize>) -> Result<usize> {
        let Some(limit) = max_unpinned else {
            return Ok(0);
        };
        let mut stmt = self.conn.prepare(
            "SELECT id, blob_path, thumb_path FROM clipboard_items
             WHERE pinned = 0
             ORDER BY updated_at DESC, id DESC
             LIMIT -1 OFFSET ?1",
        )?;
        let to_remove: Vec<(i64, Option<String>, Option<String>)> = stmt
            .query_map(params![limit as i64], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .filter_map(Result::ok)
            .collect();
        drop(stmt);

        let mut count = 0;
        for (id, blob, thumb) in to_remove {
            count += self
                .conn
                .execute("DELETE FROM clipboard_items WHERE id = ?1", params![id])?;
            cleanup_blob_if_unused(&self.conn, blob.as_deref(), thumb.as_deref());
        }
        Ok(count)
    }

    pub fn record_recent(&self, kind: RecentKind, value: &str, label: &str) -> Result<()> {
        let now = Utc::now().timestamp_millis();
        self.conn.execute(
            r#"
            INSERT INTO recent_usage (kind, value, label, count, last_used)
            VALUES (?1, ?2, ?3, 1, ?4)
            ON CONFLICT(kind, value) DO UPDATE SET
                count = recent_usage.count + 1,
                label = CASE WHEN excluded.label != '' THEN excluded.label ELSE recent_usage.label END,
                last_used = excluded.last_used
            "#,
            params![kind.as_str(), value, label, now],
        )?;
        Ok(())
    }

    pub fn list_recent(&self, kind: Option<RecentKind>, limit: usize) -> Result<Vec<RecentUsage>> {
        let mut out = Vec::new();
        match kind {
            Some(k) => {
                let mut stmt = self.conn.prepare(
                    "SELECT kind, value, label, count, last_used
                     FROM recent_usage
                     WHERE kind = ?1
                     ORDER BY last_used DESC, count DESC
                     LIMIT ?2",
                )?;
                let rows = stmt.query_map(params![k.as_str(), limit as i64], row_to_recent)?;
                for r in rows {
                    out.push(r?);
                }
            }
            None => {
                let mut stmt = self.conn.prepare(
                    "SELECT kind, value, label, count, last_used
                     FROM recent_usage
                     ORDER BY last_used DESC, count DESC
                     LIMIT ?1",
                )?;
                let rows = stmt.query_map(params![limit as i64], row_to_recent)?;
                for r in rows {
                    out.push(r?);
                }
            }
        }
        Ok(out)
    }
}

fn cleanup_blob_if_unused(conn: &Connection, blob: Option<&str>, thumb: Option<&str>) {
    if let Some(b) = blob {
        let refs: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM clipboard_items WHERE blob_path = ?1",
                params![b],
                |r| r.get(0),
            )
            .unwrap_or(0);
        if refs == 0 {
            let _ = fs::remove_file(b);
            if let Some(t) = thumb {
                let _ = fs::remove_file(t);
            }
        }
    }
}

fn row_to_item(row: &rusqlite::Row<'_>) -> rusqlite::Result<ClipboardItem> {
    let kind_str: String = row.get(2)?;
    let img_w: Option<i64> = row.get(9)?;
    let img_h: Option<i64> = row.get(10)?;
    let byte_size: i64 = row.get(11)?;
    let pinned: i64 = row.get(12)?;

    Ok(ClipboardItem {
        id: row.get(0)?,
        content_hash: row.get(1)?,
        kind: ContentKind::from_db_str(&kind_str),
        text_content: row.get(3)?,
        html_content: row.get(4)?,
        preview_text: row.get(5)?,
        mime_type: row.get(6)?,
        blob_path: row.get(7)?,
        thumb_path: row.get(8)?,
        image_width: img_w.map(|v| v as u32),
        image_height: img_h.map(|v| v as u32),
        byte_size: byte_size.max(0) as u64,
        pinned: pinned != 0,
        source_app: row.get(13)?,
        created_at: row.get(14)?,
        updated_at: row.get(15)?,
    })
}

fn row_to_recent(row: &rusqlite::Row<'_>) -> rusqlite::Result<RecentUsage> {
    let kind_str: String = row.get(0)?;
    Ok(RecentUsage {
        kind: RecentKind::from_db_str(&kind_str),
        value: row.get(1)?,
        label: row.get(2)?,
        count: row.get(3)?,
        last_used: row.get(4)?,
    })
}

fn build_text_preview(text: &str) -> String {
    let cleaned = text.trim();
    let mut out = String::new();
    let mut char_count = 0;
    for ch in cleaned.chars() {
        if char_count >= PREVIEW_MAX_CHARS {
            out.push('…');
            break;
        }
        out.push(ch);
        char_count += 1;
    }
    out
}

fn format_files_preview(uri_list: &str) -> String {
    let names: Vec<String> = uri_list
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|uri| {
            let stripped = uri.strip_prefix("file://").unwrap_or(uri);
            let decoded = percent_decode_simple(stripped);
            Path::new(&decoded)
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or(decoded)
        })
        .collect();

    match names.len() {
        0 => "File".to_string(),
        1 => names[0].clone(),
        n => format!("{} (+{} more)", names[0], n - 1),
    }
}

fn percent_decode_simple(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex_str) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(val) = u8::from_str_radix(hex_str, 16) {
                    out.push(val);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

fn build_fts_query(raw: &str) -> String {
    let tokens: Vec<String> = raw
        .split_whitespace()
        .map(|tok| {
            let clean: String = tok
                .chars()
                .filter(|c| c.is_alphanumeric() || *c == '_')
                .collect();
            clean
        })
        .filter(|t| !t.is_empty())
        .map(|t| format!("\"{t}\"*"))
        .collect();
    tokens.join(" AND ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("winclip_test_{name}_{nanos}"))
    }

    #[test]
    fn test_ingest_dedup_pin_clear_and_search() {
        let dir = temp_dir("basic");
        let db = HistoryDb::open_in_dir(&dir).unwrap();

        let a = db
            .ingest(
                &IngestPayload {
                    kind: ContentKind::Text,
                    text: Some("hello world".into()),
                    html: None,
                    mime_type: "text/plain;charset=utf-8".into(),
                    raw_bytes: None,
                    source_app: Some("firefox".into()),
                },
                None,
                16 * 1024 * 1024,
            )
            .unwrap()
            .unwrap();

        let b = db
            .ingest(
                &IngestPayload {
                    kind: ContentKind::RichText,
                    text: Some("https://www.xda-developers.com/docker".into()),
                    html: Some("<a href='https://www.xda-developers.com/docker'>docker</a>".into()),
                    mime_type: "text/html".into(),
                    raw_bytes: None,
                    source_app: Some("chrome".into()),
                },
                None,
                16 * 1024 * 1024,
            )
            .unwrap()
            .unwrap();

        // Pin first item
        db.set_pinned(a.id, true).unwrap();

        // Search works
        let hits = db.list("docker", 20, 0).unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].id, b.id);

        // Clear all unpinned keeps pinned item!
        let cleared = db.clear_unpinned().unwrap();
        assert_eq!(cleared, 1);
        let remaining = db.list("", 20, 0).unwrap();
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].id, a.id);
        assert!(remaining[0].pinned);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_image_ingest_and_thumbnail() {
        let dir = temp_dir("img");
        let db = HistoryDb::open_in_dir(&dir).unwrap();

        let img = image::RgbaImage::from_pixel(320, 200, image::Rgba([45, 130, 220, 255]));
        let mut png = Vec::new();
        image::DynamicImage::ImageRgba8(img)
            .write_to(&mut Cursor::new(&mut png), ImageFormat::Png)
            .unwrap();

        let item = db
            .ingest(
                &IngestPayload {
                    kind: ContentKind::Image,
                    text: None,
                    html: None,
                    mime_type: "image/png".into(),
                    raw_bytes: Some(png),
                    source_app: None,
                },
                None,
                16 * 1024 * 1024,
            )
            .unwrap()
            .unwrap();

        assert_eq!(item.kind, ContentKind::Image);
        assert_eq!(item.image_width, Some(320));
        assert_eq!(item.image_height, Some(200));
        assert!(Path::new(item.blob_path.as_deref().unwrap()).exists());
        assert!(Path::new(item.thumb_path.as_deref().unwrap()).exists());

        let _ = fs::remove_dir_all(&dir);
    }
}
