package dev.rustmarket;

import android.app.Activity;
import android.content.ContentResolver;
import android.content.Intent;
import android.database.Cursor;
import android.media.MediaMetadataRetriever;
import android.net.Uri;
import android.provider.OpenableColumns;
import android.util.Log;

import org.json.JSONObject;

import java.io.File;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;

/**
 * Entry points called from Rust over JNI: opens the system audio picker, copies the chosen track
 * into {@code files/rust-market/} with its metadata in {@code ringtone.json}, and starts or stops
 * ringtone previews through {@link AlertService}.
 */
public final class RingtoneBridge {
    private static final String TAG = "RustMarketRingtone";
    static final int REQUEST_PICK_AUDIO = 4101;

    private RingtoneBridge() {}

    /** Opens the document picker filtered to audio files. */
    public static void pickAudio(Activity activity) {
        if (activity == null) return;
        Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT);
        intent.addCategory(Intent.CATEGORY_OPENABLE);
        intent.setType("audio/*");
        intent.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
        try {
            activity.startActivityForResult(intent, REQUEST_PICK_AUDIO);
        } catch (Exception e) {
            Log.w(TAG, "ACTION_OPEN_DOCUMENT unavailable, trying GET_CONTENT", e);
            try {
                Intent fallback = new Intent(Intent.ACTION_GET_CONTENT);
                fallback.addCategory(Intent.CATEGORY_OPENABLE);
                fallback.setType("audio/*");
                fallback.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
                activity.startActivityForResult(fallback, REQUEST_PICK_AUDIO);
            } catch (Exception e2) {
                Log.w(TAG, "No audio picker available", e2);
            }
        }
    }

    /**
     * Handles the picker result. Returns true when the result belongs to the ringtone picker, in
     * which case the copy runs on a background thread and {@code ringtone.json} appears once done.
     */
    public static boolean onActivityResult(Activity activity, int requestCode, int resultCode, Intent data) {
        if (requestCode != REQUEST_PICK_AUDIO) return false;
        if (activity == null) return true;
        if (resultCode != Activity.RESULT_OK || data == null || data.getData() == null) {
            Log.i(TAG, "Audio pick cancelled");
            return true;
        }
        final Uri uri = data.getData();
        final ContentResolver resolver = activity.getContentResolver();
        final File dir = new File(activity.getFilesDir(), "rust-market");
        Thread thread = new Thread(() -> importAudio(resolver, dir, uri), "RustMarketRingtoneImport");
        thread.setDaemon(true);
        thread.start();
        return true;
    }

    /** Plays the configured alert ringtone once, without notification or vibration. */
    public static void preview(Activity activity) {
        if (activity == null) return;
        try {
            Intent intent = new Intent(activity, AlertService.class);
            intent.setAction(AlertService.ACTION_PREVIEW);
            activity.startForegroundService(intent);
        } catch (Exception e) {
            Log.w(TAG, "Preview failed", e);
        }
    }

    /** Stops any alert ringtone or preview currently playing. */
    public static void stop(Activity activity) {
        if (activity == null) return;
        try {
            Intent intent = new Intent(activity, AlertService.class);
            intent.setAction(AlertService.ACTION_STOP_RING);
            activity.startService(intent);
        } catch (Exception e) {
            Log.w(TAG, "Stop failed", e);
        }
    }

    private static void importAudio(ContentResolver resolver, File dir, Uri uri) {
        File temp = null;
        try {
            if (!dir.exists() && !dir.mkdirs()) {
                throw new IllegalStateException("Could not create " + dir);
            }
            String displayName = null;
            try (Cursor cursor = resolver.query(uri, new String[] {OpenableColumns.DISPLAY_NAME}, null, null, null)) {
                if (cursor != null && cursor.moveToFirst()) {
                    int index = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME);
                    if (index >= 0) displayName = cursor.getString(index);
                }
            } catch (Exception e) {
                Log.w(TAG, "Could not read display name: " + e.getMessage());
            }
            if (displayName == null || displayName.trim().isEmpty()) {
                String last = uri.getLastPathSegment();
                displayName = last == null || last.trim().isEmpty() ? "audio" : last;
            }
            String name = new File(displayName).getName();
            String mime = resolver.getType(uri);
            String ext = extensionFor(name, mime);

            File target = new File(dir, "custom_ringtone." + ext);
            temp = new File(dir, "custom_ringtone.tmp");
            long bytes = 0;
            try (InputStream in = resolver.openInputStream(uri);
                    OutputStream out = new FileOutputStream(temp)) {
                if (in == null) throw new IllegalStateException("Could not open the chosen audio file");
                byte[] buffer = new byte[64 * 1024];
                int read;
                while ((read = in.read(buffer)) > 0) {
                    out.write(buffer, 0, read);
                    bytes += read;
                }
                out.flush();
            }
            if (bytes == 0) throw new IllegalStateException("The chosen audio file is empty");
            if (target.exists() && !target.delete()) {
                // The rename below replaces the old track on the same filesystem.
            }
            if (!temp.renameTo(target)) {
                throw new IllegalStateException("Could not store the audio file");
            }
            temp = null;

            File[] old = dir.listFiles();
            if (old != null) {
                for (File file : old) {
                    String n = file.getName();
                    if (n.startsWith("custom_ringtone.") && !n.equals(target.getName())) {
                        if (!file.delete()) Log.w(TAG, "Could not delete old ringtone " + n);
                    }
                }
            }

            long durationMs = readDuration(target);
            JSONObject meta = new JSONObject();
            meta.put("file", target.getName());
            meta.put("name", name);
            meta.put("durationMs", durationMs);
            File metaTemp = new File(dir, "ringtone.json.tmp");
            try (FileOutputStream out = new FileOutputStream(metaTemp)) {
                out.write(meta.toString().getBytes(StandardCharsets.UTF_8));
            }
            File metaFile = new File(dir, "ringtone.json");
            if (!metaTemp.renameTo(metaFile)) {
                if (!metaTemp.delete() && !metaFile.delete() && !metaTemp.renameTo(metaFile)) {
                    throw new IllegalStateException("Could not store ringtone metadata");
                }
            }
            Log.i(TAG, "Attached ringtone " + name + " -> " + target.getName()
                    + " (" + bytes + " bytes, " + durationMs + " ms)");
        } catch (Throwable e) {
            Log.w(TAG, "Could not import audio: " + e.getMessage(), e);
            if (temp != null && temp.exists()) temp.delete();
        }
    }

    private static String extensionFor(String name, String mime) {
        int dot = name.lastIndexOf('.');
        if (dot > 0 && dot < name.length() - 1) {
            String ext = name.substring(dot + 1).toLowerCase(java.util.Locale.US);
            if (ext.matches("[a-z0-9]{1,5}")) return ext;
        }
        String m = mime == null ? "" : mime.toLowerCase(java.util.Locale.US);
        switch (m) {
            case "audio/mp4":
            case "audio/m4a":
            case "audio/x-m4a":
                return "m4a";
            case "audio/wav":
            case "audio/x-wav":
            case "audio/wave":
                return "wav";
            case "audio/ogg":
            case "application/ogg":
                return "ogg";
            case "audio/opus":
                return "opus";
            case "audio/aac":
                return "aac";
            case "audio/flac":
            case "audio/x-flac":
                return "flac";
            case "audio/midi":
            case "audio/x-midi":
                return "mid";
            default:
                return "mp3";
        }
    }

    private static long readDuration(File file) {
        MediaMetadataRetriever retriever = new MediaMetadataRetriever();
        try {
            retriever.setDataSource(file.getAbsolutePath());
            String value = retriever.extractMetadata(MediaMetadataRetriever.METADATA_KEY_DURATION);
            if (value != null) return Math.max(0L, Long.parseLong(value));
        } catch (Exception e) {
            Log.w(TAG, "Could not read duration: " + e.getMessage());
        } finally {
            try {
                retriever.release();
            } catch (Exception ignored) {
                // Already released.
            }
        }
        return 0L;
    }
}
