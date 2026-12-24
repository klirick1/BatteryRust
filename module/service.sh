#!/system/bin/sh
MODDIR=${0%/*}
DATA=/data/adb/battery-rust
mkdir -p "$DATA"
chmod 700 "$DATA"
while [ "$(getprop sys.boot_completed)" != 1 ]; do sleep 5; done
TMP=/data/local/tmp/battery-rust-companion-boot.apk
cp "$MODDIR/companion.apk" "$TMP"
chmod 644 "$TMP"
if ! pm install -r "$TMP" >>"$DATA/companion-install.log" 2>&1; then
    echo "Companion installation failed" >>"$DATA/companion-install.log"
fi
rm -f "$TMP"
rm -f "$DATA/stop"
"$MODDIR/battery-rust" >>"$DATA/daemon.log" 2>&1 &
daemon=$!
echo "$daemon" > "$DATA/pid"
# Stop cleanly if Magisk disables or removes the module.
while kill -0 "$daemon" 2>/dev/null; do
    if [ -e "$MODDIR/disable" ] || [ -e "$MODDIR/remove" ]; then
        touch "$DATA/stop"
        wait "$daemon"
        break
    fi
    sleep 5
done
