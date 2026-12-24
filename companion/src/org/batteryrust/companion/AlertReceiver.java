package org.batteryrust.companion;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;

public class AlertReceiver extends BroadcastReceiver {
    static final String CHANNEL = "battery_alerts";
    static void channel(Context context) {
        NotificationManager manager = context.getSystemService(NotificationManager.class);
        manager.createNotificationChannel(new NotificationChannel(CHANNEL, "Battery alerts",
            NotificationManager.IMPORTANCE_DEFAULT));
    }
    static void post(Context context, String tag, String message) {
        channel(context);
        Intent open = new Intent(context, MainActivity.class);
        PendingIntent intent = PendingIntent.getActivity(context, 0, open,
            PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
        Notification notification = new Notification.Builder(context, CHANNEL)
            .setSmallIcon(android.R.drawable.ic_dialog_info)
            .setContentTitle("Battery Rust").setContentText(message)
            .setStyle(new Notification.BigTextStyle().bigText(message))
            .setContentIntent(intent).setAutoCancel(true).build();
        context.getSystemService(NotificationManager.class).notify(tag, 1, notification);
    }
    @Override public void onReceive(Context context, Intent intent) {
        if (!"org.batteryrust.companion.ALERT".equals(intent.getAction())) return;
        String tag = intent.getStringExtra("tag");
        String message = intent.getStringExtra("message");
        if (tag == null || message == null || !tag.startsWith("battery-rust-")) return;
        try { post(context, tag, message); } catch (SecurityException ignored) { }
    }
}
