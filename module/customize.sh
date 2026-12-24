#!/system/bin/sh
set_perm_recursive "$MODPATH" 0 0 0755 0644
set_perm "$MODPATH/battery-rust" 0 0 0755
set_perm "$MODPATH/service.sh" 0 0 0755
set_perm "$MODPATH/uninstall.sh" 0 0 0755
set_perm "$MODPATH/action.sh" 0 0 0755
set_perm "$MODPATH/apply-live.sh" 0 0 0755
if [ -d /data/adb/modules/battery_rust ] && [ "$MODPATH" = /data/adb/modules_update/battery_rust ]; then
    # Let Magisk finish extracting and marking the staged module first.
    (sleep 8; /system/bin/sh "$MODPATH/apply-live.sh") </dev/null >>/data/adb/battery-rust-live-install.log 2>&1 &
fi
set_perm "$MODPATH/companion.apk" 0 0 0644
