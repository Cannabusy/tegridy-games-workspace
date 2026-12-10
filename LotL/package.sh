#!/usr/bin/env bash
# Builds the Windows package on Linux by cross-compiling (the same result as package.bat):
#   release/LivingWorld/             server.exe, LivingWorld.exe, LivingWorld-editor.exe,
#                                    content/, web/ and the numbered launchers
#   release/LivingWorld-windows.zip  the same folder zipped
# Needs, once:
#   rustup target add x86_64-pc-windows-gnu
#   sudo apt-get install gcc-mingw-w64-x86-64 zip
# Set CARGO_TARGET_DIR to build somewhere else (for example off a shared or network folder).
set -euo pipefail
cd "$(dirname "$0")"

TARGET=x86_64-pc-windows-gnu
TDIR="${CARGO_TARGET_DIR:-target}"
echo "Cross-compiling the server, the game and the editor for Windows..."
cargo build --release --target "$TARGET" \
  --config "target.$TARGET.linker=\"x86_64-w64-mingw32-gcc\"" \
  --bin server --bin livingworld --bin livingworld-editor

BIN="$TDIR/$TARGET/release"
OUT=release/LivingWorld
rm -rf "$OUT" release/LivingWorld-windows.zip
mkdir -p "$OUT"
cp "$BIN/server.exe" "$OUT/server.exe"
cp "$BIN/livingworld.exe" "$OUT/LivingWorld.exe"
cp "$BIN/livingworld-editor.exe" "$OUT/LivingWorld-editor.exe"
cp -r content web "$OUT/"
cp worlds.cfg "$OUT/"
cp packaging/windows/* "$OUT/"

(cd release && zip -qr LivingWorld-windows.zip LivingWorld)
echo
echo "Done: release/LivingWorld/ and release/LivingWorld-windows.zip"
