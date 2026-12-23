#!/usr/bin/env bash
# בונה את dist/Sadrana-Setup-<גרסה>.exe. דרישות: Rust, ‏mingw-w64, ‏Node, ‏NSIS, ‏librsvg/Pillow.
set -euo pipefail
cd "$(dirname "$0")/.."
T=x86_64-pc-windows-gnu
V=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
[ -d ui/node_modules ] || (cd ui && npm ci)
(cd ui && node build.mjs)
cargo build --release --locked --target $T -p sadrana
BIN=$PWD/target/installer; rm -rf "$BIN"; mkdir -p "$BIN" dist
cp target/$T/release/sadrana.exe "$BIN/"
cp "$(ls -t target/$T/release/build/webview2-com-sys-*/out/x64/WebView2Loader.dll | head -1)" "$BIN/"
node scripts/licenses.mjs "$BIN/licenses.txt"
python3 scripts/side.py "$BIN/side.bmp"
(cd installer && makensis -V2 -INPUTCHARSET UTF8 -DVERSION="$V" -DBIN="$BIN" -DART="$BIN" -DOUT="../dist/Sadrana-Setup-$V.exe" sadrana.nsi)
ls -l dist/Sadrana-Setup-$V.exe
