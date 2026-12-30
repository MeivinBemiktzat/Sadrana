#!/usr/bin/env bash
# בניית מנוע המודלים המקומי: llama-server מתוך Spark Edge, בגרסה נעולה.
# שימוש: engine.sh linux|windows|macos|android-arm64|android-arm|android-x64 [תיקיית בנייה]
set -euo pipefail
REPO=https://github.com/menachem-dadon/spark-edge.git
REV=a9c28fc8e7ea0b19d9009ec718c723118fab5fed
T=$1
R=$(cd "$(dirname "$0")/.." && pwd)
W=${2:-$R/target/engine}
SRC=${SPARK_EDGE_SRC:-$W/src}
OUT=$R/target/engine-out/$T
if [ ! -f "$SRC/CMakeLists.txt" ]; then
  mkdir -p "$SRC"
  git -C "$SRC" init -q
  GIT_LFS_SKIP_SMUDGE=1 git -C "$SRC" fetch -q --depth 1 "$REPO" "$REV"
  GIT_LFS_SKIP_SMUDGE=1 git -C "$SRC" checkout -q FETCH_HEAD
  # ב-macOS אין הבדל בין VERSION ל-version, והקובץ הזה נטען במקום הכותרת <version> של ספריית התקן
  mv "$SRC/VERSION" "$SRC/VERSION.txt"
  sed -i.bak 's#/VERSION"#/VERSION.txt"#' "$SRC/tools/sparkmoe/CMakeLists.txt"
fi
A=(-G Ninja -S "$SRC" -B "$W/$T" -DCMAKE_BUILD_TYPE=Release -DBUILD_SHARED_LIBS=OFF -DGGML_NATIVE=OFF -DGGML_OPENMP=OFF
  -DLLAMA_BUILD_UI=OFF -DLLAMA_USE_PREBUILT_UI=OFF -DLLAMA_BUILD_SERVER=ON -DLLAMA_BUILD_TESTS=OFF -DLLAMA_BUILD_EXAMPLES=OFF
  -DLLAMA_BUILD_APP=OFF -DLLAMA_OPENSSL=OFF -DSPARKMOE_WEBVIEW2=OFF)
FIX="-include $R/scripts/int128.h"
SEC="-ffunction-sections -fdata-sections"
rm -rf "$OUT"
mkdir -p "$OUT"
E=
# הזרמת המומחים מקושרת ישירות לקוד המעבד, ולכן כל דור מעבדים מקבל קובץ משלו. סדרנא בוחרת בזמן ההפעלה.
make() { # שם הקובץ, דגלים
  local n=$1; shift
  cmake "${A[@]}" "$@" >"$W/$T.cmake.log" || { tail -30 "$W/$T.cmake.log"; exit 1; }
  ninja -C "$W/$T" llama-server >"$W/$T.ninja.log" 2>&1 || { grep -m12 -A3 'error:\|undefined\|Undefined' "$W/$T.ninja.log"; tail -15 "$W/$T.ninja.log"; exit 1; }
  cp "$W/$T/bin/llama-server$E" "$OUT/$n"
}
NEW=(-DGGML_SSE42=ON -DGGML_AVX=ON -DGGML_AVX2=ON -DGGML_FMA=ON -DGGML_F16C=ON -DGGML_BMI2=ON)
OLD=(-DGGML_SSE42=OFF -DGGML_AVX=OFF -DGGML_AVX2=OFF -DGGML_FMA=OFF -DGGML_F16C=OFF -DGGML_BMI2=OFF)
mkdir -p "$W"
case $T in
linux)
  A+=("-DCMAKE_C_FLAGS=$SEC" "-DCMAKE_CXX_FLAGS=$SEC" "-DCMAKE_EXE_LINKER_FLAGS=-static-libstdc++ -static-libgcc -Wl,--gc-sections -s")
  make llama-server "${NEW[@]}"
  make llama-server-old "${OLD[@]}" ;;
windows)
  # כותרות mingw ישנות מכירות את בקרת החשמל החדשה רק בחלקה, ולכן קוד ה-C מקומפל לגרסת בסיס
  A+=(-DCMAKE_SYSTEM_NAME=Windows -DCMAKE_SYSTEM_PROCESSOR=x86_64 -DCMAKE_C_COMPILER=x86_64-w64-mingw32-gcc-posix -DCMAKE_CXX_COMPILER=x86_64-w64-mingw32-g++-posix -DCMAKE_RC_COMPILER=x86_64-w64-mingw32-windres
    "-DCMAKE_C_FLAGS=$SEC -D_WIN32_WINNT=0x0601" "-DCMAKE_CXX_FLAGS=$SEC -D_WIN32_WINNT=0x0A00" "-DCMAKE_EXE_LINKER_FLAGS=-static -Wl,--gc-sections -s")
  E=.exe
  make llama-server.exe "${NEW[@]}"
  make llama-server-old.exe "${OLD[@]}" ;;
macos-arm64)
  A+=("-DCMAKE_CXX_FLAGS=$FIX" -DCMAKE_OSX_DEPLOYMENT_TARGET=11.0 -DCMAKE_OSX_ARCHITECTURES=arm64 -DGGML_METAL=ON -DGGML_METAL_EMBED_LIBRARY=ON "-DCMAKE_EXE_LINKER_FLAGS=-Wl,-dead_strip")
  make llama-server; strip "$OUT/llama-server" ;;
macos-x64)
  A+=("-DCMAKE_CXX_FLAGS=$FIX" -DCMAKE_SYSTEM_NAME=Darwin -DCMAKE_SYSTEM_PROCESSOR=x86_64 -DCMAKE_OSX_DEPLOYMENT_TARGET=11.0 -DCMAKE_OSX_ARCHITECTURES=x86_64 -DGGML_METAL=OFF -DGGML_BLAS=OFF "-DCMAKE_EXE_LINKER_FLAGS=-Wl,-dead_strip")
  make llama-server "${NEW[@]}"; strip "$OUT/llama-server" ;;
android-*)
  [ $T = android-arm ] && FIX=
  L="-static-libstdc++ -Wl,--gc-sections -s -Wl,-z,max-page-size=16384"
  A+=(-DCMAKE_TOOLCHAIN_FILE="$ANDROID_NDK/build/cmake/android.toolchain.cmake" -DANDROID_PLATFORM=android-24 -DANDROID_STL=c++_static "-DCMAKE_C_FLAGS=$SEC" "-DCMAKE_CXX_FLAGS=$SEC $FIX" "-DCMAKE_EXE_LINKER_FLAGS=$L" -DLLAMA_SUBPROCESS=OFF)
  # באנדרואיד מותר להפעיל רק קבצים ששמם כשל ספרייה ושהותקנו עם האפליקציה
  case $T in
  android-arm64)
    A+=(-DANDROID_ABI=arm64-v8a)
    make libengine.so -DGGML_CPU_ARM_ARCH=armv8.2-a+dotprod+fp16
    make libengineold.so -DGGML_CPU_ARM_ARCH=armv8-a ;;
  android-arm) A+=(-DANDROID_ABI=armeabi-v7a -DANDROID_ARM_NEON=ON -DGGML_LLAMAFILE=OFF); make libengineold.so ;;
  android-x64) A+=(-DANDROID_ABI=x86_64); make libengineold.so "${OLD[@]}" ;;
  esac ;;
*) echo "יעד לא מוכר: $T"; exit 2 ;;
esac
cp "$SRC/LICENSE" "$OUT/LICENSE-llama.cpp.txt"
cp "$SRC/LICENSE-SPARKMOE-NONCOMMERCIAL.md" "$OUT/LICENSE-Spark-Edge.txt"
ls -la "$OUT"
