package org.batteryrust.companion;

import android.Manifest;
import android.app.Activity;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.view.View;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.TextView;

public class MainActivity extends Activity {
    @Override public void onCreate(Bundle state) {
        super.onCreate(state);
        AlertReceiver.channel(this);
        LinearLayout layout = new LinearLayout(this);
        layout.setOrientation(LinearLayout.VERTICAL);
        layout.setPadding(32, 48, 32, 32);
        TextView title = new TextView(this);
        title.setText("Battery Rust");
        title.setTextSize(26);
        layout.addView(title);
        TextView description = new TextView(this);
        description.setText("Izinkan notifikasi untuk peringatan baterai dan suhu.");
        layout.addView(description);
        Button permission = new Button(this);
        permission.setText("Izinkan notifikasi");
        permission.setOnClickListener(new View.OnClickListener() {
          @Override public void onClick(View v) {
            if (Build.VERSION.SDK_INT >= 33 && checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS)
                    != PackageManager.PERMISSION_GRANTED)
                requestPermissions(new String[]{Manifest.permission.POST_NOTIFICATIONS}, 1);
            else startActivity(new Intent(android.provider.Settings.ACTION_APP_NOTIFICATION_SETTINGS)
                .putExtra(android.provider.Settings.EXTRA_APP_PACKAGE, getPackageName()));
          }
        });
        layout.addView(permission);
        Button test = new Button(this);
        test.setText("Tes notifikasi");
        test.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) {
                AlertReceiver.post(MainActivity.this, "battery-rust-test", "Notifikasi uji Battery Rust.");
            }
        });
        layout.addView(test);
        Button dashboard = new Button(this);
        dashboard.setText("Buka dashboard");
        dashboard.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) {
                startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse("http://127.0.0.1:8765/")));
            }
        });
        layout.addView(dashboard);
        setContentView(layout);
    }
}
