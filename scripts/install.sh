#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BIN_DIR="$HOME/.local/bin"
SYSTEMD_DIR="$HOME/.config/systemd/user"
APP_DIR="$HOME/.local/share/applications"
HICOLOR_DIR="$HOME/.local/share/icons/hicolor"
EXT_UUID="winclip@linux-win-clipboard"
EXT_DIR="$HOME/.local/share/gnome-shell/extensions/$EXT_UUID"

echo "==> Building WinClip release binaries (Rust)..."
cd "$ROOT_DIR"
cargo build --release

echo "==> Installing binaries to $BIN_DIR..."
mkdir -p "$BIN_DIR" "$SYSTEMD_DIR" "$APP_DIR" \
    "$HICOLOR_DIR/scalable/apps" \
    "$HICOLOR_DIR/256x256/apps" \
    "$HICOLOR_DIR/128x128/apps" \
    "$HICOLOR_DIR/64x64/apps" \
    "$HICOLOR_DIR/48x48/apps"

# Stop running services cleanly before replacing binaries
systemctl --user stop winclip-ui.service winclipd.service 2>/dev/null || true
pkill -x winclipd 2>/dev/null || true
pkill -x winclip 2>/dev/null || true
sleep 0.2

install -m 755 "$ROOT_DIR/target/release/winclipd" "$BIN_DIR/winclipd"
install -m 755 "$ROOT_DIR/target/release/winclip" "$BIN_DIR/winclip"

echo "==> Installing Fluent Clipboard app icon (SVG + multi-size PNGs) and desktop entry..."
install -m 644 "$ROOT_DIR/packaging/icons/winclip.svg" "$HICOLOR_DIR/scalable/apps/winclip.svg"

# Rasterize SVG cleanly via GdkPixbuf (librsvg) so drop shadows & gradients render razor-sharp
python3 - "$ROOT_DIR/packaging/icons/winclip.svg" "$HICOLOR_DIR" << 'PYEOF'
import sys, os
svg_path, hicolor = sys.argv[1], sys.argv[2]
try:
    import gi
    gi.require_version('GdkPixbuf', '2.0')
    from gi.repository import GdkPixbuf
    for sz in (256, 128, 64, 48):
        pb = GdkPixbuf.Pixbuf.new_from_file_at_scale(svg_path, sz, sz, True)
        out = os.path.join(hicolor, f"{sz}x{sz}", "apps", "winclip.png")
        pb.savev(out, "png", [], [])
except Exception as e:
    import subprocess
    for sz in (256, 128, 64, 48):
        out = os.path.join(hicolor, f"{sz}x{sz}", "apps", "winclip.png")
        subprocess.run(["convert", "-background", "none", "-resize", f"{sz}x{sz}", svg_path, out], check=False)
PYEOF

# Ensure hicolor index.theme exists so gtk-update-icon-cache succeeds in ~/.local/share/icons/hicolor
if [ ! -f "$HICOLOR_DIR/index.theme" ] && [ -f /usr/share/icons/hicolor/index.theme ]; then
    cp /usr/share/icons/hicolor/index.theme "$HICOLOR_DIR/index.theme"
fi
gtk-update-icon-cache -f -t "$HICOLOR_DIR" 2>/dev/null || true

ICON_PNG="$HICOLOR_DIR/256x256/apps/winclip.png"
if [ -f "$ICON_PNG" ]; then
    ICON_VALUE="$ICON_PNG"
else
    ICON_VALUE="$HICOLOR_DIR/scalable/apps/winclip.svg"
fi

sed \
    -e "s|Exec=winclip|Exec=$BIN_DIR/winclip|g" \
    -e "s|Icon=winclip|Icon=$ICON_VALUE|g" \
    "$ROOT_DIR/packaging/winclip.desktop" > "$APP_DIR/winclip.desktop"
update-desktop-database "$APP_DIR" 2>/dev/null || true

echo "==> Installing systemd --user services (always-on, auto-restart)..."
install -m 644 "$ROOT_DIR/packaging/systemd/winclipd.service" "$SYSTEMD_DIR/winclipd.service"
install -m 644 "$ROOT_DIR/packaging/systemd/winclip-ui.service" "$SYSTEMD_DIR/winclip-ui.service"
systemctl --user daemon-reload
systemctl --user enable --now winclipd.service
systemctl --user enable --now winclip-ui.service

# GNOME-specific integration: native St.Widget overlay + FD-passing selection bridge + Super+V / Super+. / Super+;
if command -v gsettings >/dev/null 2>&1 && [[ "${XDG_CURRENT_DESKTOP:-}" == *GNOME* ]]; then
    echo "==> Installing native GNOME Shell extension ($EXT_UUID)..."
    rm -rf "$EXT_DIR"
    mkdir -p "$EXT_DIR"
    cp \
        "$ROOT_DIR/gnome-extension/metadata.json" \
        "$ROOT_DIR/gnome-extension/extension.js" \
        "$ROOT_DIR/gnome-extension/autoPaster.js" \
        "$ROOT_DIR/gnome-extension/selectionBridge.js" \
        "$ROOT_DIR/gnome-extension/caretTracker.js" \
        "$ROOT_DIR/gnome-extension/overlayUi.js" \
        "$ROOT_DIR/gnome-extension/icons.js" \
        "$ROOT_DIR/gnome-extension/stylesheet.css" \
        "$EXT_DIR/"

    # Register extension UUID in GNOME enabled-extensions so it auto-activates on login immediately
    python3 - "$EXT_UUID" << 'PYEOF'
import subprocess, sys, ast
uuid = sys.argv[1]
raw = subprocess.check_output(["gsettings", "get", "org.gnome.shell", "enabled-extensions"], text=True).strip()
if raw.startswith("@as "):
    raw = raw[4:]
try:
    exts = list(ast.literal_eval(raw))
except Exception:
    exts = []
if uuid not in exts:
    exts.append(uuid)
    subprocess.check_call(["gsettings", "set", "org.gnome.shell", "enabled-extensions", str(exts)])
PYEOF

    if command -v gnome-extensions >/dev/null 2>&1; then
        gnome-extensions enable "$EXT_UUID" 2>/dev/null || true
    fi

    echo "==> Configuring GNOME shortcuts (Super+V = Clipboard, Super+. / Super+; = Emoji)..."
    CURRENT_TRAY="$(gsettings get org.gnome.shell.keybindings toggle-message-tray 2>/dev/null || echo "['<Super>m']")"
    if [[ "$CURRENT_TRAY" == *"<Super>v"* ]]; then
        gsettings set org.gnome.shell.keybindings toggle-message-tray "['<Super>m']"
    fi

    python3 - "$BIN_DIR/winclip" << 'PYEOF'
import subprocess, sys, ast

winclip_bin = sys.argv[1]
schema = "org.gnome.settings-daemon.plugins.media-keys"
key = "custom-keybindings"

raw = subprocess.check_output(["gsettings", "get", schema, key], text=True).strip()
if raw.startswith("@as "):
    raw = raw[4:]
try:
    paths = list(ast.literal_eval(raw))
except Exception:
    paths = []

clip_path = "/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/winclip-clipboard/"
emoji_path = "/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/winclip-emoji/"
emoji_semi_path = "/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/winclip-emoji-semi/"

for p in (clip_path, emoji_path, emoji_semi_path):
    if p not in paths:
        paths.append(p)

subprocess.check_call(["gsettings", "set", schema, key, str(paths)])

def bind(path, name, command, binding):
    sub = f"org.gnome.settings-daemon.plugins.media-keys.custom-keybinding:{path}"
    subprocess.check_call(["gsettings", "set", sub, "name", name])
    subprocess.check_call(["gsettings", "set", sub, "command", command])
    subprocess.check_call(["gsettings", "set", sub, "binding", binding])

bind(clip_path, "Clipboard History", f"{winclip_bin} toggle --tab clipboard", "<Super>v")
bind(emoji_path, "Emoji & Symbols", f"{winclip_bin} toggle --tab emoji", "<Super>period")
bind(emoji_semi_path, "Emoji & Symbols (Alt)", f"{winclip_bin} toggle --tab emoji", "<Super>semicolon")
PYEOF
fi

echo ""
echo "WinClip installed and running!"
echo "  • Press Super+V to open Clipboard History"
echo "  • Press Super+. or Super+; to open Emoji, GIF, Kaomoji & Symbols"
echo "  • Open 'Clipboard' from your app menu (or press Ctrl+, inside the popup) for Settings"
if [[ "${XDG_SESSION_TYPE:-}" == "wayland" && "${XDG_CURRENT_DESKTOP:-}" == *GNOME* ]]; then
    if ! gdbus call --session --dest org.gnome.Shell.Extensions.WinClip --object-path /org/gnome/Shell/Extensions/WinClip --method org.gnome.Shell.Extensions.WinClip.Ping >/dev/null 2>&1; then
        echo ""
        echo "  IMPORTANT (one-time GNOME Wayland activation):"
        echo "  Log out and log back in ONCE so GNOME Shell loads the native 'winclip@linux-win-clipboard' extension."
        echo "  Once loaded, the Windows 11 overlay renders natively at your text cursor (caret) and"
        echo "  auto-pastes emojis, kaomoji, symbols, images, and clipboard items directly where your cursor is!"
    fi
fi
