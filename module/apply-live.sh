#!/system/bin/sh
set -eu
SRC=${1:-/data/adb/modules_update/battery_rust}
LIVE=/data/adb/modules/battery_rust
DATA=/data/adb/battery-rust
mkdir -p "$DATA"
chmod 700 "$DATA"
LOCK="$DATA/promote.lock"
mkdir "$LOCK" 2>/dev/null || { echo "Update already running"; exit 1; }
trap 'rmdir "$LOCK" 2>/dev/null || true' EXIT
[ -d "$LIVE" ] && [ ! -e "$LIVE/disable" ] && [ ! -e "$LIVE/remove" ] || exit 1
for f in battery-rust companion.apk module.prop service.sh action.sh apply-live.sh uninstall.sh; do
    [ -s "$SRC/$f" ] || { echo "Missing $f"; exit 1; }
done
# Build a complete replacement beside the active directory.
NEW=/data/adb/battery-rust-module-new
OLD=/data/adb/battery-rust-module-backup
[ ! -e "$NEW" ] && [ ! -e "$OLD" ] || { echo "Previous backup needs inspection"; exit 1; }
mkdir "$NEW"
cp -a "$SRC/." "$NEW/"
rm -f "$NEW/update" "$NEW/customize.sh"
chmod 755 "$NEW/battery-rust" "$NEW/service.sh" "$NEW/action.sh" "$NEW/apply-live.sh" "$NEW/uninstall.sh"
for f in battery-rust companion.apk module.prop service.sh action.sh apply-live.sh uninstall.sh; do
    cmp -s "$SRC/$f" "$NEW/$f" || { rm -rf "$NEW"; echo "Copy verification failed"; exit 1; }
done
# Install the companion only if its APK changed.
apk=$(pm path org.batteryrust.companion 2>/dev/null | sed -n 's/^package://p' | head -n 1)
if [ -z "$apk" ] || ! cmp -s "$apk" "$NEW/companion.apk"; then
    tmp=/data/local/tmp/battery-rust-promote-$$.apk
    cp "$NEW/companion.apk" "$tmp"
    chmod 644 "$tmp"
    if ! pm install -r "$tmp"; then rm -f "$tmp"; rm -rf "$NEW"; exit 1; fi
    rm -f "$tmp"
fi
touch "$DATA/stop"
for n in 1 2 3 4 5 6 7 8 9 10; do
    [ -z "$(pidof battery-rust battery-rust-live 2>/dev/null || true)" ] && break
    sleep 1
done
if [ -n "$(pidof battery-rust battery-rust-live 2>/dev/null || true)" ]; then
    rm -rf "$NEW"; echo "Daemon did not stop"; exit 1
fi
# Rename directories rather than overwrite scripts or running executables.
mv "$LIVE" "$OLD"
if ! mv "$NEW" "$LIVE"; then mv "$OLD" "$LIVE"; rm -f "$DATA/stop"; exit 1; fi
rm -f "$DATA/stop"
nohup "$LIVE/battery-rust" </dev/null >>"$DATA/daemon.log" 2>&1 &
pid=$!
echo "$pid" > "$DATA/pid"
sleep 2
if ! kill -0 "$pid" 2>/dev/null || ! cmp -s "/proc/$pid/exe" "$LIVE/battery-rust"; then
    kill "$pid" 2>/dev/null || true
    mv "$LIVE" "$NEW"
    mv "$OLD" "$LIVE"
    nohup "$LIVE/battery-rust" </dev/null >>"$DATA/daemon.log" 2>&1 &
    echo "$!" > "$DATA/pid"
    rm -rf "$NEW"
    echo "Activation failed; previous module restored"
    exit 1
fi
# The installer has exited before this script is called automatically.
# Clear only the matching staged copy after the active daemon is verified.
rm -rf "$OLD"
echo "Update applied successfully"
STAGED=/data/adb/modules_update/battery_rust
if [ "$SRC" = "$STAGED" ] && cmp -s "$STAGED/module.prop" "$LIVE/module.prop" &&
    cmp -s "$STAGED/battery-rust" "$LIVE/battery-rust"; then
    rm -f "$LIVE/update"
    rm -rf "$STAGED"
fi
