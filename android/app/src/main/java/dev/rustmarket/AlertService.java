package dev.rustmarket;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.Context;
import android.content.Intent;
import android.content.pm.ServiceInfo;
import android.media.AudioAttributes;
import android.media.MediaPlayer;
import android.media.RingtoneManager;
import android.net.Uri;
import android.os.Build;
import android.os.Handler;
import android.os.IBinder;
import android.os.Looper;
import android.os.PowerManager;
import android.os.SystemClock;
import android.os.VibrationEffect;
import android.os.Vibrator;
import android.util.Log;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.BufferedReader;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.InputStreamReader;
import java.net.HttpURLConnection;
import java.net.URL;
import java.net.URLEncoder;
import java.nio.charset.StandardCharsets;
import java.text.SimpleDateFormat;
import java.util.ArrayList;
import java.util.Collections;
import java.util.Date;
import java.util.HashMap;
import java.util.HashSet;
import java.util.Iterator;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.atomic.AtomicInteger;

/**
 * Foreground service that monitors the price and percent alerts stored by the Rust UI in
 * {@code files/rust-market/config.json} and notifies the user with sound, vibration and a
 * full-screen alert even when the app is in the background or the screen is off. Also publishes
 * quotes to the home-screen widgets and owns {@code alert_state.json} and {@code alert_history.json}.
 */
public class AlertService extends Service {
    private static final String TAG = "RustMarketAlert";
    static final String CHANNEL_STATUS = "rm_status";
    static final String CHANNEL_ALERT = "rm_alert";
    static final String ACTION_STOP_RING = "dev.rustmarket.STOP_RING";
    static final String ACTION_PREVIEW = "dev.rustmarket.PREVIEW_RING";
    static final String ACTION_SNOOZE = "dev.rustmarket.SNOOZE";
    static final String ACTION_DISMISS = "dev.rustmarket.DISMISS";
    static final String ACTION_REFRESH = "dev.rustmarket.REFRESH";
    static final String EXTRA_KEY = "key";
    static final String EXTRA_MINUTES = "minutes";
    static final String EXTRA_NOTIF_ID = "notif_id";
    private static final long DEFAULT_DURATION_MS = 45_000L;
    private static final long MAX_TRIM_MS = 6L * 60L * 60L * 1000L;
    static final int NOTIF_STATUS = 1001;
    private static final int MAX_HISTORY = 200;
    private static final int MAX_ALERTS = 200;
    private static final int MAX_WATCHLIST = 20;
    private static final int MAX_CONFIG_CHARS = 2 * 1024 * 1024;
    private static final int MAX_SNOOZE_MINUTES = 24 * 60;
    private static final Object RING_LOCK = new Object();
    private static final Handler MAIN = new Handler(Looper.getMainLooper());
    private static final Runnable STOP_RING = AlertService::stopRinging;
    private static final Runnable RAMP = AlertService::rampStep;
    static final Object STATE_LOCK = new Object();
    private static final Object HISTORY_LOCK = new Object();
    private static final Object WAKE_LOCK = new Object();
    private static volatile MediaPlayer ringtone;
    private static volatile Vibrator activeVibrator;
    /** Uptime of the last clip restart, used to keep timer and completion from double-looping. */
    private static volatile long lastLoopAt;
    private static volatile long rampStartAt;
    private static volatile long rampDurationMs;
    private static volatile boolean refreshRequested;
    private static final long POLL_LIVE_MS = 15_000L;
    private static final long POLL_ALERTS_MS = 30_000L;
    private static final long POLL_IDLE_MS = 60_000L;

    private static final Map<String, Integer> DECIMALS = new HashMap<>();
    static {
        DECIMALS.put("BTCUSD", 2);
        DECIMALS.put("XAUUSD", 2);
        DECIMALS.put("USTEC", 2);
        DECIMALS.put("USOIL", 3);
        DECIMALS.put("EURUSD", 5);
        DECIMALS.put("GBPUSD", 5);
    }

    private final AtomicInteger nextNotificationId = new AtomicInteger(2000);
    private volatile boolean running;
    private volatile String statusText = "Starting monitor…";
    private Thread worker;

    private static final class Alert {
        final long id;
        final long updatedAt;
        final String symbol;
        final double price;
        final String condition;
        final String kind;
        final double baseline;
        final boolean once;
        final int decimals;

        Alert(long id, long updatedAt, String symbol, double price, String condition,
                String kind, double baseline, boolean once, int decimals) {
            this.id = id;
            this.updatedAt = updatedAt;
            this.symbol = symbol;
            this.price = price;
            this.condition = condition;
            this.kind = kind;
            this.baseline = baseline;
            this.once = once;
            this.decimals = decimals;
        }

        boolean isPercent() {
            return "Percent".equals(kind);
        }

        String key() {
            if (id > 0 && updatedAt > 0) return id + "|" + updatedAt;
            return symbol + "|" + condition + "|" + kind + "|" + Double.toString(price);
        }

        double threshold() {
            if (!isPercent()) return price;
            double factor = "Above".equals(condition)
                    ? 1.0 + price / 100.0
                    : Math.max(0.0, 1.0 - price / 100.0);
            return baseline * factor;
        }

        boolean isHit(double current) {
            return "Above".equals(condition) ? current > threshold() : current < threshold();
        }
    }

    /** Ringtone settings read from config.json and ringtone.json for one trigger or preview. */
    private static final class RingtoneConfig {
        boolean useCustom;
        File customFile;
        long startMs;
        /** Trim clip end in ms; 0 means until the end of the track. */
        long endMs;
        long durationMs = DEFAULT_DURATION_MS;
    }

    private static final class Snapshot {
        final List<Alert> alerts = new ArrayList<>();
        final List<String> watchlist = new ArrayList<>();
        String language = "System";
        String vibration = "Default";
        boolean volumeEscalation;
        boolean telegramEnabled;
        String telegramToken = "";
        String telegramChatId = "";
        RingtoneConfig ring = new RingtoneConfig();
    }

    /** One quote as needed by alert evaluation and widget rendering. */
    static final class Quote {
        final double price;
        final double change;
        final boolean live;

        Quote(double price, double change, boolean live) {
            this.price = price;
            this.change = change;
            this.live = live;
        }
    }

    /** Runtime state persisted in alert_state.json, shared with the Rust UI. */
    static final class State {
        final Set<String> triggered = new HashSet<>();
        final Set<String> firedOnce = new HashSet<>();
        final Map<String, Long> snoozed = new HashMap<>();
    }

    @Override
    public void onCreate() {
        super.onCreate();
        statusText = L10n.forContext(this).starting();
        try {
            createChannels();
        } catch (RuntimeException e) {
            Log.w(TAG, "Could not create notification channels: " + e.getMessage());
        }
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        String action = intent != null ? intent.getAction() : null;
        if (ACTION_STOP_RING.equals(action)) {
            stopRinging();
            if (!running) {
                // A stop tap arrived after the monitor process was recreated; do not leave a
                // headless started service behind.
                stopSelf(startId);
                return START_NOT_STICKY;
            }
            return START_STICKY;
        }
        if (ACTION_SNOOZE.equals(action) || ACTION_DISMISS.equals(action)) {
            handleSilenceAction(action, intent);
            if (!running) {
                stopSelf(startId);
                return START_NOT_STICKY;
            }
            return START_STICKY;
        }
        try {
            Notification status = buildStatusNotification(statusText);
            if (Build.VERSION.SDK_INT >= 34) {
                startForeground(NOTIF_STATUS, status, ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE);
            } else {
                startForeground(NOTIF_STATUS, status);
            }
        } catch (RuntimeException e) {
            // E.g. ForegroundServiceStartNotAllowedException: fail quiet instead of crashing.
            Log.e(TAG, "Could not start foreground monitor: " + e.getMessage());
            stopSelf(startId);
            return START_NOT_STICKY;
        }
        running = true;
        if (worker == null || !worker.isAlive()) {
            try {
                worker = new Thread(() -> {
                    try {
                        runLoop();
                    } catch (Throwable t) {
                        Log.e(TAG, "Monitor thread stopped unexpectedly", t);
                    }
                }, "RustMarketAlertMonitor");
                worker.setDaemon(true);
                worker.start();
            } catch (Throwable t) {
                Log.e(TAG, "Could not start monitor thread", t);
            }
        }
        if (ACTION_REFRESH.equals(action)) {
            wakeWorker();
        }
        if (ACTION_PREVIEW.equals(action)) {
            try {
                Snapshot snapshot = loadSnapshot();
                Log.i(TAG, "Preview requested");
                startRinging(snapshot.ring, snapshot.volumeEscalation);
            } catch (Throwable t) {
                Log.w(TAG, "Preview failed: " + t.getMessage());
            }
        }
        return START_STICKY;
    }

    private void handleSilenceAction(String action, Intent intent) {
        int notifId = intent != null ? intent.getIntExtra(EXTRA_NOTIF_ID, -1) : -1;
        String key = intent != null ? intent.getStringExtra(EXTRA_KEY) : null;
        stopRinging();
        cancelAlertNotification(notifId);
        if (ACTION_SNOOZE.equals(action) && key != null && !key.isEmpty()) {
            int minutes = intent.getIntExtra(EXTRA_MINUTES, 15);
            if (minutes < 1) minutes = 1;
            if (minutes > MAX_SNOOZE_MINUTES) minutes = MAX_SNOOZE_MINUTES;
            synchronized (STATE_LOCK) {
                try {
                    State state = loadState(this);
                    state.snoozed.put(key, System.currentTimeMillis() + minutes * 60_000L);
                    // Clear the current trigger mark so the alert can fire again once the
                    // snooze expires while the price is still beyond the threshold.
                    state.triggered.remove(key);
                    saveState(this, state);
                    Log.i(TAG, "Alert snoozed for " + minutes + "m: " + key);
                } catch (Exception e) {
                    Log.w(TAG, "Could not persist snooze: " + e.getMessage());
                }
            }
        } else if (ACTION_DISMISS.equals(action)) {
            Log.i(TAG, "Alert dismissed: " + key);
        }
    }

    private void cancelAlertNotification(int notifId) {
        NotificationManager nm = getSystemService(NotificationManager.class);
        if (nm == null) return;
        try {
            if (notifId > 0 && notifId != NOTIF_STATUS) nm.cancel(notifId);
        } catch (RuntimeException e) {
            Log.w(TAG, "Could not cancel alert notification: " + e.getMessage());
        }
    }

    @Override
    public void onTaskRemoved(Intent rootIntent) {
        // Recents swipe removes only the UI task; the foreground monitor lives in :monitor.
        Log.i(TAG, "Task removed; monitor stays in foreground");
        super.onTaskRemoved(rootIntent);
    }

    @Override
    public void onDestroy() {
        running = false;
        Thread current = worker;
        worker = null;
        if (current != null) current.interrupt();
        synchronized (WAKE_LOCK) {
            WAKE_LOCK.notifyAll();
        }
        super.onDestroy();
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }

    private static void startServiceQuiet(Context context, Intent intent) {
        try {
            context.startService(intent);
        } catch (RuntimeException e) {
            Log.w(TAG, "Could not send service action: " + e.getMessage());
        }
    }

    /**
     * AlertActivity lives in the UI process while the ringtone plays in :monitor, so stopping
     * playback has to go through the service rather than touching a static field locally.
     */
    static void requestStopRinging(Context context) {
        if (context == null) return;
        startServiceQuiet(context, new Intent(context, AlertService.class).setAction(ACTION_STOP_RING));
    }

    static void requestSnooze(Context context, String key, int minutes, int notifId) {
        if (context == null) return;
        Intent intent = new Intent(context, AlertService.class).setAction(ACTION_SNOOZE);
        intent.putExtra(EXTRA_KEY, key == null ? "" : key);
        intent.putExtra(EXTRA_MINUTES, minutes);
        intent.putExtra(EXTRA_NOTIF_ID, notifId);
        startServiceQuiet(context, intent);
    }

    static void requestDismiss(Context context, String key, int notifId) {
        if (context == null) return;
        Intent intent = new Intent(context, AlertService.class).setAction(ACTION_DISMISS);
        intent.putExtra(EXTRA_KEY, key == null ? "" : key);
        intent.putExtra(EXTRA_NOTIF_ID, notifId);
        startServiceQuiet(context, intent);
    }

    static void wakeWorker() {
        synchronized (WAKE_LOCK) {
            refreshRequested = true;
            WAKE_LOCK.notifyAll();
        }
    }

    private void createChannels() {
        L10n l10n = L10n.forContext(this);
        NotificationManager nm = getSystemService(NotificationManager.class);
        if (nm == null) return;
        try {
            NotificationChannel status = new NotificationChannel(
                    CHANNEL_STATUS, l10n.channelStatusName(), NotificationManager.IMPORTANCE_LOW);
            status.setDescription(l10n.channelStatusDesc());
            status.setShowBadge(false);
            nm.createNotificationChannel(status);

            NotificationChannel alert = new NotificationChannel(
                    CHANNEL_ALERT, l10n.channelAlertName(), NotificationManager.IMPORTANCE_HIGH);
            alert.setDescription(l10n.channelAlertDesc());
            // The ringing tone is played and looped by the service itself so it keeps ringing until
            // dismissed; the channel only drives the heads-up card and full-screen intent.
            alert.enableVibration(false);
            alert.setSound(null, null);
            alert.setLockscreenVisibility(Notification.VISIBILITY_PUBLIC);
            nm.createNotificationChannel(alert);
        } catch (RuntimeException e) {
            Log.w(TAG, "Notification channel setup failed: " + e.getMessage());
        }
    }

    private static void stopRinging() {
        MAIN.removeCallbacks(STOP_RING);
        MAIN.removeCallbacks(RAMP);
        synchronized (RING_LOCK) {
            MediaPlayer current = ringtone;
            ringtone = null;
            if (current != null) {
                try {
                    if (current.isPlaying()) current.stop();
                } catch (Exception ignored) {
                    // Player already released.
                }
                try {
                    current.release();
                } catch (Exception ignored) {
                    // Player already released.
                }
            }
        }
        Vibrator vibrator = activeVibrator;
        activeVibrator = null;
        if (vibrator != null) {
            try {
                vibrator.cancel();
            } catch (Exception ignored) {
                // Vibrator unavailable.
            }
        }
    }

    private static void rampStep() {
        MediaPlayer player = ringtone;
        if (player == null) return;
        long elapsed = SystemClock.uptimeMillis() - rampStartAt;
        float fraction = rampDurationMs <= 0
                ? 1f
                : Math.min(1f, elapsed / (float) rampDurationMs);
        float volume = 0.2f + 0.8f * fraction;
        try {
            player.setVolume(volume, volume);
        } catch (Exception ignored) {
            // Player released mid-ramp.
        }
        if (fraction < 1f) MAIN.postDelayed(RAMP, 500L);
    }

    private static RingtoneConfig parseRingtone(JSONObject ring) {
        RingtoneConfig cfg = new RingtoneConfig();
        if (ring == null) return cfg;
        cfg.useCustom = ring.optBoolean("use_custom", false);
        long startSec = ring.optLong("start_sec", 0L);
        long durationSec = ring.optLong("duration_sec", 45L);
        if (startSec < 0) startSec = 0;
        if (startSec > 3600) startSec = 3600;
        if (durationSec < 1) durationSec = 1;
        if (durationSec > 3600) durationSec = 3600;
        // 0.3.0+ writes the millisecond trim window; older configs only have
        // start_sec, which meant "start there and loop the rest of the track".
        long trimStartMs = ring.optLong("trim_start_ms", -1L);
        long trimEndMs = ring.optLong("trim_end_ms", 0L);
        if (trimStartMs < 0) trimStartMs = startSec * 1000L;
        if (trimStartMs < 0) trimStartMs = 0;
        if (trimStartMs > MAX_TRIM_MS) trimStartMs = MAX_TRIM_MS;
        if (trimEndMs < 0) trimEndMs = 0;
        if (trimEndMs > MAX_TRIM_MS) trimEndMs = MAX_TRIM_MS;
        cfg.startMs = trimStartMs;
        cfg.endMs = trimEndMs;
        cfg.durationMs = durationSec * 1000L;
        return cfg;
    }

    /** Reads config.json and ringtone.json into one snapshot for a monitor iteration. */
    private Snapshot loadSnapshot() {
        Snapshot snap = new Snapshot();
        File dir = new File(getFilesDir(), "rust-market");
        JSONObject root = null;
        try {
            File configFile = new File(dir, "config.json");
            if (configFile.exists()) root = new JSONObject(readText(configFile));
        } catch (Throwable e) {
            Log.w(TAG, "Could not read config: " + e.getMessage());
        }
        if (root != null) {
            snap.language = root.optString("language", "System");
            snap.vibration = root.optString("vibration", "Default");
            snap.volumeEscalation = root.optBoolean("volume_escalation", false);
            snap.telegramEnabled = root.optBoolean("telegram_enabled", false);
            snap.telegramToken = root.isNull("telegram_token")
                    ? "" : trimBounded(root.optString("telegram_token", ""), 200);
            snap.telegramChatId = root.isNull("telegram_chat_id")
                    ? "" : trimBounded(root.optString("telegram_chat_id", ""), 64);
            snap.ring = parseRingtone(root.optJSONObject("ringtone"));

            JSONArray watch = root.optJSONArray("watchlist");
            if (watch != null) {
                for (int i = 0; i < watch.length() && snap.watchlist.size() < MAX_WATCHLIST; i++) {
                    String symbol = watch.optString(i, "").trim().toUpperCase(Locale.US);
                    if (!symbol.isEmpty() && !snap.watchlist.contains(symbol)) {
                        snap.watchlist.add(symbol);
                    }
                }
            }

            JSONArray array = root.optJSONArray("alerts");
            if (array != null) {
                for (int i = 0; i < array.length() && snap.alerts.size() < MAX_ALERTS; i++) {
                    JSONObject item = array.optJSONObject(i);
                    if (item == null) continue;
                    String symbol = item.optString("symbol", "").trim().toUpperCase(Locale.US);
                    String condition = item.optString("condition", "");
                    double price = item.optDouble("price", Double.NaN);
                    if (symbol.isEmpty() || !Double.isFinite(price)) continue;
                    if (!"Above".equals(condition) && !"Below".equals(condition)) continue;
                    String kind = "Percent".equals(item.optString("kind", "Price"))
                            ? "Percent" : "Price";
                    double baseline = item.optDouble("baseline", 0.0);
                    if ("Percent".equals(kind)) {
                        if (price <= 0.0 || price > 100.0
                                || !Double.isFinite(baseline) || baseline <= 0.0) {
                            continue;
                        }
                    } else if (price < 0.0) {
                        continue;
                    }
                    long id = item.optLong("id", 0L);
                    long updatedAt = item.optLong("updated_at", 0L);
                    boolean once = item.optBoolean("once", false);
                    int dec = item.has("decimals") && !item.isNull("decimals")
                            ? item.optInt("decimals", decimals(symbol))
                            : decimals(symbol);
                    if (dec < 0) dec = 0;
                    if (dec > 8) dec = 8;
                    snap.alerts.add(new Alert(id, updatedAt, symbol, price, condition, kind,
                            baseline, once, dec));
                }
            }
        }
        if (snap.ring.useCustom) {
            try {
                File metaFile = new File(dir, "ringtone.json");
                if (metaFile.exists()) {
                    JSONObject meta = new JSONObject(readText(metaFile));
                    String name = meta.optString("file", "");
                    if (!name.isEmpty()) {
                        String safe = new File(name).getName();
                        File candidate = new File(dir, safe);
                        if (candidate.isFile() && candidate.length() > 0) {
                            snap.ring.customFile = candidate;
                        }
                    }
                }
            } catch (Exception e) {
                Log.w(TAG, "Could not read ringtone metadata: " + e.getMessage());
            }
        }
        return snap;
    }

    private static String trimBounded(String value, int maxLen) {
        String trimmed = value == null ? "" : value.trim();
        if (trimmed.length() > maxLen) return "";
        return trimmed;
    }

    private static String readText(File file) throws Exception {
        try (FileInputStream in = new FileInputStream(file);
                BufferedReader reader = new BufferedReader(
                        new InputStreamReader(in, StandardCharsets.UTF_8))) {
            StringBuilder text = new StringBuilder();
            String line;
            while ((line = reader.readLine()) != null) {
                if (text.length() + line.length() > MAX_CONFIG_CHARS) {
                    throw new IllegalStateException("Config file is too large");
                }
                text.append(line).append('\n');
            }
            return text.toString();
        }
    }

    /** Writes {@code text} via a temp file rename so a crash cannot leave a truncated file. */
    static void atomicWrite(File file, String text) throws Exception {
        File parent = file.getParentFile();
        if (parent != null && !parent.exists() && !parent.mkdirs()) {
            throw new IllegalStateException("Could not create " + parent);
        }
        File temp = new File(parent, "." + file.getName() + ".tmp");
        byte[] bytes = text.getBytes(StandardCharsets.UTF_8);
        try (FileOutputStream out = new FileOutputStream(temp)) {
            out.write(bytes);
            out.flush();
            try {
                out.getFD().sync();
            } catch (Exception ignored) {
                // Best-effort fsync.
            }
        }
        if (!temp.renameTo(file)) {
            if (file.exists() && !file.delete()) {
                // Retry rename over the old file anyway; fall back to a direct write below.
            }
            if (!temp.renameTo(file)) {
                try (FileOutputStream out = new FileOutputStream(file)) {
                    out.write(bytes);
                    out.flush();
                }
                temp.delete();
            }
        }
    }

    private static AudioAttributes ringtoneAttributes() {
        // Price alerts are alarm-class interruptions: USAGE_ALARM routes playback through
        // STREAM_ALARM and keeps the ringtone audible in Do Not Disturb when the DND policy allows
        // alarms (Android's default Priority / "Alarms only" behaviour). Notification/ring usages
        // are muted by DND even when the alarm stream is allowed.
        return new AudioAttributes.Builder()
                .setUsage(AudioAttributes.USAGE_ALARM)
                .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION)
                .build();
    }

    /**
     * Builds a non-looping player over a custom track that loops the trimmed clip
     * {@code [startMs, endMs)} until {@link #stopRinging()} or the ring duration timer ends it.
     */
    private MediaPlayer createCustomPlayer(File file, long startMs, long endMs) throws Exception {
        MediaPlayer player = new MediaPlayer();
        try {
            player.setAudioAttributes(ringtoneAttributes());
            player.setDataSource(file.getAbsolutePath());
            player.prepare();
            int trackMs = player.getDuration();
            long start = Math.max(0L, Math.min(startMs, Integer.MAX_VALUE));
            if (trackMs > 0 && start >= trackMs - 250) {
                Log.i(TAG, "Custom ringtone start offset " + start + " ms is past track end ("
                        + trackMs + " ms), starting from 0");
                start = 0;
            }
            long end = endMs;
            if (trackMs > 0) {
                if (end <= 0 || end > trackMs) end = trackMs;
                if (end <= start + 250) {
                    Log.i(TAG, "Custom ringtone trim end " + endMs + " ms is invalid (start="
                            + start + ", track=" + trackMs + "), looping to track end");
                    end = trackMs;
                }
            } else if (end <= start + 250) {
                end = 0;
            }
            final int loopStart = (int) start;
            final long clipMs = end > start ? end - start : 0L;
            if (loopStart > 0) player.seekTo(loopStart, MediaPlayer.SEEK_CLOSEST);
            player.setLooping(false);
            lastLoopAt = SystemClock.uptimeMillis();
            player.setOnCompletionListener(mp -> restartLoop(mp, loopStart, clipMs));
            if (clipMs > 0) {
                final long clip = clipMs;
                final MediaPlayer looping = player;
                final Runnable[] tick = new Runnable[1];
                tick[0] = () -> {
                    synchronized (RING_LOCK) {
                        if (looping != ringtone) return;
                    }
                    if (!restartLoop(looping, loopStart, clip)) return;
                    MAIN.postDelayed(tick[0], clip);
                };
                MAIN.postDelayed(tick[0], clip);
            }
            Log.i(TAG, "Ringtone: custom " + file.getName() + " start=" + loopStart
                    + "ms end=" + (end > 0 ? end : trackMs) + "ms clip=" + clipMs
                    + "ms track=" + trackMs + "ms");
            return player;
        } catch (Exception e) {
            try {
                player.release();
            } catch (Exception ignored) {
                // Already released.
            }
            throw e;
        }
    }

    /**
     * Seeks back to the clip start and resumes playback. Both the clip timer and the completion
     * listener call this; {@link #lastLoopAt} makes the second caller within half a clip a no-op.
     * Returns false when this player is no longer the active ringtone.
     */
    private static boolean restartLoop(MediaPlayer mp, int loopStart, long clipMs) {
        synchronized (RING_LOCK) {
            if (mp != ringtone) return false;
            long now = SystemClock.uptimeMillis();
            if (clipMs > 0 && now - lastLoopAt < clipMs / 2) return true;
            lastLoopAt = now;
        }
        try {
            if (loopStart > 0) mp.seekTo(loopStart, MediaPlayer.SEEK_CLOSEST);
            if (!mp.isPlaying()) mp.start();
        } catch (Exception e) {
            Log.w(TAG, "Custom ringtone loop failed: " + e.getMessage());
        }
        return true;
    }

    /** Builds a looping player over the device's default ringtone. */
    private MediaPlayer createDefaultPlayer() throws Exception {
        Uri uri = RingtoneManager.getDefaultUri(RingtoneManager.TYPE_RINGTONE);
        if (uri == null) uri = RingtoneManager.getDefaultUri(RingtoneManager.TYPE_ALARM);
        if (uri == null) uri = RingtoneManager.getDefaultUri(RingtoneManager.TYPE_NOTIFICATION);
        if (uri == null) return null;
        MediaPlayer player = new MediaPlayer();
        try {
            player.setAudioAttributes(ringtoneAttributes());
            player.setDataSource(this, uri);
            player.setLooping(true);
            player.prepare();
            Log.i(TAG, "Ringtone: default");
            return player;
        } catch (Exception e) {
            try {
                player.release();
            } catch (Exception ignored) {
                // Already released.
            }
            throw e;
        }
    }

    private void startRinging(RingtoneConfig cfg, boolean escalateVolume) {
        stopRinging();
        MediaPlayer player = null;
        synchronized (RING_LOCK) {
            if (cfg.useCustom) {
                if (cfg.customFile != null) {
                    try {
                        player = createCustomPlayer(cfg.customFile, cfg.startMs, cfg.endMs);
                    } catch (Exception e) {
                        Log.w(TAG, "Custom ringtone failed (" + e.getMessage()
                                + "), falling back to the default ringtone");
                    }
                } else {
                    Log.w(TAG, "Custom ringtone enabled but no audio file is attached,"
                            + " falling back to the default ringtone");
                }
            }
            if (player == null) {
                try {
                    player = createDefaultPlayer();
                } catch (Exception e) {
                    Log.w(TAG, "Ringtone playback failed: " + e.getMessage());
                }
            }
            if (player == null) return;
            try {
                if (escalateVolume) {
                    try {
                        player.setVolume(0.2f, 0.2f);
                    } catch (Exception ignored) {
                        // Volume ramp will retry on the next tick.
                    }
                }
                player.start();
                ringtone = player;
            } catch (Exception e) {
                Log.w(TAG, "Ringtone start failed: " + e.getMessage());
                try {
                    player.release();
                } catch (Exception ignored) {
                    // Already released.
                }
                return;
            }
        }
        long durationMs = Math.max(1000L, cfg.durationMs);
        MAIN.removeCallbacks(STOP_RING);
        MAIN.postDelayed(STOP_RING, durationMs);
        MAIN.removeCallbacks(RAMP);
        if (escalateVolume) {
            rampStartAt = SystemClock.uptimeMillis();
            rampDurationMs = Math.min(durationMs, 15_000L);
            MAIN.postDelayed(RAMP, 500L);
        }
    }

    private Notification buildStatusNotification(String text) {
        L10n l10n = L10n.forContext(this);
        Intent open = new Intent(this, MainActivity.class);
        open.setFlags(Intent.FLAG_ACTIVITY_NEW_TASK
                | Intent.FLAG_ACTIVITY_CLEAR_TOP
                | Intent.FLAG_ACTIVITY_SINGLE_TOP);
        PendingIntent pi = PendingIntent.getActivity(
                this, 0, open, PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE);
        return new Notification.Builder(this, CHANNEL_STATUS)
                .setSmallIcon(R.drawable.ic_stat_market)
                .setContentTitle(l10n.statusTitle())
                .setContentText(text)
                .setOngoing(true)
                .setShowWhen(false)
                .setContentIntent(pi)
                .setCategory(Notification.CATEGORY_SERVICE)
                .setVisibility(Notification.VISIBILITY_PUBLIC)
                .build();
    }

    private void updateStatus(String text) {
        statusText = text;
        NotificationManager nm = getSystemService(NotificationManager.class);
        if (nm != null) {
            try {
                nm.notify(NOTIF_STATUS, buildStatusNotification(text));
            } catch (RuntimeException e) {
                Log.w(TAG, "Status notification update failed: " + e.getMessage());
            } catch (Throwable t) {
                Log.w(TAG, "Status notification update failed: " + t.getMessage());
            }
        }
    }

    static State loadState(Context context) {
        State state = new State();
        File file = new File(new File(context.getFilesDir(), "rust-market"), "alert_state.json");
        if (!file.isFile()) return state;
        try {
            JSONObject root = new JSONObject(readText(file));
            JSONArray triggered = root.optJSONArray("triggered");
            if (triggered != null) {
                for (int i = 0; i < triggered.length() && state.triggered.size() < 1024; i++) {
                    String key = triggered.optString(i, "");
                    if (!key.isEmpty()) state.triggered.add(key);
                }
            }
            JSONArray fired = root.optJSONArray("fired_once");
            if (fired != null) {
                for (int i = 0; i < fired.length() && state.firedOnce.size() < 1024; i++) {
                    String key = fired.optString(i, "");
                    if (!key.isEmpty()) state.firedOnce.add(key);
                }
            }
            JSONObject snoozed = root.optJSONObject("snoozed");
            if (snoozed != null) {
                Iterator<String> keys = snoozed.keys();
                while (keys.hasNext() && state.snoozed.size() < 1024) {
                    String key = keys.next();
                    long until = snoozed.optLong(key, 0L);
                    if (!key.isEmpty() && until > 0L) state.snoozed.put(key, until);
                }
            }
        } catch (Throwable e) {
            Log.w(TAG, "Could not read alert state: " + e.getMessage());
        }
        return state;
    }

    static void saveState(Context context, State state) {
        try {
            JSONObject root = new JSONObject();
            JSONArray triggered = new JSONArray();
            for (String key : state.triggered) triggered.put(key);
            root.put("triggered", triggered);
            JSONArray fired = new JSONArray();
            for (String key : state.firedOnce) fired.put(key);
            root.put("fired_once", fired);
            JSONObject snoozed = new JSONObject();
            for (Map.Entry<String, Long> entry : state.snoozed.entrySet()) {
                snoozed.put(entry.getKey(), entry.getValue());
            }
            root.put("snoozed", snoozed);
            File dir = new File(context.getFilesDir(), "rust-market");
            atomicWrite(new File(dir, "alert_state.json"), root.toString());
        } catch (Throwable e) {
            Log.w(TAG, "Could not save alert state: " + e.getMessage());
        }
    }

    private void appendHistory(Alert alert, double current, String message) {
        synchronized (HISTORY_LOCK) {
            try {
                File dir = new File(getFilesDir(), "rust-market");
                File file = new File(dir, "alert_history.json");
                JSONArray array = new JSONArray();
                if (file.isFile()) {
                    try {
                        array = new JSONArray(readText(file));
                    } catch (Exception ignored) {
                        array = new JSONArray();
                    }
                }
                JSONObject entry = new JSONObject();
                entry.put("symbol", alert.symbol);
                entry.put("kind", alert.kind);
                entry.put("condition", alert.condition);
                entry.put("target", alert.price);
                entry.put("baseline", alert.baseline);
                entry.put("trigger_price", current);
                entry.put("timestamp", System.currentTimeMillis());
                entry.put("once", alert.once);
                entry.put("message", message);
                array.put(entry);
                int start = Math.max(0, array.length() - MAX_HISTORY);
                JSONArray trimmed = new JSONArray();
                for (int i = start; i < array.length(); i++) trimmed.put(array.get(i));
                atomicWrite(file, trimmed.toString());
            } catch (Throwable e) {
                Log.w(TAG, "Could not append alert history: " + e.getMessage());
            }
        }
    }

    private void runLoop() {
        while (running) {
            long sleepMs = POLL_IDLE_MS;
            try {
                Snapshot snap = loadSnapshot();
                L10n l10n = L10n.resolve(snap.language);
                String time = new SimpleDateFormat("HH:mm", Locale.getDefault()).format(new Date());

                List<String> symbols = new ArrayList<>(snap.watchlist);
                for (Alert alert : snap.alerts) {
                    if (!symbols.contains(alert.symbol)) symbols.add(alert.symbol);
                }
                Map<String, Quote> quotes = symbols.isEmpty() ? null : fetchQuotes(symbols);
                boolean anyLive = false;
                if (quotes != null) {
                    for (Quote quote : quotes.values()) {
                        if (quote.live) {
                            anyLive = true;
                            break;
                        }
                    }
                    try {
                        WidgetRenderer.publishFromQuotes(
                                this, snap.watchlist, quotes, snap.language);
                    } catch (Throwable t) {
                        Log.w(TAG, "Widget publish failed: " + t.getMessage());
                    }
                }

                if (snap.alerts.isEmpty()) {
                    synchronized (STATE_LOCK) {
                        State state = loadState(this);
                        if (!state.triggered.isEmpty() || !state.firedOnce.isEmpty()
                                || !state.snoozed.isEmpty()) {
                            state.triggered.clear();
                            state.firedOnce.clear();
                            state.snoozed.clear();
                            saveState(this, state);
                        }
                    }
                    updateStatus(l10n.activeNoAlerts(time));
                    sleepMs = anyLive ? POLL_LIVE_MS : POLL_IDLE_MS;
                } else if (quotes == null) {
                    updateStatus(l10n.monitoringOffline(snap.alerts.size(), time));
                    sleepMs = POLL_ALERTS_MS;
                } else {
                    long now = System.currentTimeMillis();
                    List<Alert> fired = new ArrayList<>();
                    synchronized (STATE_LOCK) {
                        State state = loadState(this);
                        Set<String> currentKeys = new HashSet<>();
                        boolean changed = false;
                        for (Alert alert : snap.alerts) {
                            String key = alert.key();
                            currentKeys.add(key);
                            Long snoozeUntil = state.snoozed.get(key);
                            if (snoozeUntil != null && snoozeUntil <= now) {
                                // Snooze expired: re-arm the alert so a still-hit repeat alert
                                // rings again instead of staying silently marked triggered.
                                state.snoozed.remove(key);
                                state.triggered.remove(key);
                                snoozeUntil = null;
                                changed = true;
                            }
                            if (alert.once && (state.firedOnce.contains(key)
                                    || state.triggered.contains(key))) {
                                continue;
                            }
                            if (snoozeUntil != null) {
                                continue;
                            }
                            Quote quote = quotes.get(alert.symbol);
                            if (quote == null || !Double.isFinite(quote.price)) continue;
                            boolean hit = alert.isHit(quote.price);
                            if (hit) {
                                if (state.triggered.add(key)) {
                                    changed = true;
                                    fired.add(alert);
                                    if (alert.once) state.firedOnce.add(key);
                                }
                            } else if (state.triggered.remove(key)) {
                                changed = true;
                            }
                        }
                        if (state.triggered.retainAll(currentKeys)) changed = true;
                        if (state.firedOnce.retainAll(currentKeys)) changed = true;
                        if (state.snoozed.keySet().retainAll(currentKeys)) changed = true;
                        if (changed) saveState(this, state);
                    }
                    for (Alert alert : fired) {
                        Quote quote = quotes.get(alert.symbol);
                        try {
                            trigger(alert, quote.price, snap, l10n);
                        } catch (Throwable t) {
                            Log.e(TAG, "Alert trigger failed: " + t.getMessage(), t);
                        }
                    }

                    Alert first = snap.alerts.get(0);
                    Quote firstQuote = quotes.get(first.symbol);
                    String quote = "";
                    if (firstQuote != null && Double.isFinite(firstQuote.price)) {
                        quote = " · " + first.symbol + " "
                                + formatPrice(firstQuote.price, first.decimals);
                    }
                    updateStatus(l10n.monitoring(snap.alerts.size(), quote, time));
                    sleepMs = anyLive ? POLL_LIVE_MS : POLL_ALERTS_MS;
                }
            } catch (Throwable e) {
                // Keep the monitor alive across transient parsing, storage or platform errors.
                Log.e(TAG, "Monitor iteration failed; retrying: " + e.getMessage(), e);
                sleepMs = POLL_ALERTS_MS;
            }
            if (!waitForWake(sleepMs)) return;
        }
    }

    /** Sleeps until the interval elapses or {@link #ACTION_REFRESH} asks for an immediate pass. */
    private boolean waitForWake(long sleepMs) {
        synchronized (WAKE_LOCK) {
            if (!running) return false;
            if (refreshRequested) {
                refreshRequested = false;
                return true;
            }
            try {
                WAKE_LOCK.wait(sleepMs);
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
                return false;
            }
            refreshRequested = false;
            return running;
        }
    }

    /** Fetches quotes for the given symbols; returns null when the request fails. */
    static Map<String, Quote> fetchQuotes(List<String> symbols) {
        HttpURLConnection connection = null;
        try {
            StringBuilder url = new StringBuilder("https://biquote.io/api/latest?");
            Set<String> seen = new LinkedHashSet<>();
            for (String symbol : symbols) {
                if (seen.add(symbol)) {
                    url.append("symbols=")
                            .append(URLEncoder.encode(symbol, "UTF-8"))
                            .append("&");
                }
            }
            if (seen.isEmpty()) return Collections.emptyMap();
            connection = (HttpURLConnection) new URL(url.toString()).openConnection();
            connection.setConnectTimeout(10_000);
            connection.setReadTimeout(12_000);
            connection.setRequestProperty("Accept", "application/json");
            if (connection.getResponseCode() != 200) {
                connection.disconnect();
                return null;
            }
            StringBuilder body = new StringBuilder();
            try (BufferedReader reader = new BufferedReader(new InputStreamReader(
                    connection.getInputStream(), StandardCharsets.UTF_8))) {
                String line;
                while ((line = reader.readLine()) != null) {
                    body.append(line);
                }
            }
            JSONObject root = new JSONObject(body.toString());
            Map<String, Quote> quotes = new HashMap<>();
            for (String symbol : seen) {
                JSONObject quote = root.optJSONObject(symbol);
                if (quote == null) continue;
                double mid = quote.optDouble("mid", Double.NaN);
                if (!Double.isFinite(mid)) mid = quote.optDouble("last", Double.NaN);
                if (!Double.isFinite(mid)) continue;
                double change = quote.optDouble("dayDiffPercent", 0.0);
                if (!Double.isFinite(change)) change = 0.0;
                boolean live = "open".equals(quote.optString("marketState", ""))
                        && !quote.optBoolean("stale", false);
                quotes.put(symbol, new Quote(mid, change, live));
            }
            return quotes;
        } catch (Exception e) {
            Log.w(TAG, "Quote fetch failed: " + e.getMessage());
            return null;
        } finally {
            if (connection != null) connection.disconnect();
        }
    }

    private static int decimals(String symbol) {
        Integer value = DECIMALS.get(symbol);
        return value == null ? 2 : value;
    }

    private static String formatPrice(double value, int decimals) {
        return String.format(Locale.US, "%." + decimals + "f", value);
    }

    private static String formatPercent(double value) {
        return String.format(Locale.US, "%.2f", value);
    }

    private void trigger(Alert alert, double current, Snapshot snap, L10n l10n) {
        int decimals = alert.decimals;
        boolean percent = alert.isPercent();
        String currentText = formatPrice(current, decimals);
        String targetText = percent ? formatPercent(alert.price) : formatPrice(alert.price, decimals);
        String condLocal = l10n.condition(alert.condition);
        String message = l10n.notifMessage(alert.symbol, percent, condLocal, targetText, currentText);
        String historyMessage = l10n.historyMessage(
                alert.symbol, percent, alert.condition, targetText);
        Log.i(TAG, "Alert triggered: " + message);
        appendHistory(alert, current, historyMessage);

        NotificationManager nm = getSystemService(NotificationManager.class);
        if (nm != null) {
            int id = nextNotificationId.incrementAndGet();
            String key = alert.key();
            Intent alertIntent = new Intent(this, AlertActivity.class);
            alertIntent.setFlags(Intent.FLAG_ACTIVITY_NEW_TASK
                    | Intent.FLAG_ACTIVITY_CLEAR_TOP
                    | Intent.FLAG_ACTIVITY_SINGLE_TOP);
            alertIntent.putExtra("symbol", alert.symbol);
            alertIntent.putExtra("message", message);
            alertIntent.putExtra("current", currentText);
            alertIntent.putExtra(EXTRA_KEY, key);
            alertIntent.putExtra(EXTRA_NOTIF_ID, id);
            PendingIntent fullScreen = PendingIntent.getActivity(
                    this, id, alertIntent,
                    PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE);

            Intent open = new Intent(this, MainActivity.class);
            open.setFlags(Intent.FLAG_ACTIVITY_NEW_TASK
                    | Intent.FLAG_ACTIVITY_CLEAR_TOP
                    | Intent.FLAG_ACTIVITY_SINGLE_TOP);
            PendingIntent content = PendingIntent.getActivity(
                    this, id + 100_000, open,
                    PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE);

            Intent stopRing = new Intent(this, AlertService.class).setAction(ACTION_STOP_RING);
            PendingIntent stopSound = PendingIntent.getService(
                    this, id + 200_000, stopRing,
                    PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE);

            Intent snooze = new Intent(this, AlertService.class).setAction(ACTION_SNOOZE)
                    .putExtra(EXTRA_KEY, key)
                    .putExtra(EXTRA_MINUTES, 15)
                    .putExtra(EXTRA_NOTIF_ID, id);
            PendingIntent snoozePi = PendingIntent.getService(
                    this, id + 300_000, snooze,
                    PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE);

            Intent dismiss = new Intent(this, AlertService.class).setAction(ACTION_DISMISS)
                    .putExtra(EXTRA_KEY, key)
                    .putExtra(EXTRA_NOTIF_ID, id);
            PendingIntent dismissPi = PendingIntent.getService(
                    this, id + 400_000, dismiss,
                    PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE);

            Notification notification = new Notification.Builder(this, CHANNEL_ALERT)
                    .setSmallIcon(R.drawable.ic_stat_market)
                    .setContentTitle(l10n.notifTitle(alert.symbol, percent))
                    .setContentText(message)
                    .setStyle(new Notification.BigTextStyle().bigText(message))
                    .setAutoCancel(true)
                    .setContentIntent(content)
                    .setFullScreenIntent(fullScreen, true)
                    .setDeleteIntent(dismissPi)
                    .addAction(new Notification.Action.Builder(
                            android.R.drawable.ic_media_pause, l10n.actionStop(), stopSound).build())
                    .addAction(new Notification.Action.Builder(
                            android.R.drawable.ic_lock_idle_alarm, l10n.actionSnooze15(), snoozePi).build())
                    .addAction(new Notification.Action.Builder(
                            android.R.drawable.ic_menu_close_clear_cancel, l10n.actionDismiss(), dismissPi).build())
                    .setCategory(Notification.CATEGORY_ALARM)
                    .setVisibility(Notification.VISIBILITY_PUBLIC)
                    .setWhen(System.currentTimeMillis())
                    .setShowWhen(true)
                    .build();
            nm.notify(id, notification);
        }

        startRinging(snap.ring, snap.volumeEscalation);
        vibrate(snap.vibration);
        wakeScreenSoon();
        if (snap.telegramEnabled) {
            sendTelegramAsync(snap, "Rust Market: " + message);
        }
    }

    private void sendTelegramAsync(Snapshot snap, String text) {
        String token = snap.telegramToken;
        String chatId = snap.telegramChatId;
        if (token.isEmpty() || chatId.isEmpty()) return;
        Thread thread = new Thread(() -> {
            TelegramSender.Result result = TelegramSender.send(token, chatId, text);
            if (result.ok) {
                Log.i(TAG, "Telegram alert sent");
            } else {
                Log.w(TAG, "Telegram alert failed: " + result.message);
            }
        }, "RustMarketTelegramAlert");
        thread.setDaemon(true);
        thread.start();
    }

    private void vibrate(String pattern) {
        if ("Off".equals(pattern)) return;
        long[] waveform;
        if ("Pulse".equals(pattern)) {
            waveform = new long[] {0, 200, 150, 200, 150, 350};
        } else if ("Long".equals(pattern)) {
            waveform = new long[] {0, 1200};
        } else {
            waveform = new long[] {0, 600, 250, 600, 250, 900};
        }
        try {
            Vibrator vibrator = (Vibrator) getSystemService(VIBRATOR_SERVICE);
            if (vibrator != null && vibrator.hasVibrator()) {
                activeVibrator = vibrator;
                vibrator.vibrate(VibrationEffect.createWaveform(waveform, -1));
            }
        } catch (Exception e) {
            Log.w(TAG, "Vibration failed: " + e.getMessage());
        }
    }

    /**
     * Fallback for devices where the full-screen intent does not wake the display.
     * Delayed so the full-screen intent is decided while the screen is still off.
     */
    private void wakeScreenSoon() {
        Thread thread = new Thread(() -> {
            try {
                Thread.sleep(700L);
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
                return;
            }
            try {
                PowerManager pm = (PowerManager) getSystemService(POWER_SERVICE);
                if (pm == null || pm.isInteractive()) return;
                @SuppressWarnings("deprecation")
                PowerManager.WakeLock wakeLock = pm.newWakeLock(
                        PowerManager.SCREEN_BRIGHT_WAKE_LOCK
                                | PowerManager.ACQUIRE_CAUSES_WAKEUP
                                | PowerManager.ON_AFTER_RELEASE,
                        "rustmarket:alert");
                wakeLock.acquire(10_000L);
            } catch (Throwable e) {
                Log.w(TAG, "Wake failed: " + e.getMessage());
            }
        }, "RustMarketWake");
        thread.setDaemon(true);
        thread.start();
    }
}
