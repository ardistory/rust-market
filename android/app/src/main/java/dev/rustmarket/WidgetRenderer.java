package dev.rustmarket;

import android.app.PendingIntent;
import android.appwidget.AppWidgetManager;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.graphics.Color;
import android.util.Log;
import android.view.View;
import android.widget.RemoteViews;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.BufferedReader;
import java.io.File;
import java.io.FileInputStream;
import java.io.InputStreamReader;
import java.nio.charset.StandardCharsets;
import java.text.SimpleDateFormat;
import java.util.ArrayList;
import java.util.Date;
import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;

/**
 * Renders the small (2x1) and large (4x2) watchlist widgets. Quotes are fetched from the same
 * biquote endpoint as the monitor service and cached in {@code widget.json} for persistence.
 */
final class WidgetRenderer {
    private static final String TAG = "RustMarketWidget";
    static final String ACTION_REFRESH_WIDGET = "dev.rustmarket.action.REFRESH_WIDGET";
    private static final int LARGE_ROWS = 4;
    private static final int MAX_CONFIG_CHARS = 2 * 1024 * 1024;

    private static final Map<String, Integer> BUILTIN_DECIMALS = new HashMap<>();
    static {
        BUILTIN_DECIMALS.put("BTCUSD", 2);
        BUILTIN_DECIMALS.put("XAUUSD", 2);
        BUILTIN_DECIMALS.put("USTEC", 2);
        BUILTIN_DECIMALS.put("USOIL", 3);
        BUILTIN_DECIMALS.put("EURUSD", 5);
        BUILTIN_DECIMALS.put("GBPUSD", 5);
    }

    private static volatile Map<String, Integer> catalogueDecimals;
    private static volatile long catalogueStamp;

    private WidgetRenderer() {}

    static void refreshAllAsync(Context context, Runnable done) {
        if (context == null) return;
        final Context app = context.getApplicationContext();
        Thread thread = new Thread(() -> {
            try {
                refreshNow(app);
            } catch (Throwable e) {
                Log.w(TAG, "Widget refresh failed: " + e.getMessage());
            } finally {
                if (done != null) {
                    try {
                        done.run();
                    } catch (RuntimeException ignored) {
                        // Broadcast already finished.
                    }
                }
            }
        }, "RustMarketWidgetRefresh");
        thread.setDaemon(true);
        thread.start();
    }

    private static void refreshNow(Context context) {
        List<String> watchlist = new ArrayList<>();
        String language = "System";
        File configFile = new File(new File(context.getFilesDir(), "rust-market"), "config.json");
        if (configFile.isFile()) {
            try {
                String text = readText(configFile, MAX_CONFIG_CHARS);
                JSONObject root = new JSONObject(text);
                language = root.optString("language", "System");
                JSONArray watch = root.optJSONArray("watchlist");
                if (watch != null) {
                    for (int i = 0; i < watch.length() && watchlist.size() < 20; i++) {
                        String symbol = watch.optString(i, "").trim().toUpperCase(Locale.US);
                        if (!symbol.isEmpty() && !watchlist.contains(symbol)) {
                            watchlist.add(symbol);
                        }
                    }
                }
            } catch (Throwable e) {
                Log.w(TAG, "Could not read watchlist for widget: " + e.getMessage());
            }
        }
        Map<String, AlertService.Quote> quotes = watchlist.isEmpty()
                ? null : AlertService.fetchQuotes(watchlist);
        publishFromQuotes(context, watchlist, quotes, language);
    }

    /** Writes {@code widget.json} and pushes the entries to every placed widget. */
    static void publishFromQuotes(Context context, List<String> watchlist,
            Map<String, AlertService.Quote> quotes, String language) {
        try {
            JSONObject root = new JSONObject();
            root.put("updatedAt", System.currentTimeMillis());
            root.put("language", language == null ? "System" : language);
            JSONArray entries = new JSONArray();
            if (watchlist != null) {
                for (String symbol : watchlist) {
                    JSONObject entry = new JSONObject();
                    entry.put("symbol", symbol);
                    int dec = decimalsFor(context, symbol);
                    entry.put("decimals", dec);
                    AlertService.Quote quote = quotes == null ? null : quotes.get(symbol);
                    double price = quote != null && Double.isFinite(quote.price) ? quote.price : 0.0;
                    double change = quote != null && Double.isFinite(quote.change) ? quote.change : 0.0;
                    entry.put("price", price);
                    entry.put("change", change);
                    entry.put("live", quote != null && quote.live);
                    entries.put(entry);
                }
            }
            root.put("entries", entries);
            File dir = new File(context.getFilesDir(), "rust-market");
            AlertService.atomicWrite(new File(dir, "widget.json"), root.toString());
            applyWidgets(context, root);
        } catch (Throwable e) {
            Log.w(TAG, "Widget publish failed: " + e.getMessage());
        }
    }

    private static void applyWidgets(Context context, JSONObject root) {
        AppWidgetManager manager = AppWidgetManager.getInstance(context);
        if (manager == null) return;
        L10n l10n = L10n.resolve(root.optString("language", "System"));
        JSONArray entries = root.optJSONArray("entries");
        if (entries == null) entries = new JSONArray();
        long updatedAt = root.optLong("updatedAt", System.currentTimeMillis());
        String time = new SimpleDateFormat("HH:mm", Locale.getDefault())
                .format(new Date(updatedAt > 0 ? updatedAt : System.currentTimeMillis()));

        int[] smallIds = manager.getAppWidgetIds(
                new ComponentName(context, WatchlistWidgetSmall.class));
        for (int id : smallIds) {
            manager.updateAppWidget(id, buildSmall(context, entries, time, l10n));
        }
        int[] largeIds = manager.getAppWidgetIds(
                new ComponentName(context, WatchlistWidgetLarge.class));
        for (int id : largeIds) {
            manager.updateAppWidget(id, buildLarge(context, entries, time, l10n));
        }
    }

    private static RemoteViews buildSmall(Context context, JSONArray entries, String time, L10n l10n) {
        RemoteViews views = new RemoteViews(context.getPackageName(), R.layout.widget_small);
        views.setOnClickPendingIntent(R.id.widget_refresh,
                refreshIntent(context, WatchlistWidgetSmall.class, 100));
        views.setOnClickPendingIntent(R.id.widget_root, openIntent(context, 100));
        JSONObject entry = entries.length() > 0 ? entries.optJSONObject(0) : null;
        if (entry == null) {
            views.setTextViewText(R.id.widget_symbol, l10n.id ? "Belum ada pair" : "No pairs");
            views.setTextViewText(R.id.widget_price, "—");
            views.setTextViewText(R.id.widget_change, "");
            views.setTextColor(R.id.widget_change, Color.rgb(148, 163, 184));
            return views;
        }
        String symbol = entry.optString("symbol", "");
        double price = entry.optDouble("price", 0.0);
        double change = entry.optDouble("change", 0.0);
        int decimals = entry.optInt("decimals", 2);
        views.setTextViewText(R.id.widget_symbol, symbol);
        views.setTextViewText(R.id.widget_price, price > 0.0 ? formatPrice(price, decimals) : "—");
        if (price > 0.0) {
            views.setTextViewText(R.id.widget_change, formatChange(change));
            views.setTextColor(R.id.widget_change,
                    change >= 0.0 ? Color.rgb(52, 211, 153) : Color.rgb(248, 113, 113));
        } else {
            views.setTextViewText(R.id.widget_change, time);
            views.setTextColor(R.id.widget_change, Color.rgb(148, 163, 184));
        }
        return views;
    }

    private static RemoteViews buildLarge(Context context, JSONArray entries, String time, L10n l10n) {
        RemoteViews views = new RemoteViews(context.getPackageName(), R.layout.widget_large);
        views.setTextViewText(R.id.widget_updated, time);
        views.setOnClickPendingIntent(R.id.widget_refresh,
                refreshIntent(context, WatchlistWidgetLarge.class, 101));
        views.setOnClickPendingIntent(R.id.widget_root, openIntent(context, 101));
        int[] rows = {R.id.widget_row_0, R.id.widget_row_1, R.id.widget_row_2, R.id.widget_row_3};
        int[] symbols = {R.id.widget_row_symbol_0, R.id.widget_row_symbol_1,
                R.id.widget_row_symbol_2, R.id.widget_row_symbol_3};
        int[] prices = {R.id.widget_row_price_0, R.id.widget_row_price_1,
                R.id.widget_row_price_2, R.id.widget_row_price_3};
        int[] changes = {R.id.widget_row_change_0, R.id.widget_row_change_1,
                R.id.widget_row_change_2, R.id.widget_row_change_3};
        boolean any = false;
        for (int i = 0; i < LARGE_ROWS; i++) {
            JSONObject entry = i < entries.length() ? entries.optJSONObject(i) : null;
            if (entry == null) {
                views.setViewVisibility(rows[i], View.GONE);
                continue;
            }
            any = true;
            views.setViewVisibility(rows[i], View.VISIBLE);
            String symbol = entry.optString("symbol", "");
            double price = entry.optDouble("price", 0.0);
            double change = entry.optDouble("change", 0.0);
            int decimals = entry.optInt("decimals", 2);
            views.setTextViewText(symbols[i], symbol);
            views.setTextViewText(prices[i], price > 0.0 ? formatPrice(price, decimals) : "—");
            if (price > 0.0) {
                views.setTextViewText(changes[i], formatChange(change));
                views.setTextColor(changes[i],
                        change >= 0.0 ? Color.rgb(52, 211, 153) : Color.rgb(248, 113, 113));
            } else {
                views.setTextViewText(changes[i], "");
            }
        }
        if (!any) {
            views.setViewVisibility(rows[0], View.VISIBLE);
            views.setTextViewText(symbols[0], l10n.id ? "Belum ada pair" : "No pairs");
            views.setTextViewText(prices[0], "—");
            views.setTextViewText(changes[0], "");
        }
        return views;
    }

    private static PendingIntent refreshIntent(Context context, Class<?> provider, int requestCode) {
        Intent intent = new Intent(context, provider).setAction(ACTION_REFRESH_WIDGET);
        return PendingIntent.getBroadcast(context, requestCode, intent,
                PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE);
    }

    private static PendingIntent openIntent(Context context, int requestCode) {
        Intent open = new Intent(context, MainActivity.class);
        open.setFlags(Intent.FLAG_ACTIVITY_NEW_TASK
                | Intent.FLAG_ACTIVITY_CLEAR_TOP
                | Intent.FLAG_ACTIVITY_SINGLE_TOP);
        return PendingIntent.getActivity(context, requestCode, open,
                PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE);
    }

    private static String formatPrice(double value, int decimals) {
        int dec = Math.max(0, Math.min(8, decimals));
        return String.format(Locale.US, "%." + dec + "f", value);
    }

    private static String formatChange(double change) {
        return String.format(Locale.US, "%+.2f%%", change);
    }

    static int decimalsFor(Context context, String symbol) {
        Integer builtin = BUILTIN_DECIMALS.get(symbol);
        if (builtin != null) return builtin;
        Map<String, Integer> map = loadCatalogueDecimals(context);
        Integer fromCatalogue = map.get(symbol);
        return fromCatalogue == null ? 2 : Math.max(0, Math.min(8, fromCatalogue));
    }

    private static Map<String, Integer> loadCatalogueDecimals(Context context) {
        File file = new File(new File(context.getFilesDir(), "rust-market"), "symbols.json");
        long stamp = file.isFile() ? file.lastModified() : -1L;
        if (stamp == catalogueStamp && catalogueDecimals != null) {
            return catalogueDecimals;
        }
        Map<String, Integer> map = new HashMap<>();
        if (file.isFile()) {
            try {
                JSONObject root = new JSONObject(readText(file, MAX_CONFIG_CHARS * 4));
                JSONArray symbols = root.optJSONArray("symbols");
                if (symbols != null) {
                    for (int i = 0; i < symbols.length(); i++) {
                        JSONObject item = symbols.optJSONObject(i);
                        if (item == null) continue;
                        String name = item.optString("name", "");
                        if (!name.isEmpty()) {
                            map.put(name, item.optInt("digits", 2));
                        }
                    }
                }
            } catch (Throwable e) {
                Log.w(TAG, "Could not read symbol cache: " + e.getMessage());
            }
        }
        catalogueDecimals = map;
        catalogueStamp = stamp;
        return map;
    }

    private static String readText(File file, int maxChars) throws Exception {
        try (BufferedReader reader = new BufferedReader(new InputStreamReader(
                new FileInputStream(file), StandardCharsets.UTF_8))) {
            StringBuilder text = new StringBuilder();
            String line;
            while ((line = reader.readLine()) != null) {
                if (text.length() + line.length() > maxChars) {
                    throw new IllegalStateException("File is too large");
                }
                text.append(line).append('\n');
            }
            return text.toString();
        }
    }
}
