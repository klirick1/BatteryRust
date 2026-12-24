#!/system/bin/sh
set -eu
SRC=${0%/*}
DATA=/data/adb/battery-rust
mkdir -p "$DATA"
chmod 700 "$DATA"
[ -x "$SRC/battery-rust" ] && [ -f "$SRC/companion.apk" ] || exit 1
[ ! -e /data/adb/modules/battery_rust/disable ] || { echo "Module disabled"; exit 1; }
# Install the signed companion before stopping the working daemon.
TMP=/data/local/tmp/battery-rust-companion-$$.apk
trap 'rm -f "$TMP"' EXIT
cp "$SRC/companion.apk" "$TMP"
chmod 644 "$TMP"
pm install -r "$TMP" || exit 1
rm -f "$TMP"
touch "$DATA/stop"
for n in 1 2 3 4 5 6 7 8 9 10; do
    [ -z "$(pidof battery-rust battery-rust-live 2>/dev/null || true)" ] && break
    sleep 1
done
if [ -n "$(pidof battery-rust battery-rust-live 2>/dev/null || true)" ]; then
    echo "Daemon did not stop; leaving update staged"
    exit 1
fi
cp "$SRC/battery-rust" "$DATA/battery-rust-live.new"
chmod 700 "$DATA/battery-rust-live.new"
mv -f "$DATA/battery-rust-live.new" "$DATA/battery-rust-live"
rm -f "$DATA/stop"
nohup "$DATA/battery-rust-live" </dev/null >>"$DATA/live.log" 2>&1 &
daemon=$!
echo "$daemon" > "$DATA/manual.pid"
sleep 2
kill -0 "$daemon" 2>/dev/null || { echo "Live daemon failed; reboot to load staged module"; exit 1; }
echo "Battery Rust applied. Magisk retains the update for the next boot."
am start -n org.batteryrust.companion/.MainActivity
