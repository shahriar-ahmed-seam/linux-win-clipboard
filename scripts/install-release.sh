#!/usr/bin/env bash
set -euo pipefail

# WinClip — Universal One-Line Linux Installer (Zero sudo, Zero Rust required)
# Usage:
#   curl -fsSL https://raw.githubusercontent.com/shahriar-ahmed-seam/linux-win-clipboard/main/scripts/install-release.sh | bash

REPO="shahriar-ahmed-seam/linux-win-clipboard"
ARCH="$(uname -m)"

if [[ "$ARCH" != "x86_64" ]]; then
    echo "Pre-built binaries are currently provided for x86_64 (detected: $ARCH)."
    echo "Please build from source with:"
    echo "  git clone https://github.com/$REPO.git && cd linux-win-clipboard && ./scripts/install.sh"
    exit 1
fi

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

if [[ -n "${WINCLIP_VERSION:-}" ]]; then
    TAG="$WINCLIP_VERSION"
else
    echo "==> Fetching latest WinClip release from GitHub..."
    TAG="$(curl -fsSL "https://api.github.com/repos/$REPO/releases/latest" \
        | grep -m1 '"tag_name"' \
        | sed -E 's/.*"tag_name":\s*"([^"]+)".*/\1/')"
fi

if [[ -z "$TAG" ]]; then
    echo "Error: Could not resolve latest release tag from GitHub." >&2
    exit 1
fi

TARBALL="winclip-${TAG}-linux-x86_64.tar.gz"
BASE_URL="https://github.com/$REPO/releases/download/${TAG}"

echo "==> Downloading $TARBALL..."
curl -fL --progress-bar "$BASE_URL/$TARBALL" -o "$TMP_DIR/$TARBALL"

if curl -fsSL "$BASE_URL/SHA256SUMS.txt" -o "$TMP_DIR/SHA256SUMS.txt" 2>/dev/null; then
    echo "==> Verifying SHA-256 checksum..."
    (cd "$TMP_DIR" && grep "$TARBALL" SHA256SUMS.txt | sha256sum -c -)
fi

echo "==> Extracting and installing WinClip $TAG..."
tar -xzf "$TMP_DIR/$TARBALL" -C "$TMP_DIR"
BUNDLE_DIR="$(find "$TMP_DIR" -maxdepth 1 -type d -name 'winclip-*' | head -n 1)"

if [[ -z "$BUNDLE_DIR" || ! -x "$BUNDLE_DIR/install-prebuilt.sh" ]]; then
    echo "Error: Release bundle layout unexpected." >&2
    exit 1
fi

"$BUNDLE_DIR/install-prebuilt.sh"
