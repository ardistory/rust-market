package dev.rustmarket;

import android.appwidget.AppWidgetManager;
import android.appwidget.AppWidgetProvider;
import android.content.Context;
import android.content.Intent;

/** 4x2 home-screen widget showing up to four watchlist pairs. */
public class WatchlistWidgetLarge extends AppWidgetProvider {
    @Override
    public void onReceive(Context context, Intent intent) {
        if (context == null || intent == null) return;
        String action = intent.getAction();
        if (WidgetRenderer.ACTION_REFRESH_WIDGET.equals(action)
                || AppWidgetManager.ACTION_APPWIDGET_UPDATE.equals(action)) {
            final PendingResult pending = goAsync();
            WidgetRenderer.refreshAllAsync(context.getApplicationContext(), () -> {
                try {
                    pending.finish();
                } catch (RuntimeException ignored) {
                    // Broadcast result already finished.
                }
            });
            return;
        }
        super.onReceive(context, intent);
    }
}
