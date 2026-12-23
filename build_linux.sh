#!/usr/bin/env bash
# PersianVM 0.2.1 — Linux build script
# The Linux build has the QEMU gate: the program refuses to open until QEMU
# is installed and its path is entered. It never downloads QEMU by itself.
set -e
cd "$(dirname "$0")"

# One-time system dependencies for the WebKitGTK WebView backend:
#   Debian/Ubuntu : sudo apt install build-essential libwebkit2gtk-4.1-dev libgtk-3-dev
#   Fedora        : sudo dnf install gcc cargo webkit2gtk4.1-devel gtk3-devel
#   Arch          : sudo pacman -S base-devel webkit2gtk-4.1 gtk3
echo "[PersianVM 0.2.1] Building Linux executable (WebView UI)..."

if ! command -v cargo >/dev/null 2>&1; then
  echo "cargo not found. Install Rust first: https://rustup.rs" >&2
  exit 1
fi

cargo build --release

BIN="target/release/persianvm"
if [ -f "$BIN" ]; then
  cp "$BIN" target/release/PersianVM-Linux
  echo ""
  echo "Build completed:"
  echo "  $(pwd)/target/release/PersianVM-Linux"
  echo ""
  echo "Run it with:  ./target/release/PersianVM-Linux"
else
  echo "Build finished but the binary was not found." >&2
  exit 1
fi
