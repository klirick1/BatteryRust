#!/system/bin/sh
DATA=/data/adb/battery-rust
touch "$DATA/stop"
sleep 2
if [ -f "$DATA/paused" ]; then
    echo 1 > /sys/class/power_supply/battery/charging_enabled && rm -f "$DATA/paused"
fi
if [ -f "$DATA/pid" ]; then
    pid=$(cat "$DATA/pid")
    case "$pid" in *[!0-9]*|'') ;; *)
        [ "$(readlink /proc/"$pid"/exe)" = /data/adb/modules/battery_rust/battery-rust ] && kill "$pid"
    ;; esac
fi
# Preserve history and configuration for reinstallation.
pm uninstall org.batteryrust.companion >/dev/null 2>&1
