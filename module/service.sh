#!/system/bin/sh
MODDIR=${0%/*}
DATA=/data/adb/battery-rust
mkdir -p "$DATA"
chmod 700 "$DATA"
while [ "$(getprop sys.boot_completed)" != 1 ]; do sleep 5; done
# Package manager may still be starting when boot_completed is first set.
for n in 1 2 3 4 5 6 7 8 9 10 11 12; do
    pm path android 2>/dev/null | grep -q '^package:' && break
    sleep 5
done
installed=$(pm path org.batteryrust.companion 2>/dev/null | sed -n 's/^package://p' | head -n 1)
if [ -n "$installed" ] && cmp -s "$installed" "$MODDIR/companion.apk"; then
    echo "Companion already installed" >"$DATA/companion-install.log"
else
    TMP=/data/local/tmp/battery-rust-companion-boot.apk
    if cp "$MODDIR/companion.apk" "$TMP" && chmod 644 "$TMP" &&
        pm install -r "$TMP" >"$DATA/companion-install.log" 2>&1; then
        :
    else
        echo "Companion installation failed; retry from Magisk Action" >>"$DATA/companion-install.log"
    fi
    rm -f "$TMP"
fi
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
