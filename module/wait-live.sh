#!/system/bin/sh
STAGED=/data/adb/modules_update/battery_rust
LIVE=/data/adb/modules/battery_rust
for n in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30; do
    if [ ! -e "$STAGED/customize.sh" ] && [ -e "$LIVE/update" ] &&
        cmp -s "$STAGED/module.prop" "$LIVE/module.prop"; then
        exec sh "$STAGED/apply-live.sh"
    fi
    sleep 1
done
echo "Magisk did not finish staging; update left for next boot"
