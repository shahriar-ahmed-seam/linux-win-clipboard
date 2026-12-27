<div align="center">
  <img src="assets/logo.png" alt="WinClip Logo" width="124" height="124" />
  <h1>WinClip</h1>
  <p>
    <strong>The native Windows 11 Clipboard History, Emoji, GIF, Kaomoji &amp; Symbols panel — built for Linux in Rust.</strong>
  </p>
  <p>
    <a href="https://github.com/shahriar-ahmed-seam/linux-win-clipboard/releases/latest">
      <img src="https://img.shields.io/github/v/release/shahriar-ahmed-seam/linux-win-clipboard?style=flat-square&color=0078D4&label=Release" alt="Latest Release" />
    </a>
    <img src="https://img.shields.io/badge/Built%20with-Rust-orange?style=flat-square&logo=rust&logoColor=white" alt="Built with Rust" />
    <img src="https://img.shields.io/badge/Linux-Wayland%20%26%20X11-181717?style=flat-square&logo=linux&logoColor=white" alt="Linux Wayland & X11" />
    <a href="LICENSE">
      <img src="https://img.shields.io/badge/License-MIT-2ea44f?style=flat-square" alt="MIT License" />
    </a>
  </p>
  <p>
    <a href="#installation">Install</a> ·
    <a href="#features">Features</a> ·
    <a href="#keyboard-shortcuts">Shortcuts</a> ·
    <a href="#clipboard-settings">Settings</a> ·
    <a href="#desktop-support">Desktop Support</a>
  </p>
</div>

<br />

<div align="center">
  <img src="assets/hero-showcase.png" alt="WinClip Dark and Light Mode Clipboard History" width="100%" />
</div>

<br />

Press **`Super + V`** anywhere on Linux and get the exact built-in Windows 11 clipboard experience — floating right beside your text cursor, automatically matching your system theme, remembering everything across restarts, and immediately pasting whatever you click directly into your active app.

---

## Features

- **Exact Windows 11 Fluent UI (`360 × 440 px`)** — Frameless rounded flyout, draggable top grip pill, crisp pure-vector Fluent icons, 3-line clamped text previews, screenshot thumbnails, color swatches, `...` quick-action menu (**Paste as text**, **Copy**, **Pin/Unpin**, **Delete**), and pushpin toggles.
- **Instant Auto-Paste at Your Cursor** — Clicking any clipboard card, screenshot, emoji, kaomoji, symbol, or GIF dismisses the panel, restores focus to your previous window, and pastes straight into the active text field (automatically sending `Ctrl + Shift + V` in terminals and `Ctrl + V` everywhere else). Inserting an emoji, kaomoji, or symbol preserves your active clipboard.
- **Opens Right Where You're Typing** — Native caret-anchored positioning on GNOME Wayland (`IBus` / `Clutter` caret waterfall) with pointer and monitor-bounds clamping.
- **Live System Theme** — Automatically follows your Linux Dark/Light theme in real time (or override to Dark / Light in Settings).
- **Always On & Never Forgets** — Lightweight Rust background daemon managed by `systemd --user` (starts automatically on every reboot), backed by crash-safe **SQLite WAL + FTS5** instant search and `blake3` deduplicated image storage. Unlimited history retention by default, with pinned items always protected from **Clear all**.
- **Privacy First** — Automatically ignores password managers (`KeePassXC`, `Bitwarden`, `1Password`, `gnome-keyring`, `x-kde-passwordManagerHint`) and lets you exclude additional apps anytime.
- **Built-In Feel** — Zero system tray clutter by default, single clean **Clipboard** settings entry in your app launcher, and sub-frame open latency.

---

## All 6 Modes Built In

Press **`Super + V`** for Clipboard History or **`Super + .`** / **`Super + ;`** for Emoji, GIF, Kaomoji & Symbols.

<div align="center">
  <img src="assets/modes-showcase.png" alt="WinClip Emoji, GIF, Kaomoji, and Symbols Modes" width="100%" />
</div>

| Mode | Built-In Library | What You Get |
| --- | --- | --- |
| **Recent** | Dynamic MRU | Quick access to your most recently used emojis, kaomoji, and symbols |
| **Emoji** | **1,706 emojis** (9 categories) | Full searchable Unicode emoji picker with 6 skin tone modifiers & category bar |
| **GIF** | Live search | Search & paste animated GIFs directly (powered by free Klipy or GIPHY API key) |
| **Kaomoji** | **414 kaomoji** (8 categories) | Full Windows 11-style searchable kaomoji collection (Classic, Happy, Greeting, Cute, Sad, Angry, Love, Animals) |
| **Symbols** | **1,465 symbols** (7 categories) | Complete Windows 11 symbol set: General Punctuation (193), Currency (53), Latin (230), Geometric & Arrows (366), Math (278), Language / Greek & Cyrillic (152), and Supplemental (193) |
| **Clipboard** | Unlimited (SQLite WAL) | Rich text, plain text, HTML, images/screenshots, files, and hex color history with instant full-text search |

---

## Installation

### Option 1: One-Line Universal Installer (Recommended — Zero `sudo`, Zero Rust)

Downloads the latest pre-built release binary, installs the Fluent icons, enables the always-on background service, sets up the native GNOME Shell extension, and binds `Super + V` & `Super + .`:

```bash
curl -fsSL https://raw.githubusercontent.com/shahriar-ahmed-seam/linux-win-clipboard/main/scripts/install-release.sh | bash
```

> **GNOME Wayland users:** Log out and log back in **once** after installing so GNOME Shell loads the native caret-anchored overlay & auto-paste extension.

### Option 2: Debian / Ubuntu / Pop!_OS / Linux Mint (`.deb`)

Download the latest `winclip_*_amd64.deb` from the [Latest Release](https://github.com/shahriar-ahmed-seam/linux-win-clipboard/releases/latest), then run:

```bash
sudo apt install ./winclip_*_amd64.deb
winclip-setup
```

### Option 3: Build From Source

Requires Rust (`cargo`), GTK 3, and X11/XTest development headers (`libgtk-3-dev libayatana-appindicator3-dev libx11-dev libxtst-dev pkg-config` on Debian/Ubuntu):

```bash
git clone https://github.com/shahriar-ahmed-seam/linux-win-clipboard.git
cd linux-win-clipboard
./scripts/install.sh
```

---

## Keyboard Shortcuts

| Shortcut | Action |
| --- | --- |
| `Super + V` | Toggle **Clipboard History** |
| `Super + .` or `Super + ;` | Toggle **Emoji, GIF, Kaomoji & Symbols** |
| `↑` / `↓` | Navigate clipboard items |
| `Enter` or `Click` | Paste selected item (preserves Rich Text / HTML / Images) |
| `Shift + Enter` or `Shift + Click` | **Paste as plain text** (strips formatting) |
| `Ctrl + P` | Pin / Unpin selected item |
| `Delete` | Delete selected item |
| Type any letter or `Ctrl + F` | Instant full-text search across clipboard history |
| `Ctrl + Tab` / `Ctrl + Shift + Tab` | Switch between tabs |
| `Ctrl + ,` | Open **Clipboard Settings** |
| `Esc` | Clear search or close panel |

---

## Clipboard Settings

Launch **Clipboard** from your application menu (or press `Ctrl + ,` while the panel is open) to customize retention, auto-paste, theme, privacy exclusions, and optional GIF search (Klipy or GIPHY).

<div align="center">
  <img src="assets/settings-showcase.png" alt="WinClip Clipboard Settings Window" width="90%" />
</div>

---

## Desktop Support

| Desktop Environment | Background Capture | Auto-Paste at Cursor | Overlay Renderer |
| --- | --- | --- | --- |
| **GNOME Wayland (45–48+)** | Native `Meta.Selection` + XWayland bridge | Native `Clutter.VirtualInputDevice` (layout-independent) | Compositor-native `St.Widget` |
| **KDE / Hyprland / Sway (wlroots)** | `wl-paste --watch` data-control | `wtype` / clipboard fallback | Resident GTK 3 Fluent window |
| **X11 (GNOME, XFCE, Cinnamon, i3)** | Pure-Rust `x11rb` XFixes (zero polling) | Pure-Rust `XTest` | Resident GTK 3 Fluent window |

---

## Uninstall

```bash
curl -fsSL https://raw.githubusercontent.com/shahriar-ahmed-seam/linux-win-clipboard/main/scripts/uninstall.sh | bash
```

*(Your SQLite history database in `~/.local/share/winclip/` is kept safe unless you delete it manually.)*

---

## License

Released under the [MIT License](LICENSE).
