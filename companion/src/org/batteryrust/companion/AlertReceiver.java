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
        boolean compact = prefs.getBoolean("compact", false);
        if ("percent".equals(mode) && !percent.isEmpty()) {
            drawCentered(canvas, paint, label, 48, 48, compact ? 64 : 78, 92);
        } else {
            drawCentered(canvas, paint, watts, 48, 32, compact ? 48 : 58, 92);
            drawCentered(canvas, paint, "W", 48, 76, compact ? 24 : 30, 44);
        }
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
    private static void drawCentered(Canvas canvas, Paint paint, String text,
                                     float x, float y, float size, float maxWidth) {
        paint.setTextSize(size);
        float width = paint.measureText(text);
        if (width > maxWidth) paint.setTextSize(size * maxWidth / width);
        Rect bounds = new Rect();
        paint.getTextBounds(text, 0, text.length(), bounds);
        canvas.drawText(text, x, y - bounds.exactCenterY(), paint);
    }
    @Override public void onReceive(Context context, Intent intent) {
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
                try { power(context, watts, detail); } catch (SecurityException ignored) { }
            }
            return;
        }
    }
}
