#!/usr/bin/env bash
# Builds the Windows package on Linux by cross-compiling (the same result as package.bat):
#   release/LotL/             server.exe, LotL.exe, LotL-editor.exe,
#                                    content/, web/ and the numbered launchers
#   release/LotL-windows.zip  the same folder zipped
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
  --bin server --bin lotl --bin lotl-editor

BIN="$TDIR/$TARGET/release"
OUT=release/LotL
rm -rf "$OUT" release/LotL-windows.zip
mkdir -p "$OUT"
cp "$BIN/server.exe" "$OUT/server.exe"
cp "$BIN/lotl.exe" "$OUT/LotL.exe"
cp "$BIN/lotl-editor.exe" "$OUT/LotL-editor.exe"
cp -r content web "$OUT/"
cp worlds.cfg "$OUT/"
cp packaging/windows/* "$OUT/"

(cd release && zip -qr LotL-windows.zip LotL)
echo
echo "Done: release/LotL/ and release/LotL-windows.zip"
