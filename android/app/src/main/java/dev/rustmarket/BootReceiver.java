package dev.rustmarket;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.util.Log;

/** Restarts the alert monitor after a reboot or an app update. */
public class BootReceiver extends BroadcastReceiver {
    private static final String TAG = "RustMarketAlert";

    @Override
    public void onReceive(Context context, Intent intent) {
        if (context == null || intent == null) return;
        String action = intent.getAction();
        if (Intent.ACTION_BOOT_COMPLETED.equals(action)
                || Intent.ACTION_MY_PACKAGE_REPLACED.equals(action)) {
            try {
                context.startForegroundService(new Intent(context, AlertService.class));
            } catch (RuntimeException e) {
                Log.w(TAG, "Boot restart deferred: " + e.getMessage());
                try {
                    context.startService(new Intent(context, AlertService.class));
                } catch (RuntimeException ignored) {
                    // The next app launch starts the monitor again.
                }
            }
        }
    }
}
