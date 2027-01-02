package dev.rustmarket;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.Intent;
import android.content.SharedPreferences;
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
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.atomic.AtomicInteger;

/**
 * Foreground service that monitors the price alerts stored by the Rust UI in
 * {@code files/rust-market/config.json} and notifies the user with sound, vibration and a
 * full-screen alert even when the app is in the background or the screen is off.
 */
public class AlertService extends Service {
    private static final String TAG = "RustMarketAlert";
    static final String CHANNEL_STATUS = "rm_status";
    static final String CHANNEL_ALERT = "rm_alert";
    static final String ACTION_STOP_RING = "dev.rustmarket.STOP_RING";
    static final String ACTION_PREVIEW = "dev.rustmarket.PREVIEW_RING";
    private static final long DEFAULT_DURATION_MS = 45_000L;
    private static final long MAX_TRIM_MS = 6L * 60L * 60L * 1000L;
    static final int NOTIF_STATUS = 1001;
    private static final Object RING_LOCK = new Object();
    private static final Handler MAIN = new Handler(Looper.getMainLooper());
    private static final Runnable STOP_RING = AlertService::stopRinging;
    private static volatile MediaPlayer ringtone;
    /** Uptime of the last clip restart, used to keep timer and completion from double-looping. */
    private static volatile long lastLoopAt;
    private static final String PREFS = "rm_service";
    private static final String KEY_TRIGGERED = "triggered";
    private static final long POLL_WITH_ALERTS_MS = 15_000L;
    private static final long POLL_IDLE_MS = 5_000L;
    private static final int MAX_CONFIG_CHARS = 2 * 1024 * 1024;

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
        final String symbol;
        final double price;
        final String condition;
        final int decimals;

        Alert(String symbol, double price, String condition, int decimals) {
            this.symbol = symbol;
            this.price = price;
            this.condition = condition;
            this.decimals = decimals;
        }

        String key() {
            return symbol + "|" + condition + "|" + Double.toString(price);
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

    @Override
    public void onCreate() {
        super.onCreate();
        try {
            createChannels();
        } catch (RuntimeException e) {
            Log.w(TAG, "Could not create notification channels: " + e.getMessage());
        }
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        if (intent != null && ACTION_STOP_RING.equals(intent.getAction())) {
            stopRinging();
            if (!running) {
                // A stop tap arrived after the monitor process was recreated; do not leave a
                // headless started service behind.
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
        if (intent != null && ACTION_PREVIEW.equals(intent.getAction())) {
            try {
                RingtoneConfig cfg = loadRingtoneConfig();
                Log.i(TAG, "Preview requested");
                startRinging(cfg);
            } catch (Throwable t) {
                Log.w(TAG, "Preview failed: " + t.getMessage());
            }
        }
        return START_STICKY;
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
        super.onDestroy();
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }

    /**
     * AlertActivity lives in the UI process while the ringtone plays in :monitor, so stopping
     * playback has to go through the service rather than touching a static field locally.
     */
    static void requestStopRinging(android.content.Context context) {
        try {
            Intent stop = new Intent(context, AlertService.class).setAction(ACTION_STOP_RING);
            context.startService(stop);
        } catch (RuntimeException e) {
            Log.w(TAG, "Could not send stop-ring request: " + e.getMessage());
        }
    }

    private void createChannels() {
        NotificationManager nm = getSystemService(NotificationManager.class);
        if (nm == null) return;
        try {

        NotificationChannel status = new NotificationChannel(
                CHANNEL_STATUS, "Rust Market status", NotificationManager.IMPORTANCE_LOW);
        status.setDescription("Shows that Rust Market is running and monitoring price alerts.");
        status.setShowBadge(false);
        nm.createNotificationChannel(status);

        NotificationChannel alert = new NotificationChannel(
                CHANNEL_ALERT, "Price alerts", NotificationManager.IMPORTANCE_HIGH);
        alert.setDescription("Sound, vibration and screen wake when a price alert triggers.");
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

    static void stopRinging() {
        MAIN.removeCallbacks(STOP_RING);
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
    }

    /** Reads the ringtone section of config.json and the attached file metadata. */
    private RingtoneConfig loadRingtoneConfig() {
        RingtoneConfig cfg = new RingtoneConfig();
        File dir = new File(getFilesDir(), "rust-market");
        try {
            File configFile = new File(dir, "config.json");
            if (configFile.exists()) {
                String text = readText(configFile);
                JSONObject ring = new JSONObject(text).optJSONObject("ringtone");
                if (ring != null) {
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
                }
            }
        } catch (Exception e) {
            Log.w(TAG, "Could not read ringtone config: " + e.getMessage());
        }
        if (cfg.useCustom) {
            try {
                File metaFile = new File(dir, "ringtone.json");
                if (metaFile.exists()) {
                    JSONObject meta = new JSONObject(readText(metaFile));
                    String name = meta.optString("file", "");
                    if (!name.isEmpty()) {
                        String safe = new File(name).getName();
                        File candidate = new File(dir, safe);
                        if (candidate.isFile() && candidate.length() > 0) {
                            cfg.customFile = candidate;
                        }
                    }
                }
            } catch (Exception e) {
                Log.w(TAG, "Could not read ringtone metadata: " + e.getMessage());
            }
        }
        return cfg;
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

    private void startRinging(RingtoneConfig cfg) {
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
    }

    private Notification buildStatusNotification(String text) {
        Intent open = new Intent(this, MainActivity.class);
        open.setFlags(Intent.FLAG_ACTIVITY_NEW_TASK
                | Intent.FLAG_ACTIVITY_CLEAR_TOP
                | Intent.FLAG_ACTIVITY_SINGLE_TOP);
        PendingIntent pi = PendingIntent.getActivity(
                this, 0, open, PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE);
        return new Notification.Builder(this, CHANNEL_STATUS)
                .setSmallIcon(R.drawable.ic_stat_market)
                .setContentTitle("Rust Market is running")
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

    private List<Alert> loadAlerts() {
        File file = new File(getFilesDir(), "rust-market/config.json");
        if (!file.exists()) return Collections.emptyList();
        try {
            JSONObject root = new JSONObject(readText(file));
            JSONArray array = root.optJSONArray("alerts");
            if (array == null) return Collections.emptyList();
            List<Alert> alerts = new ArrayList<>();
            for (int i = 0; i < array.length(); i++) {
                JSONObject item = array.optJSONObject(i);
                if (item == null) continue;
                String symbol = item.optString("symbol", "");
                String condition = item.optString("condition", "");
                double price = item.optDouble("price", Double.NaN);
                if (symbol.isEmpty() || !Double.isFinite(price)) continue;
                if (!"Above".equals(condition) && !"Below".equals(condition)) continue;
                int dec = item.optInt("decimals", decimals(symbol));
                if (dec < 0) dec = 0;
                if (dec > 8) dec = 8;
                alerts.add(new Alert(symbol, price, condition, dec));
            }
            return alerts;
        } catch (Throwable e) {
            Log.w(TAG, "Could not read alerts", e);
            return Collections.emptyList();
        }
    }

    private void runLoop() {
        SharedPreferences prefs = null;
        Set<String> triggered = new HashSet<>();
        try {
            prefs = getSharedPreferences(PREFS, MODE_PRIVATE);
            Set<String> stored = prefs.getStringSet(KEY_TRIGGERED, null);
            if (stored != null) triggered.addAll(stored);
        } catch (RuntimeException e) {
            Log.w(TAG, "Could not load triggered alerts: " + e.getMessage());
        }

        while (running) {
            long sleepMs = POLL_IDLE_MS;
            try {
                List<Alert> alerts = loadAlerts();
                String time = new SimpleDateFormat("HH:mm", Locale.getDefault()).format(new Date());

                if (alerts.isEmpty()) {
                    if (!triggered.isEmpty()) {
                        triggered.clear();
                        if (prefs != null) prefs.edit().remove(KEY_TRIGGERED).apply();
                    }
                    updateStatus("Active · no alerts set · " + time);
                    sleepMs = POLL_IDLE_MS;
                } else {
                    Map<String, Double> prices = fetchLatest(alerts);
                    if (prices == null) {
                        updateStatus("Monitoring " + alerts.size() + " alert"
                                + (alerts.size() == 1 ? "" : "s") + " · offline, retrying · " + time);
                        sleepMs = POLL_WITH_ALERTS_MS;
                    } else {
                        Set<String> currentKeys = new HashSet<>();
                        boolean changed = false;
                        for (Alert alert : alerts) {
                            String key = alert.key();
                            currentKeys.add(key);
                            Double price = prices.get(alert.symbol);
                            if (price == null || !Double.isFinite(price)) continue;
                            boolean hit = "Above".equals(alert.condition)
                                    ? price > alert.price
                                    : price < alert.price;
                            if (hit) {
                                if (triggered.add(key)) {
                                    changed = true;
                                    try {
                                        trigger(alert, price);
                                    } catch (Throwable t) {
                                        Log.e(TAG, "Alert trigger failed: " + t.getMessage(), t);
                                    }
                                }
                            } else if (triggered.remove(key)) {
                                changed = true;
                            }
                        }
                        if (triggered.retainAll(currentKeys)) changed = true;
                        if (changed && prefs != null) {
                            prefs.edit().putStringSet(KEY_TRIGGERED, new HashSet<>(triggered)).apply();
                        }

                        Alert first = alerts.get(0);
                        Double firstPrice = prices.get(first.symbol);
                        String quote = "";
                        if (firstPrice != null && Double.isFinite(firstPrice)) {
                            quote = " · " + first.symbol + " "
                                    + formatPrice(firstPrice, first.decimals);
                        }
                        updateStatus("Monitoring " + alerts.size() + " alert"
                                + (alerts.size() == 1 ? "" : "s") + quote + " · " + time);
                        sleepMs = POLL_WITH_ALERTS_MS;
                    }
                }
            } catch (Throwable e) {
                // Keep the monitor alive across transient parsing, storage or platform errors.
                Log.e(TAG, "Monitor iteration failed; retrying: " + e.getMessage(), e);
                sleepMs = POLL_IDLE_MS;
            }

            try {
                Thread.sleep(sleepMs);
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
                return;
            }
        }
    }

    private Map<String, Double> fetchLatest(List<Alert> alerts) {
        HttpURLConnection connection = null;
        try {
            StringBuilder url = new StringBuilder("https://biquote.io/api/latest?");
            Set<String> seen = new LinkedHashSet<>();
            for (Alert alert : alerts) {
                if (seen.add(alert.symbol)) {
                    url.append("symbols=")
                            .append(URLEncoder.encode(alert.symbol, "UTF-8"))
                            .append("&");
                }
            }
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
            Map<String, Double> prices = new HashMap<>();
            for (String symbol : seen) {
                JSONObject quote = root.optJSONObject(symbol);
                if (quote == null) continue;
                double mid = quote.optDouble("mid", Double.NaN);
                if (!Double.isFinite(mid)) mid = quote.optDouble("last", Double.NaN);
                if (Double.isFinite(mid)) prices.put(symbol, mid);
            }
            return prices;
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

    private void trigger(Alert alert, double current) {
        int decimals = alert.decimals;
        String currentText = formatPrice(current, decimals);
        String targetText = formatPrice(alert.price, decimals);
        String message = alert.symbol + " is " + alert.condition.toLowerCase(Locale.US)
                + " " + targetText + " (now " + currentText + ")";
        Log.i(TAG, "Alert triggered: " + message);

        NotificationManager nm = getSystemService(NotificationManager.class);
        if (nm != null) {
            Intent alertIntent = new Intent(this, AlertActivity.class);
            alertIntent.setFlags(Intent.FLAG_ACTIVITY_NEW_TASK
                    | Intent.FLAG_ACTIVITY_CLEAR_TOP
                    | Intent.FLAG_ACTIVITY_SINGLE_TOP);
            alertIntent.putExtra("symbol", alert.symbol);
            alertIntent.putExtra("message", message);
            alertIntent.putExtra("current", currentText);
            int id = nextNotificationId.incrementAndGet();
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

            Notification notification = new Notification.Builder(this, CHANNEL_ALERT)
                    .setSmallIcon(R.drawable.ic_stat_market)
                    .setContentTitle(alert.symbol + " price alert")
                    .setContentText(message)
                    .setStyle(new Notification.BigTextStyle().bigText(message))
                    .setAutoCancel(true)
                    .setContentIntent(content)
                    .setFullScreenIntent(fullScreen, true)
                    .setDeleteIntent(stopSound)
                    .addAction(new Notification.Action.Builder(
                            android.R.drawable.ic_media_pause, "Stop sound", stopSound).build())
                    .setCategory(Notification.CATEGORY_ALARM)
                    .setVisibility(Notification.VISIBILITY_PUBLIC)
                    .setWhen(System.currentTimeMillis())
                    .setShowWhen(true)
                    .build();
            nm.notify(id, notification);
        }

        vibrate();
        startRinging(loadRingtoneConfig());
        wakeScreenSoon();
    }

    private void vibrate() {
        try {
            Vibrator vibrator = (Vibrator) getSystemService(VIBRATOR_SERVICE);
            if (vibrator != null && vibrator.hasVibrator()) {
                vibrator.vibrate(VibrationEffect.createWaveform(
                        new long[] {0, 600, 250, 600, 250, 900}, -1));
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
