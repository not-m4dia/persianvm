#!/usr/bin/env bash
# PersianVM — build the Android APK without Gradle.
#
# Works on CI (GitHub Actions ubuntu runners) and locally. Configure via
# environment variables (sensible fallbacks when ANDROID_HOME is set):
#   ANDROID_NDK_HOME      e.g. /usr/local/lib/android/sdk/ndk/27.2.12479018
#   ANDROID_BUILD_TOOLS   e.g. /usr/local/lib/android/sdk/build-tools/34.0.0
#   ANDROID_PLATFORM_JAR  e.g. /usr/local/lib/android/sdk/platforms/android-34/android.jar
#   ANDROID_API           clang wrapper API level (default 24)
#
# Output: target/android/PersianVM-<version>-android.apk (self-signed).
set -euo pipefail

PROJ="$(cd "$(dirname "$0")/.." && pwd)"
OUT_DIR="$PROJ/target/android"
VERSION=$(grep -m1 '^version' "$PROJ/Cargo.toml" | sed 's/.*"\(.*\)".*/\1/')
OUT_APK="$OUT_DIR/PersianVM-$VERSION-android.apk"

export PATH="$HOME/.cargo/bin:$PATH"
# Prefer a modern JDK when available (GitHub runners export JAVA_HOME_17_X64).
if [ -n "${JAVA_HOME_17_X64:-}" ]; then
  export PATH="$JAVA_HOME_17_X64/bin:$PATH"
fi

# ── locate the Android toolchain ────────────────────────────────────────────
ANDROID_HOME_DEFAULT="${ANDROID_HOME:-/usr/local/lib/android/sdk}"

if [ -z "${ANDROID_NDK_HOME:-}" ]; then
  ANDROID_NDK_HOME=$(ls -d "$ANDROID_HOME_DEFAULT"/ndk/* 2>/dev/null | sort -V | tail -1)
fi
if [ -z "${ANDROID_BUILD_TOOLS:-}" ]; then
  ANDROID_BUILD_TOOLS=$(ls -d "$ANDROID_HOME_DEFAULT"/build-tools/* 2>/dev/null | sort -V | tail -1)
fi
if [ -z "${ANDROID_PLATFORM_JAR:-}" ]; then
  ANDROID_PLATFORM_JAR="$ANDROID_HOME_DEFAULT/platforms/android-34/android.jar"
fi
API="${ANDROID_API:-24}"

echo "NDK:      $ANDROID_NDK_HOME"
echo "BT:       $ANDROID_BUILD_TOOLS"
echo "PLATFORM: $ANDROID_PLATFORM_JAR"
test -x "$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin/clang"
test -f "$ANDROID_PLATFORM_JAR"

TC="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin"
AAPT2="$ANDROID_BUILD_TOOLS/aapt2"

# ── Rust cross-compilation for the three ABIs ───────────────────────────────
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$TC/aarch64-linux-android${API}-clang"
export CARGO_TARGET_ARMV7_LINUX_ANDROIDEABI_LINKER="$TC/armv7a-linux-androideabi${API}-clang"
export CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER="$TC/x86_64-linux-android${API}-clang"
export CC_aarch64_linux_android="$TC/aarch64-linux-android${API}-clang"
export CC_armv7_linux_androideabi="$TC/armv7a-linux-androideabi${API}-clang"
export CC_x86_64_linux_android="$TC/x86_64-linux-android${API}-clang"
export AR_aarch64_linux_android="$TC/llvm-ar"
export AR_armv7_linux_androideabi="$TC/llvm-ar"
export AR_x86_64_linux_android="$TC/llvm-ar"

echo "== cargo build (3 ABIs) =="
cd "$PROJ"
for triple in aarch64-linux-android armv7-linux-androideabi x86_64-linux-android; do
  echo "-- $triple"
  cargo build --release --lib --target "$triple"
done

# ── resources + manifest ────────────────────────────────────────────────────
echo "== aapt2 =="
rm -rf "$OUT_DIR" && mkdir -p "$OUT_DIR/gen" "$OUT_DIR/classes" "$OUT_DIR/dex"
"$AAPT2" compile --dir "$PROJ/android/res" -o "$OUT_DIR/res.zip"
"$AAPT2" link -o "$OUT_DIR/base.apk" \
  -I "$ANDROID_PLATFORM_JAR" \
  --manifest "$PROJ/android/AndroidManifest.xml" \
  -R "$OUT_DIR/res.zip" \
  --java "$OUT_DIR/gen" \
  --min-sdk-version 24 --target-sdk-version 34 \
  --version-code 23 --version-name "$VERSION" \
  --auto-add-overlay

# ── Java → dex ──────────────────────────────────────────────────────────────
echo "== javac + d8 =="
javac -source 11 -target 11 -nowarn \
  -classpath "$ANDROID_PLATFORM_JAR" \
  -d "$OUT_DIR/classes" \
  "$OUT_DIR/gen/com/persianvm/app/R.java" \
  "$PROJ/android/java/com/persianvm/app/MainActivity.java"

D8_JAR_LOCAL="${D8_JAR:-}"
run_d8() {
  local out="$1"; shift
  java -cp "$D8_JAR_LOCAL" com.android.tools.r8.D8 \
    --release --lib "$ANDROID_PLATFORM_JAR" --min-api 24 \
    --output "$out" "$@"
}

if [ -z "$D8_JAR_LOCAL" ]; then
  D8_JAR_LOCAL="$ANDROID_BUILD_TOOLS/lib/d8.jar"
  # The d8 shipped with build-tools 34 (8.2.2) crashes with an internal
  # NullPointerException on classes that contain anonymous inner classes
  # (the file chooser client). A newer R8 build handles them fine, so fall
  # back to downloading it when the bundled d8 fails.
  if ! run_d8 "$OUT_DIR/dex" $(find "$OUT_DIR/classes" -name '*.class') >/dev/null 2>&1 \
     || [ ! -f "$OUT_DIR/dex/classes.dex" ]; then
    echo "-- bundled d8 failed; fetching a newer R8 build"
    R8_JAR="$PROJ/.cache/r8-8.5.35.jar"
    mkdir -p "$(dirname "$R8_JAR")"
    if [ ! -f "$R8_JAR" ]; then
      curl -sSL -o "$R8_JAR" \
        "https://dl.google.com/dl/android/maven2/com/android/tools/r8/8.5.35/r8-8.5.35.jar"
    fi
    test -f "$R8_JAR"
    D8_JAR_LOCAL="$R8_JAR"
  fi
fi
rm -rf "$OUT_DIR/dex" && mkdir -p "$OUT_DIR/dex"
run_d8 "$OUT_DIR/dex" $(find "$OUT_DIR/classes" -name '*.class')

# ── pack the APK ────────────────────────────────────────────────────────────
echo "== package =="
cd "$OUT_DIR"
cp dex/classes.dex .
mkdir -p lib/arm64-v8a lib/armeabi-v7a lib/x86_64
cp "$PROJ/target/aarch64-linux-android/release/libpersianvm.so"   lib/arm64-v8a/libpersianvm.so
cp "$PROJ/target/armv7-linux-androideabi/release/libpersianvm.so" lib/armeabi-v7a/libpersianvm.so
cp "$PROJ/target/x86_64-linux-android/release/libpersianvm.so"    lib/x86_64/libpersianvm.so

zip -q base.apk classes.dex
zip -q base.apk lib/arm64-v8a/libpersianvm.so lib/armeabi-v7a/libpersianvm.so lib/x86_64/libpersianvm.so

# resources.arsc must be stored uncompressed (required since targetSdk 30)
if unzip -v base.apk | grep -q "resources.arsc.*Defl"; then
  echo "-- recompress resources.arsc stored"
  mkdir -p arscfix && (cd arscfix && unzip -o -q ../base.apk resources.arsc)
  zip -d -q base.apk resources.arsc
  (cd arscfix && zip -0 -X -q ../base.apk resources.arsc)
fi

"$ANDROID_BUILD_TOOLS/zipalign" -f 4 base.apk aligned.apk

# ── sign (self-signed project keystore; create on first use) ────────────────
echo "== sign =="
KS="$PROJ/android/keystore/persianvm.keystore"
if [ ! -f "$KS" ]; then
  mkdir -p "$(dirname "$KS")"
  keytool -genkeypair -v \
    -keystore "$KS" -alias persianvm \
    -keyalg RSA -keysize 2048 -validity 10950 \
    -storepass persianvm123 -keypass persianvm123 \
    -dname "CN=PersianVM, O=PersianVM, C=IR" >/dev/null 2>&1
  echo "-- keystore created (pass: persianvm123)"
fi

"$ANDROID_BUILD_TOOLS/apksigner" sign \
  --ks "$KS" --ks-key-alias persianvm \
  --ks-pass pass:persianvm123 --key-pass pass:persianvm123 \
  --out "$OUT_APK" aligned.apk

"$ANDROID_BUILD_TOOLS/apksigner" verify --print-certs "$OUT_APK" | head -2
echo "== done =="
ls -la "$OUT_APK"
echo "APK: $OUT_APK"
