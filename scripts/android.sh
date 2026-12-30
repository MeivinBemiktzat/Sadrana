#!/usr/bin/env bash
# בונה את dist/Sadrana-<גרסה>.apk. דרישות: Rust עם יעדי אנדרואיד, ‏SDK ו-NDK, ‏JDK 17, ‏Node, ‏librsvg.
# לחתימה: SADRANA_KEYSTORE ו-SADRANA_KEYSTORE_PASSWORD. בלעדיהם נחתם במפתח פיתוח.
set -euo pipefail
cd "$(dirname "$0")/.."
V=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
A=android/app/src/main
export ANDROID_NDK=${ANDROID_NDK:-${ANDROID_NDK_HOME:-}}
N=$ANDROID_NDK/toolchains/llvm/prebuilt/linux-x86_64/bin
export LIBCLANG_PATH=${LIBCLANG_PATH:-$(dirname "$(find /usr/lib/llvm-* -name 'libclang*.so*' | sort | tail -1)")}
export BINDGEN_EXTRA_CLANG_ARGS="--sysroot=$ANDROID_NDK/toolchains/llvm/prebuilt/linux-x86_64/sysroot"
[ -d ui/node_modules ] || (cd ui && npm ci)
(cd ui && SADRANA_OLD=1 node build.mjs)
node scripts/android-res.mjs
rm -rf $A/assets/ui $A/jniLibs; mkdir -p $A/assets/ocr
cp -r ui/build $A/assets/ui
node scripts/licenses.mjs $A/assets/licenses.txt aarch64-linux-android sadrana-mobile
data() { # מודלי זיהוי הטקסט של Tesseract
  local L=/usr/share/tesseract-ocr/5/tessdata/$1.traineddata
  [ -f "$A/assets/ocr/$1.traineddata" ] || { [ -f "$L" ] && cp "$L" "$A/assets/ocr/"; } || true
  [ -f "$A/assets/ocr/$1.traineddata" ] || curl -fsSL --retry 4 -o "$A/assets/ocr/$1.traineddata" "https://github.com/tesseract-ocr/tessdata_fast/raw/4.1.0/$1.traineddata"
  echo "$2  $A/assets/ocr/$1.traineddata" | sha256sum -c -
}
data heb 11f9e43ab227f786352a50f75c94c2e9906f1baba86d93276da19da7ce0904db
data eng 7d4322bd2a7749724879683fc3912cb542f19906c83bcc1a52132556427170b2
IFS=, read -ra ABIS <<< "${SADRANA_ABIS:-arm64-v8a,armeabi-v7a,x86_64}"
for a in "${ABIS[@]}"; do
  case $a in
  arm64-v8a) T=aarch64-linux-android C=aarch64-linux-android24 E=android-arm64 ;;
  armeabi-v7a) T=armv7-linux-androideabi C=armv7a-linux-androideabi24 E=android-arm ;;
  x86_64) T=x86_64-linux-android C=x86_64-linux-android24 E=android-x64 ;;
  esac
  U=${T//-/_}
  export "CC_$U=$N/$C-clang" "AR_$U=$N/llvm-ar" "CARGO_TARGET_${U^^}_LINKER=$N/$C-clang" "CARGO_TARGET_${U^^}_RUSTFLAGS=-Clink-arg=-Wl,-z,max-page-size=16384"
  cargo build --release --locked -p sadrana-mobile --target $T
  [ -f target/engine-out/$E/libengineold.so ] || scripts/engine.sh $E
  mkdir -p "$A/jniLibs/$a"
  cp target/$T/release/libsadrana.so target/engine-out/$E/*.so "$A/jniLibs/$a/"
done
cat target/engine-out/$E/LICENSE-*.txt >> $A/assets/licenses.txt
${GRADLE:-gradle} -p android --no-daemon -q :app:assembleRelease
mkdir -p dist; cp android/app/build/outputs/apk/release/app-release.apk "dist/Sadrana-$V.apk"
ls -l "dist/Sadrana-$V.apk"
