package dev.rustmarket;

import android.app.Activity;
import android.content.ContentResolver;
import android.content.Intent;
import android.net.Uri;
import android.util.Log;

import org.json.JSONObject;

import java.io.BufferedReader;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;

/**
 * Entry points called from Rust over JNI: backup export/import document pickers, the Telegram
 * test message and widget refresh. Results land as files in {@code files/rust-market/} which the
 * Rust UI polls.
 */
public final class PlatformBridge {
    private static final String TAG = "RustMarketUI";
    static final int REQUEST_EXPORT_BACKUP = 4102;
    static final int REQUEST_IMPORT_BACKUP = 4103;
    private static final int MAX_BACKUP_BYTES = 2 * 1024 * 1024;
    private static final Object EXPORT_LOCK = new Object();
    private static volatile String pendingExportJson;

    private PlatformBridge() {}

    /** Opens the "create document" picker; the JSON payload is kept until a destination is chosen. */
    public static void exportBackup(Activity activity, String json) {
        if (activity == null || json == null) return;
        synchronized (EXPORT_LOCK) {
            pendingExportJson = json;
        }
        Intent intent = new Intent(Intent.ACTION_CREATE_DOCUMENT);
        intent.addCategory(Intent.CATEGORY_OPENABLE);
        intent.setType("application/json");
        intent.putExtra(Intent.EXTRA_TITLE, "rust-market-backup.json");
        try {
            activity.startActivityForResult(intent, REQUEST_EXPORT_BACKUP);
        } catch (Exception e) {
            synchronized (EXPORT_LOCK) {
                pendingExportJson = null;
            }
            Log.w(TAG, "Backup exporter unavailable", e);
        }
    }

    /** Opens the "open document" picker; the chosen JSON is copied to {@code import-pending.json}. */
    public static void importBackup(Activity activity) {
        if (activity == null) return;
        Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT);
        intent.addCategory(Intent.CATEGORY_OPENABLE);
        intent.setType("*/*");
        intent.putExtra(Intent.EXTRA_MIME_TYPES, new String[] {
                "application/json", "text/plain", "application/octet-stream"
        });
        intent.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
        try {
            activity.startActivityForResult(intent, REQUEST_IMPORT_BACKUP);
        } catch (Exception e) {
            Log.w(TAG, "Backup picker unavailable", e);
        }
    }

    /** Sends a Telegram test message on a background thread and writes {@code telegram-test.json}. */
    public static void testTelegram(Activity activity, String token, String chatId) {
        if (activity == null) return;
        final File dir = new File(activity.getFilesDir(), "rust-market");
        final String safeToken = token == null ? "" : token;
        final String safeChat = chatId == null ? "" : chatId;
        Thread thread = new Thread(() -> {
            TelegramSender.Result result = TelegramSender.send(
                    safeToken, safeChat, "Rust Market test message");
            try {
                JSONObject payload = new JSONObject();
                payload.put("ok", result.ok);
                payload.put("message", result.message == null ? "" : result.message);
                payload.put("at", System.currentTimeMillis());
                AlertService.atomicWrite(new File(dir, "telegram-test.json"), payload.toString());
                Log.i(TAG, "Telegram test finished: ok=" + result.ok);
            } catch (Exception e) {
                Log.w(TAG, "Could not write Telegram test result: " + e.getMessage());
            }
        }, "RustMarketTelegramTest");
        thread.setDaemon(true);
        thread.start();
    }

    /** Re-fetches quotes for the watchlist and redraws every home-screen widget. */
    public static void refreshWidgets(Activity activity) {
        if (activity == null) return;
        WidgetRenderer.refreshAllAsync(activity.getApplicationContext(), null);
    }

    /**
     * Handles backup picker results. Returns true when the result belongs to PlatformBridge.
     */
    public static boolean onActivityResult(Activity activity, int requestCode, int resultCode, Intent data) {
        if (requestCode != REQUEST_EXPORT_BACKUP && requestCode != REQUEST_IMPORT_BACKUP) {
            return false;
        }
        if (activity == null) return true;
        if (resultCode != Activity.RESULT_OK || data == null || data.getData() == null) {
            if (requestCode == REQUEST_EXPORT_BACKUP) {
                synchronized (EXPORT_LOCK) {
                    pendingExportJson = null;
                }
            }
            Log.i(TAG, "Backup picker cancelled");
            return true;
        }
        final Uri uri = data.getData();
        final ContentResolver resolver = activity.getContentResolver();
        final File dir = new File(activity.getFilesDir(), "rust-market");
        if (requestCode == REQUEST_EXPORT_BACKUP) {
            final String json;
            synchronized (EXPORT_LOCK) {
                json = pendingExportJson;
                pendingExportJson = null;
            }
            if (json == null) return true;
            Thread thread = new Thread(() -> writeExport(resolver, uri, json), "RustMarketBackupExport");
            thread.setDaemon(true);
            thread.start();
            return true;
        }
        Thread thread = new Thread(() -> readImport(resolver, dir, uri), "RustMarketBackupImport");
        thread.setDaemon(true);
        thread.start();
        return true;
    }

    private static void writeExport(ContentResolver resolver, Uri uri, String json) {
        try (OutputStream out = resolver.openOutputStream(uri, "wt")) {
            if (out == null) throw new IllegalStateException("Could not open destination");
            out.write(json.getBytes(StandardCharsets.UTF_8));
            out.flush();
            Log.i(TAG, "Backup exported (" + json.length() + " chars)");
        } catch (Exception e) {
            Log.w(TAG, "Backup export failed: " + e.getMessage());
        }
    }

    private static void readImport(ContentResolver resolver, File dir, Uri uri) {
        try (InputStream in = resolver.openInputStream(uri)) {
            if (in == null) throw new IllegalStateException("Could not open backup file");
            StringBuilder text = new StringBuilder();
            try (BufferedReader reader = new BufferedReader(
                    new InputStreamReader(in, StandardCharsets.UTF_8))) {
                char[] buffer = new char[8192];
                int read;
                int chars = 0;
                while ((read = reader.read(buffer)) > 0) {
                    chars += read;
                    if (chars > MAX_BACKUP_BYTES) {
                        throw new IllegalStateException("Backup file is too large");
                    }
                    text.append(buffer, 0, read);
                }
            }
            if (!dir.exists() && !dir.mkdirs()) {
                throw new IllegalStateException("Could not create " + dir);
            }
            AlertService.atomicWrite(new File(dir, "import-pending.json"), text.toString());
            Log.i(TAG, "Backup staged for import (" + text.length() + " chars)");
        } catch (Exception e) {
            Log.w(TAG, "Backup import read failed: " + e.getMessage());
        }
    }
}
