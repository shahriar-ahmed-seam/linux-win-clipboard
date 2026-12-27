#!/usr/bin/env bash
set -euo pipefail

# Packages WinClip into:
#   1. dist/winclip-v<VERSION>-linux-x86_64.tar.gz  (universal zero-sudo user-space bundle)
#   2. dist/winclip_<VERSION>_amd64.deb             (Debian / Ubuntu / Pop!_OS / Linux Mint package)
#   3. dist/SHA256SUMS.txt

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

VERSION="${1:-$(grep -m1 '^version' Cargo.toml | sed -E 's/.*"([^"]+)".*/\1/')}"
TAG="v${VERSION}"
DIST_DIR="$ROOT_DIR/dist"
STAGE_DIR="$DIST_DIR/winclip-${TAG}-linux-x86_64"
DEB_DIR="$DIST_DIR/deb-root"

echo "==> Building WinClip $TAG release binaries..."
cargo build --release

rm -rf "$DIST_DIR"
mkdir -p "$STAGE_DIR/bin" "$STAGE_DIR/gnome-extension" "$STAGE_DIR/packaging/systemd" "$STAGE_DIR/packaging/icons"

cp target/release/winclipd target/release/winclip "$STAGE_DIR/bin/"
cp gnome-extension/* "$STAGE_DIR/gnome-extension/"
cp packaging/winclip.desktop "$STAGE_DIR/packaging/"
cp packaging/systemd/* "$STAGE_DIR/packaging/systemd/"
cp packaging/icons/winclip.svg "$STAGE_DIR/packaging/icons/"
cp scripts/uninstall.sh LICENSE README.md "$STAGE_DIR/"

# Rasterize crisp PNG icons into bundle (with fallback to committed assets/logo.png if librsvg2-common is absent)
python3 - "$ROOT_DIR/packaging/icons/winclip.svg" "$ROOT_DIR/assets/logo.png" "$STAGE_DIR/packaging/icons" << 'PYEOF'
import sys, os
svg_path, png_fallback, out_dir = sys.argv[1], sys.argv[2], sys.argv[3]
import gi
gi.require_version('GdkPixbuf', '2.0')
from gi.repository import GdkPixbuf
for sz in (256, 128, 64, 48):
    try:
        pb = GdkPixbuf.Pixbuf.new_from_file_at_scale(svg_path, sz, sz, True)
    except Exception:
        pb = GdkPixbuf.Pixbuf.new_from_file_at_scale(png_fallback, sz, sz, True)
    pb.savev(os.path.join(out_dir, f"winclip-{sz}.png"), "png", [], [])
PYEOF

# Create pre-built zero-sudo installer inside the tarball
cat > "$STAGE_DIR/install-prebuilt.sh" << 'INSTEOF'
#!/usr/bin/env bash
set -euo pipefail

BUNDLE_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
BIN_DIR="$HOME/.local/bin"
SYSTEMD_DIR="$HOME/.config/systemd/user"
AUTOSTART_DIR="$HOME/.config/autostart"
APP_DIR="$HOME/.local/share/applications"
HICOLOR_DIR="$HOME/.local/share/icons/hicolor"
EXT_UUID="winclip@linux-win-clipboard"
EXT_DIR="$HOME/.local/share/gnome-shell/extensions/$EXT_UUID"

mkdir -p "$BIN_DIR" "$SYSTEMD_DIR" "$APP_DIR" \
    "$HICOLOR_DIR/scalable/apps" \
    "$HICOLOR_DIR/256x256/apps" \
    "$HICOLOR_DIR/128x128/apps" \
    "$HICOLOR_DIR/64x64/apps" \
    "$HICOLOR_DIR/48x48/apps"

systemctl --user stop winclip-ui.service winclipd.service 2>/dev/null || true
pkill -x winclipd 2>/dev/null || true
pkill -x winclip 2>/dev/null || true
sleep 0.2

echo "==> Installing WinClip binaries to $BIN_DIR..."
install -m 755 "$BUNDLE_DIR/bin/winclipd" "$BIN_DIR/winclipd"
install -m 755 "$BUNDLE_DIR/bin/winclip" "$BIN_DIR/winclip"

echo "==> Installing Fluent icons and desktop launcher..."
install -m 644 "$BUNDLE_DIR/packaging/icons/winclip.svg" "$HICOLOR_DIR/scalable/apps/winclip.svg"
for sz in 256 128 64 48; do
    if [[ -f "$BUNDLE_DIR/packaging/icons/winclip-${sz}.png" ]]; then
        install -m 644 "$BUNDLE_DIR/packaging/icons/winclip-${sz}.png" "$HICOLOR_DIR/${sz}x${sz}/apps/winclip.png"
    fi
done

if [[ ! -f "$HICOLOR_DIR/index.theme" && -f /usr/share/icons/hicolor/index.theme ]]; then
    cp /usr/share/icons/hicolor/index.theme "$HICOLOR_DIR/index.theme"
fi
gtk-update-icon-cache -f -t "$HICOLOR_DIR" 2>/dev/null || true

ICON_VALUE="$HICOLOR_DIR/256x256/apps/winclip.png"
[[ -f "$ICON_VALUE" ]] || ICON_VALUE="$HICOLOR_DIR/scalable/apps/winclip.svg"

sed \
    -e "s|Exec=winclip|Exec=$BIN_DIR/winclip|g" \
    -e "s|Icon=winclip|Icon=$ICON_VALUE|g" \
    "$BUNDLE_DIR/packaging/winclip.desktop" > "$APP_DIR/winclip.desktop"
update-desktop-database "$APP_DIR" 2>/dev/null || true

if command -v systemctl >/dev/null 2>&1 && systemctl --user status >/dev/null 2>&1; then
    echo "==> Enabling always-on systemd --user services..."
    install -m 644 "$BUNDLE_DIR/packaging/systemd/winclipd.service" "$SYSTEMD_DIR/winclipd.service"
    install -m 644 "$BUNDLE_DIR/packaging/systemd/winclip-ui.service" "$SYSTEMD_DIR/winclip-ui.service"
    systemctl --user daemon-reload
    systemctl --user enable --now winclipd.service
    systemctl --user enable --now winclip-ui.service
else
    echo "==> Installing XDG autostart entries..."
    mkdir -p "$AUTOSTART_DIR"
    cat > "$AUTOSTART_DIR/winclipd.desktop" << EOF
[Desktop Entry]
Type=Application
Name=WinClip Daemon
Exec=$BIN_DIR/winclipd
X-GNOME-Autostart-enabled=true
NoDisplay=true
EOF
    cat > "$AUTOSTART_DIR/winclip-ui.desktop" << EOF
[Desktop Entry]
Type=Application
Name=WinClip Resident UI
Exec=$BIN_DIR/winclip --hidden
X-GNOME-Autostart-enabled=true
NoDisplay=true
EOF
    nohup "$BIN_DIR/winclipd" >/dev/null 2>&1 &
    sleep 0.3
    nohup "$BIN_DIR/winclip" --hidden >/dev/null 2>&1 &
fi

if command -v gsettings >/dev/null 2>&1 && [[ "${XDG_CURRENT_DESKTOP:-}" == *GNOME* ]]; then
    echo "==> Installing native GNOME Shell extension ($EXT_UUID)..."
    rm -rf "$EXT_DIR"
    mkdir -p "$EXT_DIR"
    cp "$BUNDLE_DIR/gnome-extension/"* "$EXT_DIR/"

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
    command -v gnome-extensions >/dev/null 2>&1 && gnome-extensions enable "$EXT_UUID" 2>/dev/null || true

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
echo "  • Open 'Clipboard' from your app launcher (or press Ctrl+, inside the popup) for Settings"
if [[ "${XDG_SESSION_TYPE:-}" == "wayland" && "${XDG_CURRENT_DESKTOP:-}" == *GNOME* ]]; then
    if ! gdbus call --session --dest org.gnome.Shell.Extensions.WinClip --object-path /org/gnome/Shell/Extensions/WinClip --method org.gnome.Shell.Extensions.WinClip.Ping >/dev/null 2>&1; then
        echo ""
        echo "  One-time GNOME Wayland step: log out and log back in once so GNOME Shell"
        echo "  activates the native caret-anchored overlay & auto-paste extension."
    fi
fi
INSTEOF
chmod +x "$STAGE_DIR/install-prebuilt.sh" "$STAGE_DIR/uninstall.sh"

TARBALL="winclip-${TAG}-linux-x86_64.tar.gz"
echo "==> Creating $DIST_DIR/$TARBALL..."
tar -czf "$DIST_DIR/$TARBALL" -C "$DIST_DIR" "winclip-${TAG}-linux-x86_64"

# Build native .deb package if dpkg-deb is available
if command -v dpkg-deb >/dev/null 2>&1; then
    echo "==> Building Debian/Ubuntu package winclip_${VERSION}_amd64.deb..."
    mkdir -p \
        "$DEB_DIR/DEBIAN" \
        "$DEB_DIR/usr/bin" \
        "$DEB_DIR/usr/lib/systemd/user" \
        "$DEB_DIR/usr/share/applications" \
        "$DEB_DIR/usr/share/icons/hicolor/scalable/apps" \
        "$DEB_DIR/usr/share/icons/hicolor/256x256/apps" \
        "$DEB_DIR/usr/share/icons/hicolor/128x128/apps" \
        "$DEB_DIR/usr/share/icons/hicolor/64x64/apps" \
        "$DEB_DIR/usr/share/icons/hicolor/48x48/apps" \
        "$DEB_DIR/usr/share/gnome-shell/extensions/winclip@linux-win-clipboard"

    install -m 755 target/release/winclipd "$DEB_DIR/usr/bin/winclipd"
    install -m 755 target/release/winclip "$DEB_DIR/usr/bin/winclip"
    install -m 644 packaging/icons/winclip.svg "$DEB_DIR/usr/share/icons/hicolor/scalable/apps/winclip.svg"
    for sz in 256 128 64 48; do
        install -m 644 "$STAGE_DIR/packaging/icons/winclip-${sz}.png" \
            "$DEB_DIR/usr/share/icons/hicolor/${sz}x${sz}/apps/winclip.png"
    done
    install -m 644 packaging/winclip.desktop "$DEB_DIR/usr/share/applications/winclip.desktop"
    install -m 644 gnome-extension/* "$DEB_DIR/usr/share/gnome-shell/extensions/winclip@linux-win-clipboard/"

    sed 's|%h/.local/bin/winclipd|/usr/bin/winclipd|g' packaging/systemd/winclipd.service \
        > "$DEB_DIR/usr/lib/systemd/user/winclipd.service"
    sed 's|%h/.local/bin/winclip|/usr/bin/winclip|g' packaging/systemd/winclip-ui.service \
        > "$DEB_DIR/usr/lib/systemd/user/winclip-ui.service"

    # Per-user setup helper installed to /usr/bin/winclip-setup for .deb users
    cat > "$DEB_DIR/usr/bin/winclip-setup" << 'SETUPEOF'
#!/usr/bin/env bash
set -euo pipefail
systemctl --user daemon-reload
systemctl --user enable --now winclipd.service winclip-ui.service
if command -v gsettings >/dev/null 2>&1 && [[ "${XDG_CURRENT_DESKTOP:-}" == *GNOME* ]]; then
    python3 - << 'PYEOF'
import subprocess, ast
uuid = "winclip@linux-win-clipboard"
raw = subprocess.check_output(["gsettings", "get", "org.gnome.shell", "enabled-extensions"], text=True).strip()
if raw.startswith("@as "): raw = raw[4:]
try: exts = list(ast.literal_eval(raw))
except Exception: exts = []
if uuid not in exts:
    exts.append(uuid)
    subprocess.check_call(["gsettings", "set", "org.gnome.shell", "enabled-extensions", str(exts)])
tray = subprocess.check_output(["gsettings", "get", "org.gnome.shell.keybindings", "toggle-message-tray"], text=True).strip()
if "<Super>v" in tray:
    subprocess.check_call(["gsettings", "set", "org.gnome.shell.keybindings", "toggle-message-tray", "['<Super>m']"])
schema = "org.gnome.settings-daemon.plugins.media-keys"
raw_k = subprocess.check_output(["gsettings", "get", schema, "custom-keybindings"], text=True).strip()
if raw_k.startswith("@as "): raw_k = raw_k[4:]
try: paths = list(ast.literal_eval(raw_k))
except Exception: paths = []
entries = [
    ("/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/winclip-clipboard/", "Clipboard History", "/usr/bin/winclip toggle --tab clipboard", "<Super>v"),
    ("/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/winclip-emoji/", "Emoji & Symbols", "/usr/bin/winclip toggle --tab emoji", "<Super>period"),
    ("/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/winclip-emoji-semi/", "Emoji & Symbols (Alt)", "/usr/bin/winclip toggle --tab emoji", "<Super>semicolon"),
]
for p, _, _, _ in entries:
    if p not in paths: paths.append(p)
subprocess.check_call(["gsettings", "set", schema, "custom-keybindings", str(paths)])
for p, name, cmd, bind in entries:
    sub = f"org.gnome.settings-daemon.plugins.media-keys.custom-keybinding:{p}"
    subprocess.check_call(["gsettings", "set", sub, "name", name])
    subprocess.check_call(["gsettings", "set", sub, "command", cmd])
    subprocess.check_call(["gsettings", "set", sub, "binding", bind])
PYEOF
fi
echo "WinClip user services, GNOME extension, and Super+V / Super+. shortcuts are enabled!"
echo "If you are on GNOME Wayland, log out and log back in once to activate the native overlay."
SETUPEOF
    chmod +x "$DEB_DIR/usr/bin/winclip-setup"

    INSTALLED_KB="$(du -sk "$DEB_DIR/usr" | awk '{print $1}')"
    cat > "$DEB_DIR/DEBIAN/control" << CTRLEOF
Package: winclip
Version: ${VERSION}
Section: utils
Priority: optional
Architecture: amd64
Installed-Size: ${INSTALLED_KB}
Depends: libc6 (>= 2.35), libgtk-3-0t64 | libgtk-3-0, libglib2.0-0t64 | libglib2.0-0, libcairo2
Recommends: fonts-noto-color-emoji, python3
Maintainer: Shahriar Ahmed Seam <shahriarseam17@gmail.com>
Homepage: https://github.com/shahriar-ahmed-seam/linux-win-clipboard
Description: Windows 11 Clipboard History, Emoji, GIF, Kaomoji & Symbols for Linux
 Native, built-in-grade Windows 11 Fluent clipboard history, emoji, GIF,
 kaomoji, and symbol picker written in Rust with native GNOME Wayland
 caret-anchored overlay and auto-paste support.
CTRLEOF

    cat > "$DEB_DIR/DEBIAN/postinst" << 'POSTEOF'
#!/bin/sh
set -e
gtk-update-icon-cache -f -t /usr/share/icons/hicolor >/dev/null 2>&1 || true
update-desktop-database /usr/share/applications >/dev/null 2>&1 || true
echo ""
echo "WinClip installed! Run 'winclip-setup' (without sudo) to enable background services and Super+V shortcuts."
POSTEOF
    chmod 755 "$DEB_DIR/DEBIAN/postinst"

    dpkg-deb --build --root-owner-group "$DEB_DIR" "$DIST_DIR/winclip_${VERSION}_amd64.deb"
    rm -rf "$DEB_DIR"
fi

rm -rf "$STAGE_DIR"
(cd "$DIST_DIR" && sha256sum winclip-* winclip_* > SHA256SUMS.txt)
echo ""
echo "==> Release artifacts ready in $DIST_DIR:"
ls -lh "$DIST_DIR"
