package dev.rustmarket;

import android.content.Context;
import android.util.Log;

import org.json.JSONObject;

import java.io.File;
import java.io.FileInputStream;
import java.io.InputStreamReader;
import java.io.Reader;
import java.nio.charset.StandardCharsets;
import java.util.Locale;

/**
 * English / Bahasa Indonesia strings for the monitor service, full-screen alert and widgets.
 * Mirrors {@code Lang::resolve} in {@code src/i18n.rs}: {@code System} reads the device locale
 * ({@code id}/{@code in} -> Bahasa, anything else -> English).
 */
final class L10n {
    private static final String TAG = "RustMarketAlert";
    private static final int MAX_CONFIG_CHARS = 64 * 1024;

    final boolean id;

    private L10n(boolean id) {
        this.id = id;
    }

    static L10n resolve(String setting) {
        if ("Bahasa".equals(setting)) return new L10n(true);
        if ("English".equals(setting)) return new L10n(false);
        String lang = Locale.getDefault().getLanguage();
        if (lang != null) {
            lang = lang.toLowerCase(Locale.US);
            if (lang.equals("id") || lang.equals("in")) return new L10n(true);
        }
        return new L10n(false);
    }

    static String readLanguageSetting(Context context) {
        File file = new File(context.getFilesDir(), "rust-market/config.json");
        if (!file.isFile()) return "System";
        try (Reader reader = new InputStreamReader(
                new FileInputStream(file), StandardCharsets.UTF_8)) {
            StringBuilder text = new StringBuilder();
            char[] buffer = new char[4096];
            int read;
            while ((read = reader.read(buffer)) > 0) {
                if (text.length() + read > MAX_CONFIG_CHARS) break;
                text.append(buffer, 0, read);
            }
            return new JSONObject(text.toString()).optString("language", "System");
        } catch (Throwable e) {
            Log.w(TAG, "Could not read language setting: " + e.getMessage());
            return "System";
        }
    }

    static L10n forContext(Context context) {
        return resolve(readLanguageSetting(context));
    }

    String statusTitle() {
        return id ? "Rust Market berjalan" : "Rust Market is running";
    }

    String starting() {
        return id ? "Memulai monitor…" : "Starting monitor…";
    }

    String alertsWord(int n) {
        if (id) return n + " alert";
        return n + (n == 1 ? " alert" : " alerts");
    }

    String activeNoAlerts(String time) {
        return id
                ? "Aktif · belum ada alert · " + time
                : "Active · no alerts set · " + time;
    }

    String monitoringOffline(int count, String time) {
        return id
                ? "Memantau " + alertsWord(count) + " · offline, mencoba lagi · " + time
                : "Monitoring " + alertsWord(count) + " · offline, retrying · " + time;
    }

    String monitoring(int count, String quote, String time) {
        return id
                ? "Memantau " + alertsWord(count) + quote + " · " + time
                : "Monitoring " + alertsWord(count) + quote + " · " + time;
    }

    String condition(String raw) {
        boolean above = "Above".equals(raw);
        if (id) return above ? "Di atas" : "Di bawah";
        return above ? "above" : "below";
    }

    String conditionLabel(String raw) {
        boolean above = "Above".equals(raw);
        if (id) return above ? "Di atas" : "Di bawah";
        return above ? "Above" : "Below";
    }

    String notifTitle(String symbol, boolean percent) {
        if (id) return symbol + (percent ? " alert persen" : " alert harga");
        return symbol + (percent ? " percent alert" : " price alert");
    }

    String notifMessage(String symbol, boolean percent, String condition, String target, String current) {
        String values = percent ? target + "%" : target;
        if (id) {
            return symbol + " " + condition + " " + values + " (sekarang " + current + ")";
        }
        return symbol + " is " + condition + " " + values + " (now " + current + ")";
    }

    String historyMessage(String symbol, boolean percent, String condition, String target) {
        String values = percent ? target + "%" : target;
        return symbol + " " + conditionLabel(condition) + " " + values;
    }

    String actionStop() {
        return id ? "Stop suara" : "Stop sound";
    }

    String actionSnooze15() {
        return id ? "Tunda 15 mnt" : "Snooze 15m";
    }

    String actionDismiss() {
        return id ? "Abaikan" : "Dismiss";
    }

    String alertTag() {
        return id ? "ALERT HARGA" : "PRICE ALERT";
    }

    String openApp() {
        return id ? "Buka Rust Market" : "Open Rust Market";
    }

    String snooze15() {
        return id ? "Tunda 15 mnt" : "Snooze 15m";
    }

    String snooze60() {
        return id ? "Tunda 1 jam" : "Snooze 1h";
    }

    String currentPrefix() {
        return id ? "Sekarang " : "Current ";
    }

    String channelStatusName() {
        return id ? "Status Rust Market" : "Rust Market status";
    }

    String channelStatusDesc() {
        return id
                ? "Menampilkan bahwa Rust Market berjalan dan memantau alert harga."
                : "Shows that Rust Market is running and monitoring price alerts.";
    }

    String channelAlertName() {
        return id ? "Alert harga" : "Price alerts";
    }

    String channelAlertDesc() {
        return id
                ? "Suara, getaran, dan layar menyala saat alert harga terpicu."
                : "Sound, vibration and screen wake when a price alert triggers.";
    }
}
