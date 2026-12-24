#!/system/bin/sh
DATA=/data/adb/battery-rust
STAGED=/data/adb/modules_update/battery_rust
if [ -f "$STAGED/battery-rust" ] && [ -f "$STAGED/companion.apk" ]; then
    exec /system/bin/sh "$STAGED/apply-live.sh"
fi
am start -n org.batteryrust.companion/.MainActivity
