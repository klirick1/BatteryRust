#!/system/bin/sh
set -eu
DATA=/data/adb/battery-rust
MAGISK=/data/adb/magisk/busybox
VERSION=${1:-}
CODE=${2:-}
ZIP=${3:-}
case "$VERSION" in ''|*[!0-9.]*) exit 1;; esac
case "$CODE" in ''|*[!0-9]*) exit 1;; esac
mkdir -p "$DATA"
LOCK="$DATA/web-update.lock"
mkdir "$LOCK" 2>/dev/null || exit 1
STATUS="$DATA/web-update-status"
cleanup() {
    rmdir "$LOCK" 2>/dev/null || true
}
trap cleanup EXIT
fail() { echo "Update failed: $1" > "$STATUS"; exit 1; }
[ "$ZIP" = "$DATA/verified-update/BatteryRust-X00TD-v$VERSION.zip" ] && [ -s "$ZIP" ] || fail "verified ZIP missing"
[ -x "$MAGISK" ] || fail "Magisk busybox unavailable"
PROP=$("$MAGISK" unzip -p "$ZIP" module.prop) || fail "invalid ZIP"
printf '%s\n' "$PROP" | grep -qx 'id=battery_rust' || fail "module ID"
printf '%s\n' "$PROP" | grep -qx "version=$VERSION" || fail "version"
printf '%s\n' "$PROP" | grep -qx "versionCode=$CODE" || fail "version code"
echo "Installing update through Magisk" > "$STATUS"
magisk --install-module "$ZIP" >> "$DATA/web-update.log" 2>&1 || fail "Magisk install"
echo "Installed through Magisk; live activation pending or reboot required" > "$STATUS"
