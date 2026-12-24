#!/system/bin/sh
set_perm_recursive "$MODPATH" 0 0 0755 0644
set_perm "$MODPATH/battery-rust" 0 0 0755
set_perm "$MODPATH/service.sh" 0 0 0755
set_perm "$MODPATH/uninstall.sh" 0 0 0755
set_perm "$MODPATH/action.sh" 0 0 0755
set_perm "$MODPATH/apply-live.sh" 0 0 0755
set_perm "$MODPATH/companion.apk" 0 0 0644
# Magisk sets its update marker after customize.sh returns. Wait for the
# installer shell to exit before promoting the staged module.
if [ "${BOOTMODE:-false}" = true ] && [ "$(getprop sys.boot_completed)" = 1 ] &&
    [ "$MODPATH" = /data/adb/modules_update/battery_rust ] &&
    [ -d /data/adb/modules/battery_rust ]; then
    installer=$$
    (for n in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20; do
        kill -0 "$installer" 2>/dev/null || break
        sleep 1
     done
     kill -0 "$installer" 2>/dev/null && exit 1
     sleep 1
     sh /data/adb/modules_update/battery_rust/apply-live.sh
    ) </dev/null >/data/adb/battery-rust-promote.log 2>&1 3>&- 4>&- 5>&- 6>&- 7>&- 8>&- 9>&- &
fi
