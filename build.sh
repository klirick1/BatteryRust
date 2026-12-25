#!/usr/bin/env bash
set -euo pipefail
root="$(cd "$(dirname "$0")" && pwd)"
tools="$(dirname "$root")/toolchains"
export RUSTUP_HOME="${RUSTUP_HOME:-$tools/rustup}"
export CARGO_HOME="${CARGO_HOME:-$tools/cargo}"
export PATH="$CARGO_HOME/bin:$PATH"
export ANDROID_NDK_HOME="${ANDROID_NDK_HOME:-$tools/ndk/android-ndk-r26d}"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android26-clang"
test -x "$CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER" || { echo "Android NDK tidak ditemukan: $ANDROID_NDK_HOME" >&2; exit 1; }
cd "$root"
npm run js:check
npm run css:build
cargo test --manifest-path "$root/Cargo.toml"
cargo build --manifest-path "$root/Cargo.toml" --release --target aarch64-linux-android
cp "$root/target/aarch64-linux-android/release/battery-rust" "$root/module/battery-rust"
cd "$root/module"
version="$(sed -n 's/^version=//p' module.prop)"
test -n "$version"
mkdir -p "$root/releases"
rm -f "$root/releases/BatteryRust-X00TD-v${version}.zip"
zip -q -r "$root/releases/BatteryRust-X00TD-v${version}.zip" . -x '*.idsig'
