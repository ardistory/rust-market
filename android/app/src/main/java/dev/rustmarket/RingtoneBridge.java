package dev.rustmarket;

import android.app.Activity;
import android.content.ContentResolver;
import android.content.Intent;
import android.database.Cursor;
import android.media.AudioFormat;
import android.media.MediaCodec;
import android.media.MediaExtractor;
import android.media.MediaFormat;
import android.media.MediaMetadataRetriever;
import android.net.Uri;
import android.provider.OpenableColumns;
import android.util.Log;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.BufferedReader;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.io.OutputStream;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.charset.StandardCharsets;

/**
 * Entry points called from Rust over JNI: opens the system audio picker, copies the chosen track
 * into {@code files/rust-market/} with its metadata in {@code ringtone.json}, decodes waveform
 * peaks for the trim slider, and starts or stops ringtone previews through {@link AlertService}.
 */
public final class RingtoneBridge {
    private static final String TAG = "RustMarketRingtone";
    static final int REQUEST_PICK_AUDIO = 4101;
    private static final int WAVEFORM_BUCKETS = 240;
    private static final long MAX_DECODE_SECONDS = 20 * 60L;
    private static final Object META_LOCK = new Object();
    private static final Object WAVEFORM_LOCK = new Object();
    private static boolean waveformJobRunning;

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

    /**
     * Decodes waveform peaks for an already-attached track whose {@code ringtone.json} predates
     * waveform support. Runs on a background thread; Rust polls the metadata file for the result.
     */
    public static void ensureWaveform(Activity activity) {
        if (activity == null) return;
        final File dir = new File(activity.getFilesDir(), "rust-market");
        synchronized (WAVEFORM_LOCK) {
            if (waveformJobRunning) return;
            waveformJobRunning = true;
        }
        Thread thread = new Thread(() -> {
            try {
                fillMissingWaveform(dir);
            } catch (Throwable e) {
                Log.w(TAG, "Waveform backfill failed: " + e.getMessage());
            } finally {
                synchronized (WAVEFORM_LOCK) {
                    waveformJobRunning = false;
                }
            }
        }, "RustMarketRingtoneWaveform");
        thread.setDaemon(true);
        thread.start();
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
            int[] peaks = extractWaveform(target, durationMs);
            JSONObject meta = new JSONObject();
            meta.put("file", target.getName());
            meta.put("name", name);
            meta.put("durationMs", durationMs);
            meta.put("attachedAt", System.currentTimeMillis());
            if (peaks != null) {
                JSONArray waveform = new JSONArray();
                for (int peak : peaks) waveform.put(peak);
                meta.put("waveform", waveform);
            }
            synchronized (META_LOCK) {
                writeMeta(dir, meta);
            }
            Log.i(TAG, "Attached ringtone " + name + " -> " + target.getName()
                    + " (" + bytes + " bytes, " + durationMs + " ms, waveform="
                    + (peaks == null ? "none" : peaks.length) + ")");
        } catch (Throwable e) {
            Log.w(TAG, "Could not import audio: " + e.getMessage(), e);
            if (temp != null && temp.exists()) temp.delete();
        }
    }

    private static void fillMissingWaveform(File dir) {
        File metaFile = new File(dir, "ringtone.json");
        String fileName;
        long durationMs;
        long attachedAt;
        synchronized (META_LOCK) {
            if (!metaFile.exists()) return;
            try {
                JSONObject meta = new JSONObject(readText(metaFile));
                JSONArray existing = meta.optJSONArray("waveform");
                if (existing != null && existing.length() > 0) return;
                fileName = meta.optString("file", "");
                durationMs = meta.optLong("durationMs", 0L);
                attachedAt = meta.optLong("attachedAt", 0L);
            } catch (Exception e) {
                Log.w(TAG, "Could not read ringtone metadata: " + e.getMessage());
                return;
            }
        }
        if (fileName.isEmpty()) return;
        File audio = new File(dir, new File(fileName).getName());
        if (!audio.isFile() || audio.length() == 0) return;
        if (durationMs <= 0) durationMs = readDuration(audio);
        int[] peaks = extractWaveform(audio, durationMs);
        if (peaks == null) return;
        JSONArray waveform = new JSONArray();
        for (int peak : peaks) waveform.put(peak);
        synchronized (META_LOCK) {
            try {
                if (!metaFile.exists()) return;
                JSONObject meta = new JSONObject(readText(metaFile));
                if (!fileName.equals(meta.optString("file", ""))
                        || meta.optLong("attachedAt", 0L) != attachedAt) {
                    return;
                }
                JSONArray existing = meta.optJSONArray("waveform");
                if (existing != null && existing.length() > 0) return;
                if (meta.optLong("durationMs", 0L) <= 0 && durationMs > 0) {
                    meta.put("durationMs", durationMs);
                }
                meta.put("waveform", waveform);
                writeMeta(dir, meta);
                Log.i(TAG, "Waveform backfilled for " + fileName + " (" + peaks.length + " buckets)");
            } catch (Exception e) {
                Log.w(TAG, "Could not store waveform metadata: " + e.getMessage());
            }
        }
    }

    private static String readText(File file) throws Exception {
        try (BufferedReader reader = new BufferedReader(new InputStreamReader(
                new FileInputStream(file), StandardCharsets.UTF_8))) {
            StringBuilder text = new StringBuilder();
            String line;
            while ((line = reader.readLine()) != null) {
                text.append(line).append('\n');
            }
            return text.toString();
        }
    }

    /** Writes {@code ringtone.json} via a temp file rename so a crash cannot truncate it. Caller holds META_LOCK. */
    private static void writeMeta(File dir, JSONObject meta) throws Exception {
        File metaTemp = new File(dir, "ringtone.json.tmp");
        File metaFile = new File(dir, "ringtone.json");
        try (FileOutputStream out = new FileOutputStream(metaTemp)) {
            out.write(meta.toString().getBytes(StandardCharsets.UTF_8));
            out.flush();
        }
        if (!metaTemp.renameTo(metaFile)) {
            if (!metaTemp.delete() && metaFile.delete()) {
                // Old file removed so the retry can land.
            }
            if (!metaTemp.renameTo(metaFile)) {
                // Some filesystems refuse rename over an existing file even after delete.
                try (FileOutputStream out = new FileOutputStream(metaFile)) {
                    out.write(meta.toString().getBytes(StandardCharsets.UTF_8));
                    out.flush();
                }
                metaTemp.delete();
            }
        }
    }

    /**
     * Decodes the first audio track to normalized peak buckets (0..100) across the track duration.
     * Returns null when no decodable audio track exists (e.g. MIDI) or decoding fails.
     */
    private static int[] extractWaveform(File file, long durationMs) {
        if (file == null || !file.isFile() || durationMs <= 0) return null;
        MediaExtractor extractor = new MediaExtractor();
        MediaCodec codec = null;
        try {
            extractor.setDataSource(file.getAbsolutePath());
            int track = -1;
            MediaFormat format = null;
            for (int i = 0; i < extractor.getTrackCount(); i++) {
                MediaFormat candidate = extractor.getTrackFormat(i);
                String candidateMime = candidate.getString(MediaFormat.KEY_MIME);
                if (candidateMime != null && candidateMime.startsWith("audio/")) {
                    track = i;
                    format = candidate;
                    break;
                }
            }
            if (track < 0 || format == null) return null;
            extractor.selectTrack(track);
            String mime = format.getString(MediaFormat.KEY_MIME);
            codec = MediaCodec.createDecoderByType(mime);
            codec.configure(format, null, null, 0);
            codec.start();

            int sampleRate = format.containsKey(MediaFormat.KEY_SAMPLE_RATE)
                    ? format.getInteger(MediaFormat.KEY_SAMPLE_RATE) : 44100;
            if (sampleRate <= 0) sampleRate = 44100;
            int channels = format.containsKey(MediaFormat.KEY_CHANNEL_COUNT)
                    ? format.getInteger(MediaFormat.KEY_CHANNEL_COUNT) : 1;
            if (channels <= 0) channels = 1;
            int pcmEncoding = AudioFormat.ENCODING_PCM_16BIT;

            long maxFrames = sampleRate * MAX_DECODE_SECONDS;
            long totalFrames = Math.min(durationMs * sampleRate / 1000L, maxFrames);
            if (totalFrames <= 0) return null;
            long stride = Math.max(1L, totalFrames / (WAVEFORM_BUCKETS * 1024L));
            float[] peaks = new float[WAVEFORM_BUCKETS];
            long frameCursor = 0;

            MediaCodec.BufferInfo info = new MediaCodec.BufferInfo();
            boolean inputDone = false;
            boolean outputDone = false;
            int idle = 0;
            while (!outputDone) {
                if (idle > 400) {
                    Log.w(TAG, "Waveform decode stalled");
                    break;
                }
                boolean progressed = false;
                if (!inputDone) {
                    int inIdx = codec.dequeueInputBuffer(10_000);
                    if (inIdx >= 0) {
                        ByteBuffer inBuf = codec.getInputBuffer(inIdx);
                        int size = inBuf == null ? -1 : extractor.readSampleData(inBuf, 0);
                        if (size < 0) {
                            codec.queueInputBuffer(inIdx, 0, 0, 0,
                                    MediaCodec.BUFFER_FLAG_END_OF_STREAM);
                            inputDone = true;
                        } else {
                            codec.queueInputBuffer(inIdx, 0, size, extractor.getSampleTime(), 0);
                            extractor.advance();
                        }
                        progressed = true;
                    }
                }
                int outIdx = codec.dequeueOutputBuffer(info, 10_000);
                if (outIdx == MediaCodec.INFO_OUTPUT_FORMAT_CHANGED) {
                    progressed = true;
                    MediaFormat outFormat = codec.getOutputFormat();
                    if (outFormat.containsKey(MediaFormat.KEY_SAMPLE_RATE)) {
                        int sr = outFormat.getInteger(MediaFormat.KEY_SAMPLE_RATE);
                        if (sr > 0 && sr != sampleRate) {
                            sampleRate = sr;
                            maxFrames = sampleRate * MAX_DECODE_SECONDS;
                            totalFrames = Math.min(durationMs * sampleRate / 1000L, maxFrames);
                            stride = Math.max(1L, totalFrames / (WAVEFORM_BUCKETS * 1024L));
                            frameCursor = 0;
                            for (int i = 0; i < peaks.length; i++) peaks[i] = 0f;
                        }
                    }
                    if (outFormat.containsKey(MediaFormat.KEY_CHANNEL_COUNT)) {
                        int ch = outFormat.getInteger(MediaFormat.KEY_CHANNEL_COUNT);
                        if (ch > 0) channels = ch;
                    }
                    if (outFormat.containsKey(MediaFormat.KEY_PCM_ENCODING)) {
                        pcmEncoding = outFormat.getInteger(MediaFormat.KEY_PCM_ENCODING);
                    }
                } else if (outIdx >= 0) {
                    progressed = true;
                    if (info.size > 0) {
                        ByteBuffer out = codec.getOutputBuffer(outIdx);
                        if (out != null) {
                            out.position(info.offset);
                            out.limit(info.offset + info.size);
                            ByteBuffer data = out.slice().order(ByteOrder.LITTLE_ENDIAN);
                            boolean isFloat = pcmEncoding == AudioFormat.ENCODING_PCM_FLOAT;
                            int bytesPerSample = isFloat ? 4 : 2;
                            int frameBytes = bytesPerSample * channels;
                            int frames = info.size / frameBytes;
                            if (frames > 0 && totalFrames > 0) {
                                long base = frameCursor;
                                if (base < totalFrames) {
                                    long first = (stride - (base % stride)) % stride;
                                    for (long f = first; f < frames; f += stride) {
                                        long frame = base + f;
                                        if (frame >= totalFrames) break;
                                        int offset = (int) f * frameBytes;
                                        float value = 0f;
                                        for (int c = 0; c < channels; c++) {
                                            int pos = offset + c * bytesPerSample;
                                            if (pos + bytesPerSample > data.limit()) break;
                                            float sample = isFloat
                                                    ? Math.abs(data.getFloat(pos))
                                                    : Math.abs(data.getShort(pos)) / 32768f;
                                            if (sample > value) value = sample;
                                        }
                                        int bucket = (int) Math.min(WAVEFORM_BUCKETS - 1,
                                                frame * WAVEFORM_BUCKETS / totalFrames);
                                        if (value > peaks[bucket]) peaks[bucket] = value;
                                    }
                                }
                                frameCursor += frames;
                            }
                        }
                    }
                    codec.releaseOutputBuffer(outIdx, false);
                    if ((info.flags & MediaCodec.BUFFER_FLAG_END_OF_STREAM) != 0) {
                        outputDone = true;
                    }
                    if (frameCursor >= totalFrames) {
                        outputDone = true;
                    }
                }
                if (progressed) idle = 0; else idle++;
            }

            float maxPeak = 0f;
            for (float peak : peaks) {
                if (peak > maxPeak) maxPeak = peak;
            }
            int[] normalized = new int[WAVEFORM_BUCKETS];
            if (maxPeak > 0.0001f) {
                for (int i = 0; i < WAVEFORM_BUCKETS; i++) {
                    normalized[i] = Math.max(0, Math.min(100,
                            Math.round(peaks[i] / maxPeak * 100f)));
                }
            }
            return normalized;
        } catch (Throwable e) {
            Log.w(TAG, "Waveform extraction failed: " + e.getMessage());
            return null;
        } finally {
            if (codec != null) {
                try {
                    codec.stop();
                } catch (Exception ignored) {
                    // Decoder already stopped or never started cleanly.
                }
                try {
                    codec.release();
                } catch (Exception ignored) {
                    // Already released.
                }
            }
            try {
                extractor.release();
            } catch (Exception ignored) {
                // Already released.
            }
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
