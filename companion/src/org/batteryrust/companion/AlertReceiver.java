package org.batteryrust.companion;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Paint;
import android.graphics.Rect;
import android.graphics.Typeface;
import android.graphics.drawable.Icon;

public class AlertReceiver extends BroadcastReceiver {
    static final String CHANNEL = "battery_alerts";
    static void power(Context context, String watts, String detail) {
        NotificationManager manager = context.getSystemService(NotificationManager.class);
        String channelId = "battery_power";
        manager.createNotificationChannel(new NotificationChannel(channelId, "Live battery power",
            NotificationManager.IMPORTANCE_LOW));
        Bitmap bitmap = Bitmap.createBitmap(96, 96, Bitmap.Config.ARGB_8888);
        Canvas canvas = new Canvas(bitmap);
        Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
        paint.setColor(Color.WHITE);
        paint.setTypeface(Typeface.create("sans-serif-condensed", Typeface.BOLD));
        paint.setTextAlign(Paint.Align.CENTER);
        android.content.SharedPreferences prefs = context.getSharedPreferences("display", Context.MODE_PRIVATE);
        String mode = prefs.getString("icon", "power");
        String percent = prefs.getString("percent", "");
        String label = "percent".equals(mode) && !percent.isEmpty() ? percent + "%" : watts + "W";
        // Use the full icon for the value. Android scales and tints this bitmap.
        float size = prefs.getBoolean("compact", false) ? 64 : 84;
        paint.setTextSize(size);
        if (paint.measureText(label) > 92) paint.setTextSize(size * 92 / paint.measureText(label));
        Rect bounds = new Rect();
        paint.getTextBounds(label, 0, label.length(), bounds);
        canvas.drawText(label, 48, 48 - bounds.exactCenterY(), paint);
        Intent open = new Intent(context, MainActivity.class);
        PendingIntent intent = PendingIntent.getActivity(context, 0, open,
            PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
        Notification notification = new Notification.Builder(context, channelId)
            .setSmallIcon(Icon.createWithBitmap(bitmap))
            .setContentTitle("Battery Rust · " + label).setContentText(detail)
            .setContentIntent(intent).setOnlyAlertOnce(true).setOngoing(true)
            .setShowWhen(false).build();
        manager.notify("battery-rust-power", 2, notification);
    }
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
        if ("org.batteryrust.companion.WIDGET".equals(intent.getAction())) {
            BatteryWidget.refresh(context);
            return;
        }
        if ("org.batteryrust.companion.CANCEL_POWER".equals(intent.getAction())) {
            context.getSystemService(NotificationManager.class).cancel("battery-rust-power", 2);
            return;
        }
        if ("org.batteryrust.companion.POWER".equals(intent.getAction())) {
            String watts = intent.getStringExtra("watts");
            String detail = intent.getStringExtra("detail");
            if (watts != null && detail != null && watts.length() <= 6 && detail.length() <= 200) {
                String percent = intent.getStringExtra("percent");
                if (percent != null && percent.matches("[0-9]{1,3}"))
                    context.getSharedPreferences("display", Context.MODE_PRIVATE).edit().putString("percent", percent).apply();
                BatteryWidget.refresh(context);
                try { power(context, watts, detail); } catch (SecurityException ignored) { }
            }
            return;
        }
        if (!"org.batteryrust.companion.ALERT".equals(intent.getAction())) return;
        String tag = intent.getStringExtra("tag");
        String message = intent.getStringExtra("message");
        if (tag == null || message == null || !tag.startsWith("battery-rust-")) return;
        try { post(context, tag, message); } catch (SecurityException ignored) { }
    }
}
