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
        final android.content.SharedPreferences display = getSharedPreferences("display", MODE_PRIVATE);
        android.widget.Spinner icon = new android.widget.Spinner(this);
        icon.setAdapter(new android.widget.ArrayAdapter<String>(this, android.R.layout.simple_spinner_dropdown_item,
            new String[]{"Power (W)", "Battery (%)"}));
        icon.setSelection("percent".equals(display.getString("icon", "power")) ? 1 : 0);
        layout.addView(icon);
        android.widget.CheckBox compact = new android.widget.CheckBox(this);
        compact.setText("Compact notification icon");
        compact.setChecked(display.getBoolean("compact", false));
        layout.addView(compact);
        Button save = new Button(this);
        save.setText("Save notification appearance");
        save.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) {
                display.edit().putString("icon", icon.getSelectedItemPosition() == 1 ? "percent" : "power")
                    .putBoolean("compact", compact.isChecked()).apply();
            }
        });
        layout.addView(save);
        Button channel = new Button(this);
        channel.setText("Android notification priority");
        channel.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) {
                startActivity(new Intent(android.provider.Settings.ACTION_CHANNEL_NOTIFICATION_SETTINGS)
                    .putExtra(android.provider.Settings.EXTRA_APP_PACKAGE, getPackageName())
                    .putExtra(android.provider.Settings.EXTRA_CHANNEL_ID, "battery_power"));
            }
        });
        layout.addView(channel);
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
