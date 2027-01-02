package dev.rustmarket;

import android.Manifest;
import android.app.NotificationManager;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.pm.PackageManager;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.PowerManager;
import android.provider.Settings;
import android.util.Log;

/**
 * Hosts the CPUI NativeActivity UI, keeps the alert foreground service running and asks for the
 * permissions the background monitor needs (notifications, battery exemption, full-screen intent).
 */
public class MainActivity extends dev.cpui.CpuiActivity {
    private static final String TAG = "RustMarketUI";
    private static final String PREFS = "rm_prefs";
    private boolean askedNotificationThisSession;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        startMonitor();
    }

    @Override
    protected void onActivityResult(int requestCode, int resultCode, Intent data) {
        try {
            if (RingtoneBridge.onActivityResult(this, requestCode, resultCode, data)) {
                return;
            }
            if (PlatformBridge.onActivityResult(this, requestCode, resultCode, data)) {
                return;
            }
        } catch (RuntimeException e) {
            Log.w(TAG, "Picker result failed", e);
            return;
        }
        super.onActivityResult(requestCode, resultCode, data);
    }

    @Override
    protected void onDestroy() {
        // CPUI 0.4.3 / winit 0.30.13 cannot tear down the native activity: android-activity waits
        // for the Rust event loop to exit, but winit never leaves it, so super.onDestroy() would
        // block the main thread until Android reports an ANR (for example when the activity is
        // recreated for a configuration change not listed in configChanges). End the UI process
        // instead; AlertService and BootReceiver run in the separate :monitor process, so the
        // foreground monitor and its notification survive both this exit and a Recents swipe.
        android.os.Process.killProcess(android.os.Process.myPid());
        super.onDestroy();
    }

    @Override
    protected void onResume() {
        super.onResume();
        startMonitor();
        askPermissionsOnce();
    }

    private void startMonitor() {
        Intent service = new Intent(this, AlertService.class);
        try {
            startForegroundService(service);
        } catch (RuntimeException e) {
            // Background-start limits or a transient system error must not take down the UI.
            Log.w(TAG, "Could not start foreground monitor: " + e.getMessage());
            try {
                startService(service);
            } catch (RuntimeException ignored) {
                // The monitor retries from AlertActivity/BootReceiver or the next resume.
            }
        }
    }

    private void askPermissionsOnce() {
        try {
            askPermissionsOnceInner();
        } catch (RuntimeException e) {
            Log.w(TAG, "Permission prompt skipped: " + e.getMessage());
        }
    }

    private void askPermissionsOnceInner() {
        SharedPreferences prefs = getSharedPreferences(PREFS, MODE_PRIVATE);

        if (Build.VERSION.SDK_INT >= 33
                && checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS)
                        != PackageManager.PERMISSION_GRANTED
                && !askedNotificationThisSession) {
            askedNotificationThisSession = true;
            requestPermissions(new String[] {Manifest.permission.POST_NOTIFICATIONS}, 1);
            return;
        }

        if (!prefs.getBoolean("asked_battery", false)) {
            PowerManager pm = (PowerManager) getSystemService(POWER_SERVICE);
            if (pm != null && !pm.isIgnoringBatteryOptimizations(getPackageName())) {
                prefs.edit().putBoolean("asked_battery", true).apply();
                try {
                    startActivity(new Intent(
                            Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS,
                            Uri.parse("package:" + getPackageName())));
                } catch (Exception ignored) {
                    // Fall back to nothing; the service still runs in the background as far as the
                    // system allows.
                }
                return;
            }
        }

        if (Build.VERSION.SDK_INT >= 34 && !prefs.getBoolean("asked_fsi", false)) {
            NotificationManager nm = getSystemService(NotificationManager.class);
            if (nm != null && !nm.canUseFullScreenIntent()) {
                prefs.edit().putBoolean("asked_fsi", true).apply();
                try {
                    startActivity(new Intent(
                            Settings.ACTION_MANAGE_APP_USE_FULL_SCREEN_INTENT,
                            Uri.parse("package:" + getPackageName())));
                } catch (Exception ignored) {
                    // Some devices do not expose this screen; notifications still sound and vibrate.
                }
            }
        }
    }
}
