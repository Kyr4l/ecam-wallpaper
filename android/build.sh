#!/bin/sh
# Builds build/android/ecam.apk with the SDK's own tools; no Gradle needed.
set -eu
cd "$(dirname "$0")/.."
newest() { ls -d "$1"/* | sort -V | tail -n 1; }
SDK=${ANDROID_HOME:-$HOME/Android/Sdk}
NDK=${ANDROID_NDK_HOME:-$(newest "$SDK/ndk")}
TOOLS=$(newest "$SDK/build-tools")
JAR=${ANDROID_JAR:-$SDK/platforms/android-36.1/android.jar}
OUT=build/android
rm -rf "$OUT"
mkdir -p "$OUT/classes" "$OUT/gen" "$OUT/assets" "$OUT/apk/lib/arm64-v8a"

CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android30-clang" \
CARGO_PROFILE_RELEASE_STRIP=symbols \
    cargo build --release --locked -p ecam-android --target aarch64-linux-android
cp target/aarch64-linux-android/release/libecam.so "$OUT/apk/lib/arm64-v8a/"

cp plasma/package/contents/fonts/B612Mono-Regular.ttf plasma/package/contents/fonts/OFL.txt "$OUT/assets/"
"$TOOLS/aapt2" compile --dir android/res -o "$OUT/res.zip"
"$TOOLS/aapt2" link -I "$JAR" --manifest android/AndroidManifest.xml -A "$OUT/assets" \
    --java "$OUT/gen" -o "$OUT/unsigned.apk" "$OUT/res.zip"
find android/src "$OUT/gen" -name '*.java' > "$OUT/sources"
javac --release 17 -Xlint:all,-options -classpath "$JAR" -d "$OUT/classes" "@$OUT/sources"
"$TOOLS/d8" --release --min-api 30 --lib "$JAR" --output "$OUT/apk" $(find "$OUT/classes" -name '*.class')
# The library stays uncompressed, so Android maps it straight from the APK.
(cd "$OUT/apk" && zip -q ../unsigned.apk classes.dex && zip -q -0 ../unsigned.apk lib/arm64-v8a/libecam.so)
"$TOOLS/zipalign" -P 16 4 "$OUT/unsigned.apk" "$OUT/aligned.apk"

KEYS=${ECAM_KEYSTORE:-$HOME/.android/debug.keystore}
if [ ! -f "$KEYS" ]; then
    mkdir -p "$(dirname "$KEYS")"
    keytool -genkeypair -keystore "$KEYS" -storepass android -keypass android -alias androiddebugkey \
        -keyalg RSA -keysize 2048 -validity 10000 -dname "CN=Android Debug,O=Android,C=US"
fi
"$TOOLS/apksigner" sign --ks "$KEYS" --ks-pass pass:android --out "$OUT/ecam.apk" "$OUT/aligned.apk"
rm -f "$OUT/unsigned.apk" "$OUT/aligned.apk" "$OUT/res.zip"
ls -l "$OUT/ecam.apk"
