#!/usr/bin/env bash
# בונה ב-dist חבילות deb, ‏rpm ו-AppImage. דרישות: Rust, ‏Node, ‏cmake, ‏ninja, ‏rpm, ‏squashfs-tools וחבילות הפיתוח של WebKitGTK 4.1 ו-ALSA.
# לתאימות להפצות ותיקות בונים ב-Ubuntu 22.04.
set -euo pipefail
cd "$(dirname "$0")/.."
V=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
[ -d ui/node_modules ] || (cd ui && npm ci)
(cd ui && node build.mjs)
cargo build --release --locked -p sadrana
[ -f target/engine-out/linux/llama-server ] || scripts/engine.sh linux
B=$PWD/target/linux-pkg; rm -rf "$B"; mkdir -p "$B" dist
R=$B/root
install -Dm755 target/release/sadrana "$R/usr/lib/sadrana/sadrana"
strip "$R/usr/lib/sadrana/sadrana"
install -Dm755 -t "$R/usr/lib/sadrana/engine" target/engine-out/linux/llama-server*
install -Dm644 -t "$R/usr/lib/sadrana/engine" target/engine-out/linux/LICENSE-*
mkdir -p "$R/usr/bin" "$R/usr/share/doc/sadrana"
ln -s ../lib/sadrana/sadrana "$R/usr/bin/sadrana"
node scripts/licenses.mjs "$R/usr/share/doc/sadrana/copyright" x86_64-unknown-linux-gnu
chmod 644 "$R/usr/share/doc/sadrana/copyright"
install -Dm644 installer/logo.png "$R/usr/share/icons/hicolor/512x512/apps/sadrana.png"
install -Dm644 installer/sadrana.desktop "$R/usr/share/applications/sadrana.desktop"

D=$B/deb; cp -a "$R" "$D"; mkdir "$D/DEBIAN"
cat > "$D/DEBIAN/control" <<E
Package: sadrana
Version: $V
Architecture: amd64
Maintainer: Sadrana <noreply@users.noreply.github.com>
Installed-Size: $(du -sk "$R" | cut -f1)
Depends: libwebkit2gtk-4.1-0, libgtk-3-0t64 | libgtk-3-0, libasound2t64 | libasound2, xdg-utils
Recommends: tesseract-ocr, tesseract-ocr-heb, libayatana-appindicator3-1, libnotify-bin
Section: utils
Priority: optional
Homepage: https://github.com/MeivinBemiktzat/Sadrana
Description: File, knowledge and automation manager
 Sadrana indexes local files, finds, organizes and backs them up, and answers
 requests in Hebrew or English with Gemini or with a model that runs locally.
E
dpkg-deb --build --root-owner-group -Zxz "$D" "dist/sadrana_${V}_amd64.deb" >/dev/null

cat > "$B/sadrana.spec" <<E
Name: sadrana
Version: $V
Release: 1
Summary: File, knowledge and automation manager
License: MIT and others
URL: https://github.com/MeivinBemiktzat/Sadrana
AutoReqProv: no
Requires: libwebkit2gtk-4.1.so.0()(64bit), libgtk-3.so.0()(64bit), libasound.so.2()(64bit), xdg-utils
Recommends: tesseract, tesseract-langpack-heb, libayatana-appindicator-gtk3, libnotify
%description
Sadrana indexes local files, finds, organizes and backs them up, and answers
requests in Hebrew or English with Gemini or with a model that runs locally.
%install
cp -a "$R/." %{buildroot}/
%files
/usr/bin/sadrana
/usr/lib/sadrana
/usr/share/applications/sadrana.desktop
/usr/share/icons/hicolor/512x512/apps/sadrana.png
/usr/share/doc/sadrana
E
rpmbuild -bb --quiet --define "_topdir $B/rpm" --define "__strip /bin/true" --define "debug_package %{nil}" --define "_build_id_links none" --define "_binary_payload w19.zstdio" "$B/sadrana.spec"
cp "$B"/rpm/RPMS/x86_64/*.rpm "dist/sadrana-$V-1.x86_64.rpm"

A=$B/AppDir; cp -a "$R" "$A"
cp installer/sadrana.desktop installer/logo.png "$A/"; mv "$A/logo.png" "$A/sadrana.png"; ln -s sadrana.png "$A/.DirIcon"
cat > "$A/AppRun" <<'E'
#!/bin/sh
if ! ldconfig -p 2>/dev/null | grep -q libwebkit2gtk-4.1.so.0 && ! ls /usr/lib*/libwebkit2gtk-4.1.so.0 /usr/lib/*/libwebkit2gtk-4.1.so.0 >/dev/null 2>&1; then
  M="Sadrana needs WebKitGTK 4.1. Debian/Ubuntu: libwebkit2gtk-4.1-0, Fedora: webkit2gtk4.1, Arch: webkit2gtk-4.1"
  zenity --error --text="$M" 2>/dev/null || kdialog --error "$M" 2>/dev/null || echo "$M" >&2
  exit 1
fi
exec "$APPDIR/usr/lib/sadrana/sadrana" "$@"
E
chmod +x "$A/AppRun"
RT=$PWD/target/appimage-runtime
echo "2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d  $RT" | sha256sum -c --status 2>/dev/null || curl -fsSL --retry 4 -o "$RT" https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-x86_64
echo "2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d  $RT" | sha256sum -c -
mksquashfs "$A" "$B/app.squashfs" -root-owned -noappend -quiet -no-progress -comp zstd
O=dist/Sadrana-$V-x86_64.AppImage
cat "$RT" "$B/app.squashfs" > "$O"; chmod +x "$O"
ls -l dist/*"$V"*
