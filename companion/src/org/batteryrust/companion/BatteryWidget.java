package org.batteryrust.companion;

import android.app.PendingIntent;
import android.appwidget.AppWidgetManager;
import android.appwidget.AppWidgetProvider;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.os.BatteryManager;
import android.widget.RemoteViews;

public class BatteryWidget extends AppWidgetProvider {
    @Override public void onUpdate(Context context, AppWidgetManager manager, int[] ids) {
        render(context, manager, ids);
    }
    static void refresh(Context context) {
        AppWidgetManager manager = AppWidgetManager.getInstance(context);
        int[] ids = manager.getAppWidgetIds(new ComponentName(context, BatteryWidget.class));
        if (ids.length > 0) render(context, manager, ids);
    }
    private static void render(Context context, AppWidgetManager manager, int[] ids) {
        Intent battery = context.registerReceiver(null, new IntentFilter(Intent.ACTION_BATTERY_CHANGED));
        int level = battery == null ? -1 : battery.getIntExtra(BatteryManager.EXTRA_LEVEL, -1);
        int scale = battery == null ? 100 : battery.getIntExtra(BatteryManager.EXTRA_SCALE, 100);
        int status = battery == null ? 0 : battery.getIntExtra(BatteryManager.EXTRA_STATUS, 0);
        RemoteViews views = new RemoteViews(context.getPackageName(), R.layout.battery_widget);
        views.setTextViewText(R.id.widget_level, level >= 0 && scale > 0 ? (100 * level / scale) + "%" : "Battery —");
        views.setTextViewText(R.id.widget_status, status == BatteryManager.BATTERY_STATUS_CHARGING ? "Charging" :
            status == BatteryManager.BATTERY_STATUS_FULL ? "Full" :
            status == BatteryManager.BATTERY_STATUS_DISCHARGING ? "Discharging" : "Not charging");
        Intent open = new Intent(Intent.ACTION_VIEW, android.net.Uri.parse("http://127.0.0.1:8765/"));
        views.setOnClickPendingIntent(R.id.widget_root, PendingIntent.getActivity(context, 0, open,
            PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT));
        manager.updateAppWidget(ids, views);
    }
}
