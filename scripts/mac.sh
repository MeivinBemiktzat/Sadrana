#!/usr/bin/env bash
# בונה את dist/Sadrana-<גרסה>.dmg, ליישום אחד לשני סוגי המעבדים. רץ ב-macOS; דרישות: Xcode, ‏Rust, ‏Node, ‏cmake, ‏ninja.
set -euo pipefail
cd "$(dirname "$0")/.."
V=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
export MACOSX_DEPLOYMENT_TARGET=11.0
[ -d ui/node_modules ] || (cd ui && npm ci)
(cd ui && node build.mjs)
for t in aarch64 x86_64; do cargo build --release --locked -p sadrana --target $t-apple-darwin; done
for t in arm64 x64; do [ -f target/engine-out/macos-$t/llama-server ] || scripts/engine.sh macos-$t; done
B=target/mac-pkg; rm -rf $B; mkdir -p $B/dmg dist
C=$B/dmg/Sadrana.app/Contents; mkdir -p $C/MacOS/engine $C/Resources/he.lproj $C/Resources/en.lproj
lipo -create -output $C/MacOS/Sadrana target/{aarch64,x86_64}-apple-darwin/release/sadrana
strip $C/MacOS/Sadrana
lipo -create -output $C/MacOS/engine/llama-server target/engine-out/macos-{arm64,x64}/llama-server
node scripts/licenses.mjs $C/Resources/licenses.txt aarch64-apple-darwin
cat target/engine-out/macos-arm64/LICENSE-* >> $C/Resources/licenses.txt
I=$B/sadrana.iconset; mkdir $I
for s in 16 32 128 256 512; do
  sips -z $s $s installer/mac.png --out $I/icon_${s}x$s.png >/dev/null
  sips -z $((s * 2)) $((s * 2)) installer/mac.png --out $I/icon_${s}x$s@2x.png >/dev/null
done
iconutil -c icns $I -o $C/Resources/sadrana.icns
cat > $C/Info.plist <<E
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>io.sadrana.app</string>
<key>CFBundleName</key><string>Sadrana</string>
<key>CFBundleDisplayName</key><string>Sadrana</string>
<key>CFBundleExecutable</key><string>Sadrana</string>
<key>CFBundleIconFile</key><string>sadrana</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>$V</string>
<key>CFBundleVersion</key><string>$V</string>
<key>CFBundleDevelopmentRegion</key><string>en</string>
<key>LSMinimumSystemVersion</key><string>11.0</string>
<key>LSApplicationCategoryType</key><string>public.app-category.productivity</string>
<key>LSHasLocalizedDisplayName</key><true/>
<key>NSHighResolutionCapable</key><true/>
<key>NSMicrophoneUsageDescription</key><string>Dictation in chat</string>
<key>NSDesktopFolderUsageDescription</key><string>Indexing, searching and organizing your files</string>
<key>NSDocumentsFolderUsageDescription</key><string>Indexing, searching and organizing your files</string>
<key>NSDownloadsFolderUsageDescription</key><string>Indexing, searching and organizing your files</string>
<key>NSRemovableVolumesUsageDescription</key><string>Indexing, searching and backing up your files</string>
<key>NSNetworkVolumesUsageDescription</key><string>Indexing, searching and backing up your files</string>
</dict></plist>
E
echo 'CFBundleDisplayName = "Sadrana";' > $C/Resources/en.lproj/InfoPlist.strings
F="סריקה, חיפוש וסידור של הקבצים שלכם"
cat > $C/Resources/he.lproj/InfoPlist.strings <<E
CFBundleDisplayName = "סדרנא";
NSMicrophoneUsageDescription = "הכתבה בשיחה";
NSDesktopFolderUsageDescription = "$F";
NSDocumentsFolderUsageDescription = "$F";
NSDownloadsFolderUsageDescription = "$F";
NSRemovableVolumesUsageDescription = "$F";
NSNetworkVolumesUsageDescription = "$F";
E
plutil -lint $C/Info.plist $C/Resources/*.lproj/InfoPlist.strings
# חתימה מקומית בלבד: בלעדיה מעבדי Apple אינם מריצים את התוכנה כלל
codesign --force -s - --identifier io.sadrana.engine $C/MacOS/engine/llama-server
codesign --force -s - $B/dmg/Sadrana.app
codesign --verify --deep --strict $B/dmg/Sadrana.app
ln -s /Applications $B/dmg/Applications
for i in 1 2 3; do hdiutil create -quiet -volname Sadrana -srcfolder $B/dmg -format ULFO -ov "dist/Sadrana-$V.dmg" && break; sleep 3; done
ls -l "dist/Sadrana-$V.dmg"
