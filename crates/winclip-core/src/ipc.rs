/// D-Bus coordinates for the winclip daemon.
pub const DAEMON_BUS_NAME: &str = "io.github.winclip.Daemon";
pub const DAEMON_OBJECT_PATH: &str = "/io/github/winclip/Daemon";
pub const DAEMON_INTERFACE: &str = "io.github.winclip.Daemon";

/// D-Bus coordinates for the resident winclip GUI application.
pub const UI_APP_ID: &str = "io.github.winclip.App";
pub const UI_BUS_NAME: &str = "io.github.winclip.UI";
pub const UI_OBJECT_PATH: &str = "/io/github/winclip/UI";
pub const UI_INTERFACE: &str = "io.github.winclip.UI";

/// D-Bus coordinates for the GNOME Shell companion extension.
pub const GNOME_EXT_BUS_NAME: &str = "org.gnome.Shell.Extensions.WinClip";
pub const GNOME_EXT_OBJECT_PATH: &str = "/org/gnome/Shell/Extensions/WinClip";
pub const GNOME_EXT_INTERFACE: &str = "org.gnome.Shell.Extensions.WinClip";

/// XDG Desktop Portal settings bus for live system theme / color-scheme detection.
pub const PORTAL_BUS_NAME: &str = "org.freedesktop.portal.Desktop";
pub const PORTAL_OBJECT_PATH: &str = "/org/freedesktop/portal/desktop";
pub const PORTAL_SETTINGS_IFACE: &str = "org.freedesktop.portal.Settings";

/// Known terminal emulator WM_CLASS / app_id names (case-insensitive substring matches)
/// where paste requires Ctrl+Shift+V instead of Ctrl+V.
pub const TERMINAL_WM_CLASSES: &[&str] = &[
    "gnome-terminal",
    "org.gnome.terminal",
    "org.gnome.console",
    "kgx",
    "ptyxis",
    "alacritty",
    "kitty",
    "wezterm",
    "ghostty",
    "konsole",
    "tilix",
    "terminator",
    "xterm",
    "uxterm",
    "rxvt",
    "urxvt",
    "foot",
    "xfce4-terminal",
    "mate-terminal",
    "lxterminal",
    "sakura",
    "guake",
    "tilda",
    "yakuake",
    "st-256color",
    "warp",
    "hyper",
    "tabby",
    "blackbox",
    "rio",
    "contour",
];

pub fn is_terminal_wm_class(wm_class: &str) -> bool {
    let lower = wm_class.to_ascii_lowercase();
    TERMINAL_WM_CLASSES.iter().any(|t| lower.contains(t))
}
