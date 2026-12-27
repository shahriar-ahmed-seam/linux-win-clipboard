#!/usr/bin/env bash
set -euo pipefail

BIN_DIR="$HOME/.local/bin"
SYSTEMD_DIR="$HOME/.config/systemd/user"
APP_DIR="$HOME/.local/share/applications"
HICOLOR_DIR="$HOME/.local/share/icons/hicolor"
EXT_UUID="winclip@linux-win-clipboard"
EXT_DIR="$HOME/.local/share/gnome-shell/extensions/$EXT_UUID"

echo "==> Stopping and disabling systemd --user services..."
systemctl --user disable --now winclip-ui.service winclipd.service 2>/dev/null || true
rm -f "$SYSTEMD_DIR/winclip-ui.service" "$SYSTEMD_DIR/winclipd.service"
rm -f "$HOME/.config/autostart/winclipd.desktop" "$HOME/.config/autostart/winclip-ui.desktop"
systemctl --user daemon-reload 2>/dev/null || true

echo "==> Removing binaries, desktop entry, and icons..."
rm -f "$BIN_DIR/winclip" "$BIN_DIR/winclipd"
rm -f "$APP_DIR/winclip.desktop"
rm -f \
    "$HICOLOR_DIR/scalable/apps/winclip.svg" \
    "$HICOLOR_DIR/256x256/apps/winclip.png" \
    "$HICOLOR_DIR/128x128/apps/winclip.png" \
    "$HICOLOR_DIR/64x64/apps/winclip.png" \
    "$HICOLOR_DIR/48x48/apps/winclip.png"
gtk-update-icon-cache -f -t "$HICOLOR_DIR" 2>/dev/null || true
update-desktop-database "$APP_DIR" 2>/dev/null || true

if command -v gnome-extensions >/dev/null 2>&1; then
    gnome-extensions disable "$EXT_UUID" 2>/dev/null || true
fi
rm -rf "$EXT_DIR"

if command -v gsettings >/dev/null 2>&1 && [[ "${XDG_CURRENT_DESKTOP:-}" == *GNOME* ]]; then
    echo "==> Restoring GNOME extensions list and shortcuts..."
    gsettings reset org.gnome.shell.keybindings toggle-message-tray 2>/dev/null || true
    python3 - "$EXT_UUID" << 'PYEOF'
import subprocess, sys, ast

uuid = sys.argv[1]
raw_e = subprocess.check_output(["gsettings", "get", "org.gnome.shell", "enabled-extensions"], text=True).strip()
if raw_e.startswith("@as "):
    raw_e = raw_e[4:]
try:
    exts = [x for x in ast.literal_eval(raw_e) if x != uuid]
    subprocess.check_call(["gsettings", "set", "org.gnome.shell", "enabled-extensions", str(exts)])
except Exception:
    pass

schema = "org.gnome.settings-daemon.plugins.media-keys"
key = "custom-keybindings"
raw = subprocess.check_output(["gsettings", "get", schema, key], text=True).strip()
if raw.startswith("@as "):
    raw = raw[4:]
try:
    paths = list(ast.literal_eval(raw))
except Exception:
    paths = []
remove = {
    "/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/winclip-clipboard/",
    "/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/winclip-emoji/",
    "/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/winclip-emoji-semi/",
}
paths = [p for p in paths if p not in remove]
subprocess.check_call(["gsettings", "set", schema, key, str(paths)])
PYEOF
fi

echo "WinClip uninstalled. Your saved history database remains in ~/.local/share/winclip/ (delete manually if desired)."
