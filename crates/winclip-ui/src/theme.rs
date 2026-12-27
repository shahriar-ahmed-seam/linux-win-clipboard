use std::process::Command;
use winclip_core::ThemeMode;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedTheme {
    pub is_dark: bool,
    pub accent_hex: String,
    pub accent_hover_hex: String,
    pub accent_fg_hex: String,
}

impl ResolvedTheme {
    pub fn resolve(mode: ThemeMode) -> Self {
        let is_dark = match mode {
            ThemeMode::Light => false,
            ThemeMode::Dark => true,
            ThemeMode::System => detect_system_dark(),
        };
        let (accent_hex, accent_hover_hex, accent_fg_hex) = detect_system_accent(is_dark);
        Self {
            is_dark,
            accent_hex,
            accent_hover_hex,
            accent_fg_hex,
        }
    }

    pub fn fg_rgb(&self) -> (f64, f64, f64) {
        if self.is_dark {
            (0.95, 0.95, 0.96)
        } else {
            (0.11, 0.11, 0.12)
        }
    }

    pub fn muted_rgb(&self) -> (f64, f64, f64) {
        if self.is_dark {
            (0.68, 0.68, 0.70)
        } else {
            (0.38, 0.39, 0.41)
        }
    }

    pub fn accent_rgb(&self) -> (f64, f64, f64) {
        winclip_core::model::parse_hex_color(&self.accent_hex)
            .unwrap_or((0.0, 0.47, 0.83))
    }
}

/// Detect Linux system dark/light preference using:
/// 1. GNOME `gsettings` `org.gnome.desktop.interface color-scheme`
/// 2. `gsettings` `gtk-theme` containing `-dark`
/// 3. `GTK_THEME` environment variable
pub fn detect_system_dark() -> bool {
    if let Ok(out) = Command::new("gsettings")
        .args(["get", "org.gnome.desktop.interface", "color-scheme"])
        .output()
    {
        if out.status.success() {
            let s = String::from_utf8_lossy(&out.stdout).to_ascii_lowercase();
            if s.contains("prefer-dark") {
                return true;
            }
            if s.contains("prefer-light") {
                return false;
            }
        }
    }

    if let Ok(out) = Command::new("gsettings")
        .args(["get", "org.gnome.desktop.interface", "gtk-theme"])
        .output()
    {
        if out.status.success() {
            let s = String::from_utf8_lossy(&out.stdout).to_ascii_lowercase();
            if s.contains("dark") {
                return true;
            }
        }
    }

    if let Ok(theme) = std::env::var("GTK_THEME") {
        if theme.to_ascii_lowercase().contains("dark") {
            return true;
        }
    }

    false
}

/// Detect system accent color from GNOME/Ubuntu Yaru theme or fallback to Fluent Windows 11 accent.
fn detect_system_accent(is_dark: bool) -> (String, String, String) {
    // Check GNOME 47+ accent-color key first if present
    if let Ok(out) = Command::new("gsettings")
        .args(["get", "org.gnome.desktop.interface", "accent-color"])
        .output()
    {
        if out.status.success() {
            let s = String::from_utf8_lossy(&out.stdout).to_ascii_lowercase();
            if let Some(colors) = accent_palette_for_name(&s, is_dark) {
                return colors;
            }
        }
    }

    // Check Ubuntu Yaru theme variant (e.g. 'Yaru-blue-dark', 'Yaru-sage-dark', 'Yaru-prussiangreen-dark')
    if let Ok(out) = Command::new("gsettings")
        .args(["get", "org.gnome.desktop.interface", "gtk-theme"])
        .output()
    {
        if out.status.success() {
            let s = String::from_utf8_lossy(&out.stdout).to_ascii_lowercase();
            if let Some(colors) = accent_palette_for_name(&s, is_dark) {
                return colors;
            }
        }
    }

    // Authentic Windows 11 Fluent accent (crisp sky blue in dark mode, Fluent blue-teal in light mode)
    if is_dark {
        ("#60CDFF".into(), "#7AD6FF".into(), "#000000".into())
    } else {
        ("#0067C0".into(), "#005A9E".into(), "#FFFFFF".into())
    }
}

fn accent_palette_for_name(name: &str, is_dark: bool) -> Option<(String, String, String)> {
    if name.contains("blue") {
        return Some(if is_dark {
            ("#60CDFF".into(), "#7AD6FF".into(), "#000000".into())
        } else {
            ("#0067C0".into(), "#005A9E".into(), "#FFFFFF".into())
        });
    }
    if name.contains("teal") || name.contains("prussiangreen") || name.contains("viridian") {
        return Some(if is_dark {
            ("#4CC2D1".into(), "#67D0DD".into(), "#000000".into())
        } else {
            ("#007A87".into(), "#00636E".into(), "#FFFFFF".into())
        });
    }
    if name.contains("purple") {
        return Some(if is_dark {
            ("#B19CFF".into(), "#C4B5FF".into(), "#000000".into())
        } else {
            ("#6B4EFF".into(), "#5A3EE5".into(), "#FFFFFF".into())
        });
    }
    if name.contains("green") || name.contains("sage") || name.contains("olive") {
        return Some(if is_dark {
            ("#6CCB5F".into(), "#82D977".into(), "#000000".into())
        } else {
            ("#0F7B0F".into(), "#0C650C".into(), "#FFFFFF".into())
        });
    }
    if name.contains("red") || name.contains("pink") || name.contains("magenta") {
        return Some(if is_dark {
            ("#FF7A90".into(), "#FF94A6".into(), "#000000".into())
        } else {
            ("#C42B1C".into(), "#A62317".into(), "#FFFFFF".into())
        });
    }
    None
}

/// Generate pixel-faithful Windows 11 Fluent Light/Dark CSS matching the uploaded screenshots.
pub fn build_css(theme: &ResolvedTheme) -> String {
    let accent = &theme.accent_hex;
    let accent_hover = &theme.accent_hover_hex;
    let accent_fg = &theme.accent_fg_hex;

    if theme.is_dark {
        format!(
            r#"
window.winclip-root {{
    background-color: transparent;
}}

.win11-panel {{
    background-color: rgba(32, 32, 32, 0.94);
    border-radius: 8px;
    border: 1px solid rgba(255, 255, 255, 0.08);
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.36);
    color: #F3F3F3;
}}

.win11-drag-bar {{
    padding: 0 2px;
    min-height: 24px;
}}

.win11-drag-pill {{
    background-color: rgba(255, 255, 255, 0.42);
    border-radius: 2px;
    min-width: 32px;
    min-height: 4px;
}}

.win11-close-btn {{
    background: transparent;
    border: none;
    box-shadow: none;
    border-radius: 4px;
    min-width: 28px;
    min-height: 28px;
    padding: 0;
}}
.win11-close-btn:hover {{
    background-color: rgba(255, 255, 255, 0.08);
}}
.win11-close-btn:active {{
    background-color: rgba(255, 255, 255, 0.05);
}}

.win11-nav-bar {{
    padding: 4px 12px 4px 12px;
    min-height: 40px;
}}

.win11-nav-btn {{
    background: transparent;
    border: none;
    box-shadow: none;
    border-radius: 4px;
    min-width: 40px;
    min-height: 32px;
    padding: 3px 0 0 0;
}}
.win11-nav-btn:hover {{
    background-color: rgba(255, 255, 255, 0.06);
}}
.win11-nav-btn:active {{
    background-color: rgba(255, 255, 255, 0.04);
}}

.win11-nav-indicator {{
    min-width: 16px;
    min-height: 3px;
    border-radius: 2px;
    background-color: transparent;
    margin-top: 3px;
}}
.win11-nav-indicator.active {{
    background-color: {accent};
}}

.win11-header-bar {{
    padding: 0 12px;
    min-height: 38px;
}}

.win11-header-title {{
    font-size: 14px;
    font-weight: 600;
    color: #F3F3F3;
}}

.win11-clear-btn {{
    background-color: rgba(255, 255, 255, 0.06);
    border: 1px solid rgba(255, 255, 255, 0.09);
    border-radius: 4px;
    color: #F3F3F3;
    font-size: 12px;
    font-weight: 400;
    padding: 0 10px;
    min-height: 28px;
    box-shadow: none;
}}
.win11-clear-btn:hover {{
    background-color: rgba(255, 255, 255, 0.11);
}}
.win11-clear-btn:active {{
    background-color: rgba(255, 255, 255, 0.04);
}}
.win11-clear-btn:disabled {{
    opacity: 0.42;
}}

.win11-search-box {{
    margin: 0 12px 8px 12px;
}}

.win11-search-entry {{
    background-color: rgba(255, 255, 255, 0.06);
    border: 1px solid rgba(255, 255, 255, 0.10);
    border-bottom: 2px solid rgba(255, 255, 255, 0.25);
    border-radius: 4px;
    color: #F3F3F3;
    caret-color: #F3F3F3;
    font-size: 13px;
    padding: 4px 10px;
    min-height: 32px;
    box-shadow: none;
}}
.win11-search-entry:focus {{
    background-color: rgba(20, 20, 20, 0.85);
    border-color: rgba(255, 255, 255, 0.12);
    border-bottom-color: {accent};
}}

.win11-card {{
    background-color: rgba(255, 255, 255, 0.055);
    border: 1px solid rgba(255, 255, 255, 0.06);
    border-radius: 6px;
    padding: 10px 8px 10px 12px;
    min-height: 56px;
    transition: background-color 100ms ease, border-color 100ms ease;
}}
.win11-card.image-card {{
    min-height: 104px;
}}
.win11-card:hover {{
    background-color: rgba(255, 255, 255, 0.095);
    border-color: rgba(255, 255, 255, 0.10);
}}
.win11-card.selected {{
    border: 2px solid #FFFFFF;
    padding: 9px 7px 9px 11px;
    background-color: rgba(255, 255, 255, 0.075);
}}

.win11-card-text {{
    font-size: 13.5px;
    color: #F2F2F2;
}}

.win11-card-subtext {{
    font-size: 11.5px;
    color: #A8A8A8;
}}

.win11-card-thumb {{
    border-radius: 4px;
    border: 1px solid rgba(255, 255, 255, 0.10);
}}

.win11-card-action {{
    background: transparent;
    border: none;
    box-shadow: none;
    border-radius: 4px;
    min-width: 28px;
    min-height: 28px;
    padding: 0;
}}
.win11-card-action:hover {{
    background-color: rgba(255, 255, 255, 0.10);
}}
.win11-card-action:active {{
    background-color: rgba(255, 255, 255, 0.06);
}}

.win11-popover {{
    background-color: #2C2C2C;
    border: 1px solid rgba(255, 255, 255, 0.10);
    border-radius: 8px;
    padding: 4px;
    box-shadow: 0 8px 20px rgba(0, 0, 0, 0.50);
}}

.win11-menu-item {{
    background: transparent;
    border: none;
    box-shadow: none;
    border-radius: 5px;
    color: #F3F3F3;
    font-size: 13px;
    padding: 6px 10px;
    min-height: 28px;
}}
.win11-menu-item:hover {{
    background-color: rgba(255, 255, 255, 0.09);
}}
.win11-menu-item.destructive:hover {{
    background-color: rgba(235, 75, 75, 0.22);
}}

.win11-primary-btn {{
    background-color: {accent};
    border: none;
    border-radius: 4px;
    color: {accent_fg};
    font-size: 13.5px;
    font-weight: 500;
    padding: 6px 24px;
    min-height: 32px;
    box-shadow: none;
}}
.win11-primary-btn:hover {{
    background-color: {accent_hover};
}}

.win11-empty-title {{
    font-size: 17px;
    font-weight: 700;
    color: #F5F5F5;
}}
.win11-empty-desc {{
    font-size: 13px;
    color: #B8B8B8;
}}

.win11-emoji-btn {{
    background: transparent;
    border: 1px solid transparent;
    border-radius: 4px;
    font-size: 22px;
    min-width: 38px;
    min-height: 38px;
    padding: 0;
    box-shadow: none;
}}
.win11-emoji-btn:hover {{
    background-color: rgba(255, 255, 255, 0.09);
}}

.win11-kaomoji-btn {{
    background-color: rgba(255, 255, 255, 0.055);
    border: 1px solid rgba(255, 255, 255, 0.06);
    border-radius: 4px;
    color: #F2F2F2;
    font-size: 13px;
    padding: 2px 4px;
    min-width: 104px;
    min-height: 36px;
    box-shadow: none;
}}
.win11-kaomoji-btn:hover {{
    background-color: rgba(255, 255, 255, 0.11);
}}

.win11-symbol-btn {{
    background: transparent;
    border: 1px solid rgba(255, 255, 255, 0.05);
    border-radius: 4px;
    color: #F2F2F2;
    font-size: 16px;
    min-width: 38px;
    min-height: 38px;
    padding: 0;
    box-shadow: none;
}}
.win11-symbol-btn:hover {{
    background-color: rgba(255, 255, 255, 0.10);
}}

.win11-cat-bar {{
    border-top: 1px solid rgba(255, 255, 255, 0.07);
    padding: 4px 8px;
    min-height: 36px;
}}

.win11-cat-btn {{
    background: transparent;
    border: none;
    border-radius: 5px;
    color: #CCCCCC;
    font-size: 13px;
    min-width: 30px;
    min-height: 28px;
    padding: 2px 5px;
    box-shadow: none;
}}
.win11-cat-btn:hover {{
    background-color: rgba(255, 255, 255, 0.08);
}}
.win11-cat-btn.active {{
    background-color: rgba(255, 255, 255, 0.13);
    color: #FFFFFF;
}}

.win11-section-label {{
    font-size: 12px;
    font-weight: 600;
    color: #A8A8A8;
    padding: 6px 4px 4px 4px;
}}

.win11-toast {{
    background-color: #181818;
    border: 1px solid rgba(255, 255, 255, 0.12);
    border-radius: 6px;
    color: #F3F3F3;
    font-size: 12px;
    padding: 5px 12px;
}}

/* Windows 11 Ultra-Slim 3px Overlay Scrollbar */
scrolledwindow scrollbar {{
    background: transparent;
    border: none;
}}
scrolledwindow scrollbar slider {{
    background-color: rgba(255, 255, 255, 0.22);
    border-radius: 2px;
    min-width: 3px;
    min-height: 24px;
    margin: 1px;
}}
scrolledwindow scrollbar slider:hover {{
    background-color: rgba(255, 255, 255, 0.42);
    min-width: 4px;
}}

/* Settings Window (Dark) */
window.winclip-settings {{
    background-color: #202020;
    color: #F3F3F3;
}}
.settings-sidebar {{
    background-color: #1C1C1C;
    border-right: 1px solid rgba(255, 255, 255, 0.06);
    padding: 16px 10px;
}}
.settings-nav-active {{
    background-color: rgba(255, 255, 255, 0.08);
    border-left: 3px solid {accent};
    border-radius: 4px;
    padding: 8px 12px;
    font-weight: 600;
    color: #FFFFFF;
}}
.settings-title {{
    font-size: 24px;
    font-weight: 600;
    color: #FFFFFF;
}}
.settings-h2 {{
    font-size: 16px;
    font-weight: 600;
    color: #FFFFFF;
}}
.settings-desc {{
    font-size: 13px;
    color: #BDBDBD;
}}
.settings-card {{
    background-color: #2B2B2B;
    border: 1px solid rgba(255, 255, 255, 0.06);
    border-radius: 6px;
    padding: 12px 14px;
}}
"#
        )
    } else {
        format!(
            r#"
window.winclip-root {{
    background-color: transparent;
}}

.win11-panel {{
    background-color: rgba(243, 243, 243, 0.96);
    border-radius: 8px;
    border: 1px solid rgba(0, 0, 0, 0.08);
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.18);
    color: #1B1B1B;
}}

.win11-drag-bar {{
    padding: 0 2px;
    min-height: 24px;
}}

.win11-drag-pill {{
    background-color: rgba(0, 0, 0, 0.30);
    border-radius: 2px;
    min-width: 32px;
    min-height: 4px;
}}

.win11-close-btn {{
    background: transparent;
    border: none;
    box-shadow: none;
    border-radius: 4px;
    min-width: 28px;
    min-height: 28px;
    padding: 0;
}}
.win11-close-btn:hover {{
    background-color: rgba(0, 0, 0, 0.06);
}}
.win11-close-btn:active {{
    background-color: rgba(0, 0, 0, 0.04);
}}

.win11-nav-bar {{
    padding: 4px 12px 4px 12px;
    min-height: 40px;
}}

.win11-nav-btn {{
    background: transparent;
    border: none;
    box-shadow: none;
    border-radius: 4px;
    min-width: 40px;
    min-height: 32px;
    padding: 3px 0 0 0;
}}
.win11-nav-btn:hover {{
    background-color: rgba(0, 0, 0, 0.05);
}}
.win11-nav-btn:active {{
    background-color: rgba(0, 0, 0, 0.03);
}}

.win11-nav-indicator {{
    min-width: 16px;
    min-height: 3px;
    border-radius: 2px;
    background-color: transparent;
    margin-top: 3px;
}}
.win11-nav-indicator.active {{
    background-color: {accent};
}}

.win11-header-bar {{
    padding: 0 12px;
    min-height: 38px;
}}

.win11-header-title {{
    font-size: 14px;
    font-weight: 600;
    color: #1B1B1B;
}}

.win11-clear-btn {{
    background-color: #FFFFFF;
    border: 1px solid rgba(0, 0, 0, 0.12);
    border-bottom-color: rgba(0, 0, 0, 0.18);
    border-radius: 4px;
    color: #1B1B1B;
    font-size: 12px;
    font-weight: 400;
    padding: 0 10px;
    min-height: 28px;
    box-shadow: none;
}}
.win11-clear-btn:hover {{
    background-color: #F9F9F9;
}}
.win11-clear-btn:active {{
    background-color: #F0F0F0;
}}
.win11-clear-btn:disabled {{
    opacity: 0.42;
}}

.win11-search-box {{
    margin: 0 12px 8px 12px;
}}

.win11-search-entry {{
    background-color: #FFFFFF;
    border: 1px solid rgba(0, 0, 0, 0.10);
    border-bottom: 2px solid rgba(0, 0, 0, 0.35);
    border-radius: 4px;
    color: #1B1B1B;
    caret-color: #1B1B1B;
    font-size: 13px;
    padding: 4px 10px;
    min-height: 32px;
    box-shadow: none;
}}
.win11-search-entry:focus {{
    border-color: rgba(0, 0, 0, 0.10);
    border-bottom-color: {accent};
}}

.win11-card {{
    background-color: #FFFFFF;
    border: 1px solid rgba(0, 0, 0, 0.07);
    border-radius: 6px;
    padding: 10px 8px 10px 12px;
    min-height: 56px;
    box-shadow: 0 1px 2px rgba(0, 0, 0, 0.04);
    transition: background-color 100ms ease, border-color 100ms ease;
}}
.win11-card.image-card {{
    min-height: 104px;
}}
.win11-card:hover {{
    background-color: #FAFAFA;
    border-color: rgba(0, 0, 0, 0.13);
}}
.win11-card.selected {{
    border: 2px solid {accent};
    padding: 9px 7px 9px 11px;
    background-color: #FFFFFF;
}}

.win11-card-text {{
    font-size: 13.5px;
    color: #1A1A1A;
}}

.win11-card-subtext {{
    font-size: 11.5px;
    color: #606060;
}}

.win11-card-thumb {{
    border-radius: 4px;
    border: 1px solid rgba(0, 0, 0, 0.08);
}}

.win11-card-action {{
    background: transparent;
    border: none;
    box-shadow: none;
    border-radius: 4px;
    min-width: 28px;
    min-height: 28px;
    padding: 0;
}}
.win11-card-action:hover {{
    background-color: rgba(0, 0, 0, 0.06);
}}
.win11-card-action:active {{
    background-color: rgba(0, 0, 0, 0.04);
}}

.win11-popover {{
    background-color: #FFFFFF;
    border: 1px solid rgba(0, 0, 0, 0.10);
    border-radius: 8px;
    padding: 4px;
    box-shadow: 0 8px 20px rgba(0, 0, 0, 0.16);
}}

.win11-menu-item {{
    background: transparent;
    border: none;
    box-shadow: none;
    border-radius: 5px;
    color: #1B1B1B;
    font-size: 13px;
    padding: 6px 10px;
    min-height: 28px;
}}
.win11-menu-item:hover {{
    background-color: rgba(0, 0, 0, 0.06);
}}
.win11-menu-item.destructive:hover {{
    background-color: rgba(196, 43, 28, 0.12);
}}

.win11-primary-btn {{
    background-color: {accent};
    border: none;
    border-radius: 4px;
    color: {accent_fg};
    font-size: 13.5px;
    font-weight: 500;
    padding: 6px 24px;
    min-height: 32px;
    box-shadow: none;
}}
.win11-primary-btn:hover {{
    background-color: {accent_hover};
}}

.win11-empty-title {{
    font-size: 17px;
    font-weight: 700;
    color: #1B1B1B;
}}
.win11-empty-desc {{
    font-size: 13px;
    color: #555555;
}}

.win11-emoji-btn {{
    background: transparent;
    border: 1px solid transparent;
    border-radius: 4px;
    font-size: 22px;
    min-width: 38px;
    min-height: 38px;
    padding: 0;
    box-shadow: none;
}}
.win11-emoji-btn:hover {{
    background-color: rgba(0, 0, 0, 0.06);
}}

.win11-kaomoji-btn {{
    background-color: #FFFFFF;
    border: 1px solid rgba(0, 0, 0, 0.08);
    border-radius: 4px;
    color: #1B1B1B;
    font-size: 13px;
    padding: 2px 4px;
    min-width: 104px;
    min-height: 36px;
    box-shadow: none;
}}
.win11-kaomoji-btn:hover {{
    background-color: #F2F2F2;
}}

.win11-symbol-btn {{
    background: transparent;
    border: 1px solid rgba(0, 0, 0, 0.06);
    border-radius: 4px;
    color: #1B1B1B;
    font-size: 16px;
    min-width: 38px;
    min-height: 38px;
    padding: 0;
    box-shadow: none;
}}
.win11-symbol-btn:hover {{
    background-color: rgba(0, 0, 0, 0.06);
}}

.win11-cat-bar {{
    border-top: 1px solid rgba(0, 0, 0, 0.08);
    padding: 4px 8px;
    min-height: 36px;
}}

.win11-cat-btn {{
    background: transparent;
    border: none;
    border-radius: 5px;
    color: #444444;
    font-size: 13px;
    min-width: 30px;
    min-height: 28px;
    padding: 2px 5px;
    box-shadow: none;
}}
.win11-cat-btn:hover {{
    background-color: rgba(0, 0, 0, 0.06);
}}
.win11-cat-btn.active {{
    background-color: rgba(0, 0, 0, 0.10);
    color: #000000;
}}

.win11-section-label {{
    font-size: 12px;
    font-weight: 600;
    color: #606060;
    padding: 6px 4px 4px 4px;
}}

.win11-toast {{
    background-color: #2B2B2B;
    border-radius: 6px;
    color: #FFFFFF;
    font-size: 12px;
    padding: 5px 12px;
}}

scrolledwindow scrollbar {{
    background: transparent;
    border: none;
}}
scrolledwindow scrollbar slider {{
    background-color: rgba(0, 0, 0, 0.20);
    border-radius: 2px;
    min-width: 3px;
    min-height: 24px;
    margin: 1px;
}}
scrolledwindow scrollbar slider:hover {{
    background-color: rgba(0, 0, 0, 0.40);
    min-width: 4px;
}}

/* Settings Window (Light — matching Windows Settings Screenshot 1) */
window.winclip-settings {{
    background-color: #FFFFFF;
    color: #1B1B1B;
}}
.settings-sidebar {{
    background-color: #E6E6E6;
    border-right: 1px solid rgba(0, 0, 0, 0.08);
    padding: 16px 10px;
}}
.settings-nav-active {{
    background-color: rgba(0, 0, 0, 0.06);
    border-left: 3px solid {accent};
    border-radius: 4px;
    padding: 8px 12px;
    font-weight: 600;
    color: #1B1B1B;
}}
.settings-title {{
    font-size: 24px;
    font-weight: 600;
    color: #1B1B1B;
}}
.settings-h2 {{
    font-size: 16px;
    font-weight: 600;
    color: #1B1B1B;
}}
.settings-desc {{
    font-size: 13px;
    color: #555555;
}}
.settings-card {{
    background-color: #F7F7F7;
    border: 1px solid rgba(0, 0, 0, 0.07);
    border-radius: 6px;
    padding: 12px 14px;
}}
"#
        )
    }
}
