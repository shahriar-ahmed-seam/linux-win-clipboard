use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContentKind {
    Text,
    RichText,
    Image,
    Files,
    Color,
}

impl ContentKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            ContentKind::Text => "text",
            ContentKind::RichText => "rich_text",
            ContentKind::Image => "image",
            ContentKind::Files => "files",
            ContentKind::Color => "color",
        }
    }

    pub fn from_db_str(s: &str) -> Self {
        match s {
            "rich_text" => ContentKind::RichText,
            "image" => ContentKind::Image,
            "files" => ContentKind::Files,
            "color" => ContentKind::Color,
            _ => ContentKind::Text,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClipboardItem {
    pub id: i64,
    pub content_hash: String,
    pub kind: ContentKind,
    pub text_content: Option<String>,
    pub html_content: Option<String>,
    pub preview_text: String,
    pub mime_type: String,
    pub blob_path: Option<String>,
    pub thumb_path: Option<String>,
    pub image_width: Option<u32>,
    pub image_height: Option<u32>,
    pub byte_size: u64,
    pub pinned: bool,
    pub source_app: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

impl ClipboardItem {
    /// Returns the canonical MIME types this item can offer when pasted.
    pub fn offered_mimes(&self, plain_only: bool) -> Vec<String> {
        match self.kind {
            ContentKind::Image => vec!["image/png".to_string()],
            ContentKind::Files => {
                if plain_only {
                    vec!["text/plain;charset=utf-8".to_string(), "text/plain".to_string()]
                } else {
                    vec![
                        "text/uri-list".to_string(),
                        "text/plain;charset=utf-8".to_string(),
                    ]
                }
            }
            ContentKind::RichText => {
                if plain_only || self.html_content.is_none() {
                    vec![
                        "text/plain;charset=utf-8".to_string(),
                        "UTF8_STRING".to_string(),
                        "text/plain".to_string(),
                    ]
                } else {
                    vec![
                        "text/html".to_string(),
                        "text/plain;charset=utf-8".to_string(),
                        "UTF8_STRING".to_string(),
                        "text/plain".to_string(),
                    ]
                }
            }
            ContentKind::Text | ContentKind::Color => vec![
                "text/plain;charset=utf-8".to_string(),
                "UTF8_STRING".to_string(),
                "text/plain".to_string(),
            ],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IngestPayload {
    pub kind: ContentKind,
    pub text: Option<String>,
    pub html: Option<String>,
    pub mime_type: String,
    pub raw_bytes: Option<Vec<u8>>,
    pub source_app: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    System,
    Light,
    Dark,
}

impl Default for ThemeMode {
    fn default() -> Self {
        ThemeMode::System
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HistoryRetention {
    Unlimited,
    Cap25,
    Cap100,
    Cap500,
    Cap2000,
}

impl Default for HistoryRetention {
    fn default() -> Self {
        HistoryRetention::Unlimited
    }
}

impl HistoryRetention {
    pub fn max_unpinned(&self) -> Option<usize> {
        match self {
            HistoryRetention::Unlimited => None,
            HistoryRetention::Cap25 => Some(25),
            HistoryRetention::Cap100 => Some(100),
            HistoryRetention::Cap500 => Some(500),
            HistoryRetention::Cap2000 => Some(2000),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GifProvider {
    Klipy,
    Giphy,
}

impl Default for GifProvider {
    fn default() -> Self {
        GifProvider::Klipy
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Master Windows-style toggle: "Clipboard history" On/Off.
    pub history_enabled: bool,
    /// Theme preference: System (default), Light, Dark.
    pub theme_mode: ThemeMode,
    /// Retention policy: Unlimited ("never forgets") by default.
    pub retention: HistoryRetention,
    /// Max single item payload size in MB (default 16 MB; Windows default is 4 MB).
    pub max_item_mb: u32,
    /// Show optional top-bar system tray icon (OFF by default to match built-in Windows 11).
    pub show_tray_icon: bool,
    /// Clear unpinned history on reboot/sign-out (OFF by default so WinClip "never forgets";
    /// turn ON for strict stock Windows reboot clearing where only pinned items survive).
    pub clear_unpinned_on_boot: bool,
    /// Skip file manager copies (text/uri-list) from clipboard history (matches Windows CF_HDROP).
    pub exclude_file_copies: bool,
    /// Automatically paste into previously focused window on click/Enter.
    pub auto_paste: bool,
    /// Move selected item to top of history when pasted.
    pub move_pasted_to_top: bool,
    /// Open panel near cursor instead of remembering last dragged position.
    pub open_near_cursor: bool,
    /// Last manually dragged position (if open_near_cursor is false or user dragged).
    pub last_pos_x: Option<i32>,
    pub last_pos_y: Option<i32>,
    /// Ignore clipboard entries marked sensitive by password managers.
    pub ignore_password_managers: bool,
    /// Application WM_CLASS substrings to exclude from history recording.
    pub excluded_apps: Vec<String>,
    /// Preferred Emoji skin tone index (0 = none/yellow, 1..=5 = Fitzpatrick tones).
    pub emoji_skin_tone: u8,
    /// GIF provider and optional user API key.
    pub gif_provider: GifProvider,
    pub klipy_api_key: String,
    pub giphy_api_key: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            history_enabled: true,
            theme_mode: ThemeMode::System,
            retention: HistoryRetention::Unlimited,
            max_item_mb: 4,
            show_tray_icon: false,
            clear_unpinned_on_boot: false,
            exclude_file_copies: false,
            auto_paste: true,
            move_pasted_to_top: false,
            open_near_cursor: true,
            last_pos_x: None,
            last_pos_y: None,
            ignore_password_managers: true,
            excluded_apps: vec![
                "keepassxc".to_string(),
                "bitwarden".to_string(),
                "1password".to_string(),
                "gnome-keyring".to_string(),
                "pass".to_string(),
                "enpass".to_string(),
            ],
            emoji_skin_tone: 0,
            gif_provider: GifProvider::Klipy,
            klipy_api_key: String::new(),
            giphy_api_key: String::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecentKind {
    Emoji,
    Kaomoji,
    Symbol,
    Gif,
}

impl RecentKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            RecentKind::Emoji => "emoji",
            RecentKind::Kaomoji => "kaomoji",
            RecentKind::Symbol => "symbol",
            RecentKind::Gif => "gif",
        }
    }

    pub fn from_db_str(s: &str) -> Self {
        match s {
            "kaomoji" => RecentKind::Kaomoji,
            "symbol" => RecentKind::Symbol,
            "gif" => RecentKind::Gif,
            _ => RecentKind::Emoji,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecentUsage {
    pub kind: RecentKind,
    pub value: String,
    pub label: String,
    pub count: i64,
    pub last_used: i64,
}

/// Detect CSS hex color strings like #RGB, #RRGGBB, #RRGGBBAA.
pub fn is_hex_color(s: &str) -> bool {
    let trimmed = s.trim();
    if !trimmed.starts_with('#') {
        return false;
    }
    let hex = &trimmed[1..];
    matches!(hex.len(), 3 | 6 | 8) && hex.chars().all(|c| c.is_ascii_hexdigit())
}

/// Parse #RGB, #RRGGBB, #RRGGBBAA into (r, g, b) in 0.0..=1.0.
pub fn parse_hex_color(s: &str) -> Option<(f64, f64, f64)> {
    let trimmed = s.trim();
    let hex = trimmed.strip_prefix('#')?;
    match hex.len() {
        3 => {
            let r = u8::from_str_radix(&hex[0..1], 16).ok()? * 17;
            let g = u8::from_str_radix(&hex[1..2], 16).ok()? * 17;
            let b = u8::from_str_radix(&hex[2..3], 16).ok()? * 17;
            Some((r as f64 / 255.0, g as f64 / 255.0, b as f64 / 255.0))
        }
        6 | 8 => {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            Some((r as f64 / 255.0, g as f64 / 255.0, b as f64 / 255.0))
        }
        _ => None,
    }
}
