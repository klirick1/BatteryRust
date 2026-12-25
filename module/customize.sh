#!/system/bin/sh
set_perm_recursive "$MODPATH" 0 0 0755 0644
set_perm "$MODPATH/battery-rust" 0 0 0755
set_perm "$MODPATH/service.sh" 0 0 0755
set_perm "$MODPATH/uninstall.sh" 0 0 0755
set_perm "$MODPATH/action.sh" 0 0 0755
set_perm "$MODPATH/apply-live.sh" 0 0 0755
set_perm "$MODPATH/wait-live.sh" 0 0 0755
set_perm "$MODPATH/web-update.sh" 0 0 0755
set_perm "$MODPATH/companion.apk" 0 0 0644
# Magisk sources this file and removes it after finalizing the update.
# A detached worker waits for that cleanup and the update marker.
if [ "${BOOTMODE:-false}" = true ] && [ "$(getprop sys.boot_completed)" = 1 ] &&
    [ "$MODPATH" = /data/adb/modules_update/battery_rust ] &&
    [ -d /data/adb/modules/battery_rust ]; then
    if command -v setsid >/dev/null 2>&1; then
        setsid sh "$MODPATH/wait-live.sh" </dev/null >/data/adb/battery-rust-promote.log 2>&1 3>&- 4>&- 5>&- 6>&- 7>&- 8>&- 9>&- &
    else
        nohup sh "$MODPATH/wait-live.sh" </dev/null >/data/adb/battery-rust-promote.log 2>&1 3>&- 4>&- 5>&- 6>&- 7>&- 8>&- 9>&- &
    fi
fi
