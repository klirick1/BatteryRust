#!/usr/bin/env bash
set -euo pipefail
root="$(cd "$(dirname "$0")" && pwd)"
: "${ANDROID_HOME:?Set ANDROID_HOME to the Android SDK directory}"
: "${JAVA_HOME:?Set JAVA_HOME to a JDK directory}"
export PATH="$JAVA_HOME/bin:$PATH"
tools="${ANDROID_BUILD_TOOLS:-$ANDROID_HOME/build-tools/35.0.0}"
platform="${ANDROID_JAR:-$ANDROID_HOME/platforms/android-33/android.jar}"
out="$root/build"
mkdir -p "$out/classes" "$out/dex"
"$tools/aapt" package -f -M "$root/AndroidManifest.xml" -S "$root/res" -J "$out" -I "$platform" -F "$out/unsigned.apk"
"$JAVA_HOME/bin/javac" -source 8 -target 8 -bootclasspath "$platform" -d "$out/classes" "$out/R.java" "$root"/src/org/batteryrust/companion/*.java
"$tools/d8" --lib "$platform" --min-api 26 --output "$out/dex" "$out"/classes/org/batteryrust/companion/*.class
(cd "$out/dex" && zip -q "$out/unsigned.apk" classes.dex)
key="${BATTERY_RUST_KEYSTORE:-$HOME/.config/battery-rust/companion.jks}"
if [ ! -f "$key" ]; then
    mkdir -p "$(dirname "$key")"
    "$JAVA_HOME/bin/keytool" -genkeypair -keystore "$key" -storepass android -keypass android -alias companion -keyalg RSA -keysize 2048 -validity 10000 -dname "CN=Battery Rust"
fi
"$tools/zipalign" -f 4 "$out/unsigned.apk" "$out/aligned.apk"
"$tools/apksigner" sign --v4-signing-enabled false --ks "$key" --ks-key-alias companion --ks-pass pass:android --key-pass pass:android --out "$root/../module/companion.apk" "$out/aligned.apk"
"$tools/apksigner" verify "$root/../module/companion.apk"
