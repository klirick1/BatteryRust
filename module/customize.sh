#!/system/bin/sh
set_perm_recursive "$MODPATH" 0 0 0755 0644
set_perm "$MODPATH/battery-rust" 0 0 0755
set_perm "$MODPATH/service.sh" 0 0 0755
set_perm "$MODPATH/uninstall.sh" 0 0 0755
set_perm "$MODPATH/action.sh" 0 0 0755
set_perm "$MODPATH/apply-live.sh" 0 0 0755
set_perm "$MODPATH/companion.apk" 0 0 0644
