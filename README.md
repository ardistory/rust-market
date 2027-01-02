# Rust Market

**Rust Market** is a price-alert app for crypto, metals, indices, and forex pairs, written in Rust
with the [CPUI](https://cpui.io) UI framework. Android is the primary target; the same code also
builds as a desktop app.

Quotes and charts come from the public [biquote.io](https://biquote.io) API — no API key required.

| Market | Add pair | Detail chart (Candles) | Detail chart (Area) |
| --- | --- | --- | --- |
| <img src="docs/screenshots/market.png" width="220" alt="Market watchlist"> | <img src="docs/screenshots/add-pair.png" width="220" alt="Add pair drawer"> | <img src="docs/screenshots/chart-candles.png" width="220" alt="Candlestick detail chart"> | <img src="docs/screenshots/chart-area.png" width="220" alt="Area line detail chart"> |

| Settings | Alerts | Notification | Full-screen alert (screen off) |
| --- | --- | --- | --- |
| <img src="docs/screenshots/settings.png" width="220" alt="Settings drawer"> | <img src="docs/screenshots/alerts.png" width="220" alt="Alerts tab"> | <img src="docs/screenshots/alert-notification.png" width="220" alt="Alert notification"> | <img src="docs/screenshots/alert-screen-off.png" width="220" alt="Full-screen alert"> |

## Download

Get the latest APK from [**Releases**](https://github.com/ardistory/rust-market/releases/latest):

- `rust-market-0.4.1.apk` - signed release build, version 0.4.1 (versionCode 10)
- `rust-market-0.4.1.aab` - Android App Bundle for Google Play
- `rust-market-0.4.1-windows-x64.exe` - desktop release build for Windows (x64)
- `rust-market-0.4.1-fgs-declaration.mp4` - screen recording for the Play foreground-service declaration (set an alert, screen off, full-screen alert)
- Android APK includes `arm64-v8a` and `x86_64` native libraries
- Minimum Android 8.0 (API 26), target Android 16 (API 36), 16 KB page size compatible
- Package: `dev.rustmarket`

Install the APK on a device (`adb install rust-market-0.4.1.apk` or copy it to the phone and open
it). The APK is signed with a self-generated release key, so allow installation from unknown
sources if Android asks. Run the desktop executable directly on Windows 10/11 x64 (no installer).
The repo itself does not contain binaries; they are attached to Releases.

## Google Play

Version 0.4.1 is the current Play-target build (versionCode 10): target SDK 36, 16 KB native page
alignment, predictive back, background monitor isolated in its own process, hardened against
crashes and corrupt state, alarm-stream alert audio, Instagram-style waveform ringtone trimmer,
snooze/dismiss actions, percent and one-shot alerts, alert history with local-timezone timestamps,
home-screen widgets, Telegram alerts, English/Bahasa Indonesia UI, chart indicators with zoom/pan,
backup/restore and adaptive polling. 0.4.1 also fixes Android Activity recreation (the app can be
closed with Back and relaunched safely within the same process) and adds Windows tray/background
monitoring with automatic Telegram alert delivery. The store graphics and privacy policy live in
this repository. See [`store/listing.md`](store/listing.md) for the listing text, declaration
answers and Play Console checklist. Publishing on Google Play requires the account owner's Play
Console account.

## What's new in 0.4.1

- **Local-timezone alert history**: timestamps are rendered in the device's local timezone
  (`MM-DD HH:MM`) instead of UTC.
- **Android Activity recreation fixed**: vendored `winit` 0.30.13 and `cpui` 0.4.3 patches make the
  event loop exit on `MainEvent::Destroy` and replace the stale `AndroidApp`; the
  `MainActivity.onDestroy()` process-kill workaround is removed. Back from the main screen finishes
  the Activity normally, leaving `:monitor` alive, and relaunch starts a fresh Activity in the same
  process without `EventLoop can't be recreated` or an ANR.
- **Desktop tray and background monitoring (Windows)**: closing the window hides it to the system
  tray; the tray menu has Open and Quit, and left-click or double-click reopens the window. While
  hidden, a 1-second tick keeps quote polling, alert checks, alert history and Telegram delivery
  running.
- **Desktop automatic Telegram delivery**: alert messages are sent through the same Telegram Bot
  API helper as the Test message (with the token), and delivery results are surfaced in the
  Telegram status line.
- **Fresh 0.4.1 store assets**: new emulator screenshots (`docs/screenshots/`) and an FGS
  declaration recording (`store/fgs-declaration-0.4.1.mp4`).

## Features

### Market & watchlist

- **Search** the watchlist by symbol or name.
- **Custom watchlist** persisted on disk, up to 20 pairs. The default watchlist has six built-in
  pairs: `BTCUSD`, `XAUUSD`, `USTEC`, `USOIL`, `EURUSD`, `GBPUSD`.
- **Add pair** drawer with live search over the biquote symbol catalogue (instruments quoted in the
  last 7 days, 692 symbols at the time of writing), or type any code (`[A-Z0-9.]`, 2–16 characters)
  to add a custom symbol. An explicitly empty watchlist is kept empty.
- Remove a pair with the **×** button on its card. A confirmation dialog (**Remove pair?** —
  Cancel / Remove) appears before the pair is deleted; existing price alerts for that pair are
  kept.
- Live price, bid/ask, daily change, market state (`LIVE` / `CLOSED`), and a 1H sparkline on every
  card. Polling is adaptive: 15 seconds while live quotes are present, 30 seconds with alerts but
  closed markets, and 60 seconds when idle. Sparkline history refreshes every 5 minutes.

### Charts & alerts

- Tap a card to open the **detail sheet**: day high/low, bid/ask, **5m / 15m / 30m / 1H / 4H / 1D**
  intervals, crosshair readout, and a **chart style switch** between **Area line** and
  **Candlestick**.
- **Indicators (0.4.0)**: optional **MA20 / MA50** overlays and a **Wilder RSI(14)** sub-panel,
  toggled in Settings and persisted.
- **Zoom & pan (0.4.0)**: zoom in/out buttons, pinch-to-zoom on touch screens, a **Pan** toggle for
  dragging the chart, and reset to the full series. The minimum window is 12 bars; zoomed charts
  show previous/next chevrons for stepping through history.
- The chart style can also be changed in Settings; the choice is saved.
- Create alerts from a card, from the detail sheet (including a chosen price from the chart), or
  from the Alerts tab:
  - **Price alerts**: `Above` or `Below` a target price.
  - **Percent alerts (0.4.0)**: `Above` or `Below` a percentage move from the live quote sampled
    when the alert is created (the baseline is shown as `Baseline <price>`, e.g. `1%`, up to
    ±100%). Editing an alert keeps its id and baseline.
  - **Once / Repeat (0.4.0)**: **Once** fires a single time and stays consumed until edited;
    **Repeat** re-arms when price crosses back.
  - Alerts show `Monitoring`, `Snoozed Nm`, or `Triggered`, and can be edited in place.
- On Android, a triggered alert:
  - posts a notification with **Stop sound**, **Snooze 15m** and **Dismiss** actions (plus
    `Snooze 1h` on the full-screen alert),
  - wakes the screen and shows a **full-screen alert** over the lock screen (`OPEN RUST MARKET` /
    `SNOOZE` / `DISMISS`),
  - vibrates using the selected pattern and plays the alert ringtone on the Android alarm stream
    (audible in Do Not Disturb when the DND policy allows alarms), optionally ramping volume from
    20% to 100% over up to 15 seconds,
  - sends a Telegram message when Telegram alerts are enabled,
  - records the trigger in **Alert history** (up to 200 entries, newest last; clearable),
  - keeps running in a dedicated `:monitor` process: swiping the app away from Recents or closing
    the UI does not stop the foreground monitor or remove its status notification,
  - is restored after reboot (`BootReceiver`, also in `:monitor`) and restarts with `START_STICKY`.
- Alert prices are formatted with each symbol's decimals (built-in pairs, catalogue digits, or a
  sensible default for custom symbols).
- Alert runtime state (triggered, once-consumed, snoozed) lives in `alert_state.json`; snoozes
  expire automatically and are capped at 24 hours.

### Custom alert ringtone

Open **Settings** (sliders icon in the header) to configure:

- **Language (0.4.0)**: `System`, `English`, or `Bahasa Indonesia`; applies immediately to the
  app, notifications, monitor status and full-screen alert. `System` picks Bahasa for `in`/`id`
  device locales and English otherwise.
- **Chart**: style, **Moving averages (MA20 / MA50)**, and **RSI (14)** indicators (0.4.0).
- **Sound**: `System default` or `Custom track`.
- **Audio file**: pick any audio file with the system file picker. On Android the file is copied
  into app storage, so the alert keeps working if the original file is moved or the temporary picker
  permission expires. The track name and length are shown (e.g. `test_ringtone.wav · Length 01:15`).
- **Waveform trim**: after attaching a track, a waveform of the audio is drawn with two draggable
  handles. Drag the start handle, drag the end handle, or slide the highlighted window to choose
  the exact clip; tap outside the handles to jump the nearest handle to that position. The minimum
  clip length is 1 second. Start, Clip and End times are shown below the waveform in `mm:ss`.
- **Ring duration**: 5, 10, 15, 20, 30, 45, 60, 90, 120, 180, or 300 seconds. The selected trim
  clip loops until this duration elapses, then the alert sound stops.
- **Preview** and **Stop** buttons (Android) to audition the trimmed ringtone looping with the
  current settings without waiting for an alert.
- **Vibration (0.4.0)**: `Default`, `Pulse`, `Long`, or `Off`.
- **Volume escalation (0.4.0)**: starts alerts at 20% volume and ramps to full over up to 15
  seconds.
- **Telegram alerts (0.4.0)**: enable delivery, enter a bot token (masked, with reveal) and chat
  ID, and send a **Test message** that reports success or the Telegram API error.
- **Backup & restore (0.4.0)**: export the whole config (watchlist, alerts, chart, ringtone,
  language, notification, Telegram settings) to a JSON file via the system document picker, or
  import a backup file or a raw `config.json`. Imports are sanitized; invalid entries are dropped.
- The trim is saved when the handle is released. Attaching a new audio file resets the trim to the
  whole track. Configs from 0.2.1 with `start_sec` migrate to a trim starting at that second and
  running to the end of the track. Tracks without decodable audio (e.g. MIDI) still play with the
  full-track clip shown as a flat baseline.
- If no file is attached, custom sound is disabled, or playback fails, the app falls back to the
  system default ringtone.

### Telegram alerts (0.4.0, desktop delivery 0.4.1)

Enable **Send alerts to Telegram** in Settings, paste a bot token from [@BotFather](https://t.me/BotFather)
and the target chat ID, then tap **Test message**. Triggered alerts are sent with the alert text
(condition, threshold, current price) through the Telegram Bot API; failures are logged without
exposing the token and never block the local notification. Telegram delivery runs from the Android
monitor service. On desktop (0.4.1) each triggered alert is sent asynchronously from the background
tick loop, even while the window is hidden in the tray; the result is written to
`telegram-delivery.json` and shown in the settings Telegram status line.

### Backup & restore (0.4.0)

**Export backup** writes `rust-market-backup.json`:

```json
{
  "format": "rust-market-backup",
  "version": 1,
  "exported_at": 1798872000000,
  "app_version": "0.4.1",
  "config": { "...": "full Config object" }
}
```

**Import backup** accepts this envelope or a raw `config.json`, up to 2 MiB. The file is parsed,
sanitized (unique alert ids, dropped invalid alerts and symbols, clamped trim), saved atomically and
picked up immediately by the monitor service. On Android the picker result is staged in
`import-pending.json` and read by the UI; on desktop the native file dialog is used directly.

### Home-screen widgets (0.4.0, Android)

- **Watchlist 2×1**: shows the first watchlist pair with price, daily change and a refresh button.
- **Watchlist 4×2**: shows up to four watchlist pairs with prices, changes and last-update time.
- Both widgets read the watchlist and language from the current config, fetch live quotes in a
  background thread, persist the snapshot atomically to `widget.json`, and are refreshed by the
  monitor service on every successful poll. Tapping refresh re-fetches quotes immediately; tapping
  the widget opens Rust Market. Green/red changes and `—` placeholders for unavailable prices are
  localized.

### Desktop parity (0.4.0, tray/background 0.4.1)

The desktop build shares the same watchlist, charts, indicators, zoom/pan, percent/once alerts,
alert history, Telegram settings/test, backup export/import with native file dialogs, language
selection, vibration/volume settings (stored for parity; audio playback is Android-only) and
adaptive polling. Home-screen widgets are Android-only. Alert popups on desktop are shown in-app
and appended to `alert_history.json`.

On Windows (0.4.1) the app runs with a system tray icon: closing the window hides it instead of
exiting, the tray menu offers **Open Rust Market** and **Quit Rust Market**, and left-clicking or
double-clicking the tray icon reopens the window. Background monitoring continues while hidden: a
1-second tick polls config/backup files, evaluates alerts and sends Telegram messages for triggered
alerts. The initial window is opened once at startup; **Quit Rust Market** ends the tray, background
workers and the process.

### Do Not Disturb & alarm audio (0.2.1)

- All alert and preview playback uses Android's alarm usage (`USAGE_ALARM` / `STREAM_ALARM`) for
  both the system default ringtone and a custom track. In Do Not Disturb this keeps the sound
  playing when the DND policy allows alarms (Priority / "Alarms only"), instead of being muted as a
  notification or ringtone stream.
- Alarm volume must be above zero, and the DND policy must allow alarms. Total Silence blocks
  alarm audio as well. DND can still suppress the full-screen and heads-up alert UI; 0.2.1 changes
  the audio routing only.

### Other

- Light/dark theme toggle, manual refresh, local persistence of watchlist, alerts, chart style,
  indicators, language, alert/notification settings, Telegram settings and ringtone settings.
- Localized English / Bahasa Indonesia UI, notifications, monitor status and full-screen alert
  via `src/i18n.rs` with a Java mirror (`L10n.java`) for the service process.
- Predictive back navigation: back closes open drawers/sheets; back on the main screen exits to
  the launcher while the alert monitor keeps running in the background.
- Desktop build shares the UI and uses a native file dialog to attach a ringtone file; audio
  preview/playback is implemented on Android only. Desktop supports alert history, Telegram test,
  backup export/import, chart indicators/zoom/pan and adaptive polling.

### Anti-crash hardening (0.2.0+)

- Every shared state lock recovers from a poisoned mutex instead of panicking, and the CPUI
  `ui`/`update` passes plus background detail/catalogue/quote workers run under `catch_unwind`;
  a failed worker clears its loading flag and reports an inline error.
- Config, symbol cache and ringtone metadata are written with a temp-file + rename so a kill or
  crash mid-save cannot truncate the previous good file. Config load sanitizes the watchlist and
  alerts (drops malformed/non-finite entries, caps counts, clamps decimals).
- Quote/chart parsing filters non-finite candles, bounds bars/symbols, and the chart formatter
  clamps decimals and rejects non-finite pointer values.
- Android: `AlertService` guards foreground start, channel setup, notification updates, status
  prefs, alert parsing and the monitor loop (`Throwable` catch with retry); bounded config file
  reads. `MainActivity`, `BootReceiver`, `AlertActivity` and `RingtoneBridge` guard service
  starts, permission prompts, picker results, and full-screen alert rendering.

## How it works

Rust owns the UI, state, persistence, and networking; a small Java layer on Android handles
notifications, the foreground alert service, full-screen alert activity, and audio playback.

| biquote endpoint | Used for |
| --- | --- |
| `GET /api/latest?symbols=A&symbols=B…` | Latest quotes for every watchlist pair (one request) |
| `GET /api/{symbol}/ohlc?interval=…&limit=…` | Sparklines (`1h`, 48 bars) and detail charts (`5m`/`15m`/`30m`/`1h`/`4h`/`1d`, 96 bars) |
| `GET /api/symbols?quotedWithinDays=7` | Symbol catalogue for the Add pair drawer (cached for 24 hours) |

The SignalR WebSocket hub is not used; alerts are evaluated against the adaptive quote refresh
(15 s live / 30 s closed-with-alerts / 60 s idle). Android also posts Telegram messages with
`https://api.telegram.org/bot<token>/sendMessage` when Telegram alerts are enabled.
The chart indicators are client-side: SMA20/SMA50 and Wilder RSI(14) over the fetched bars.
See `memory/project-overview.md` for more detailed architecture and testing notes.

## Data files

Everything is stored in the app's private data directory under `rust-market/`:

- **Android**: `/data/data/dev.rustmarket/files/rust-market/`
- **Desktop**: `%APPDATA%\rust-market\` (or `./rust-market/` when `APPDATA` is not set)

| File | Purpose |
| --- | --- |
| `config.json` | Watchlist, alerts, chart style/indicators, language, ringtone, vibration, Telegram settings |
| `symbols.json` | Cached symbol catalogue (24-hour TTL) |
| `ringtone.json` | Metadata of the attached custom ringtone: `{"file","name","durationMs","waveform","attachedAt"}` |
| `custom_ringtone.<ext>` | Copy of the attached audio file |
| `alert_state.json` | Android monitor runtime state: triggered keys, once-consumed keys, snooze expiry |
| `alert_history.json` | Triggered alert history, newest last, capped at 200 entries |
| `widget.json` | Last widget snapshot: `{updatedAt, language, entries:[{symbol,price,decimals,change,live}]}` |
| `import-pending.json` | Staged backup file written by the Android picker and consumed by the UI |
| `telegram-test.json` | Last Telegram test result: `{ok, message, at}` |
| `telegram-delivery.json` | Pending desktop Telegram alert delivery result, consumed by the UI into the Telegram status line |

Example `config.json`:

```json
{
  "alerts": [
    {
      "id": 1,
      "symbol": "ETHUSD",
      "kind": "Price",
      "price": 3000.0,
      "condition": "Above",
      "baseline": 0.0,
      "once": false,
      "triggered": false,
      "updated_at": 1798872000000,
      "decimals": 2
    },
    {
      "id": 2,
      "symbol": "BTCUSD",
      "kind": "Percent",
      "price": 2.0,
      "condition": "Above",
      "baseline": 46872.9,
      "once": true,
      "triggered": false,
      "updated_at": 1798872000001,
      "decimals": 2
    }
  ],
  "telegram_enabled": true,
  "telegram_token": "123456:ABC…",
  "telegram_chat_id": "123456789",
  "watchlist": ["BTCUSD", "XAUUSD", "USTEC", "USOIL", "EURUSD", "GBPUSD"],
  "chart_style": "Area",
  "ringtone": {
    "use_custom": true,
    "start_sec": 60,
    "duration_sec": 15,
    "trim_start_ms": 60000,
    "trim_end_ms": 75000
  },
  "language": "System",
  "vibration": "Default",
  "volume_escalation": false,
  "chart_ma": true,
  "chart_rsi": true
}
```

`chart_style` is `"Area"` or `"Candles"`, `language` is `"System"`, `"English"` or `"Bahasa"`,
`vibration` is `"Default"`, `"Pulse"`, `"Long"` or `"Off"`. Alert `kind` is `"Price"` or `"Percent"`
(`price` is the target level or percentage magnitude; `baseline` is the quote sampled at creation
for percent alerts). Runtime state keys are `id|updated_at`; edits bump `updated_at` so stale
trigger/snooze state never carries over. Older configs are migrated on load: ids and edit stamps
are assigned, malformed alerts and invalid percent values are dropped.

## Build from source

### Prerequisites

- Rust (stable) with Cargo and the Android targets you want to build:
  `rustup target add aarch64-linux-android x86_64-linux-android`
- `cargo-ndk` 4.x (`cargo install cargo-ndk`)
- Android SDK with platform 36 and build-tools; Android NDK `27.2.12479018` (the version pinned in
  `android/app/build.gradle.kts`)
- JDK 17 or newer (tested with JDK 21); Android Gradle Plugin 9.5.3 and Gradle 9.9.2 are pulled by
  the wrapper
- `ANDROID_HOME` and `ANDROID_NDK_HOME` pointing at your SDK/NDK
- On Windows with the GNU Rust toolchain, a working C compiler is needed by `ring`/`rustls`; see
  [`memory/build-toolchain-fixes.md`](memory/build-toolchain-fixes.md) for the exact setup and
  environment variables used for this project.

### Android

```bash
# Debug APK (debug-signed)
cd android
./gradlew assembleDebug
# -> app/build/outputs/apk/debug/app-debug.apk

# Release APK
./gradlew assembleRelease
# -> app/build/outputs/apk/release/app-release.apk

# Release Android App Bundle for Google Play
./gradlew bundleRelease
# -> app/build/outputs/bundle/release/app-release.aab
```

On Windows use `.\android\gradlew.bat -p android assembleRelease bundleRelease`.

ABIs are controlled by `cpui.abis` in `android/gradle.properties` (default: `arm64-v8a,x86_64`).
Override per build with `-Pcpui.abis=arm64-v8a`.

Release signing reads `android/keystore.properties` when present:

```properties
storeFile=rust-market-release.jks
storePassword=…
keyAlias=…
keyPassword=…
```

That file and `*.jks` / `*.keystore` files are gitignored. Without it the release build is
unsigned. The Gradle build invokes `cargo metadata` and `cargo ndk`, so Cargo must be on `PATH`.

### Desktop

```bash
cargo build --release
./target/release/rust-market        # rust-market.exe on Windows
```

The 0.4.1 desktop build is published as `rust-market-0.4.1-windows-x64.exe` on the Releases page.
It uses `%APPDATA%\rust-market\` for config, symbol cache, alert history and ringtone files; no
installer is required. On Windows the build links `tray-icon` 0.21 and runs through
`cpui::run_in_background`; closing the window hides it to the tray, and the tray menu's Quit item
exits the process.

## Project layout

```
├── src/
│   ├── app.rs          # App state and all CPUI screens/drawers
│   ├── alert.rs        # Alert condition helpers
│   ├── biquote.rs      # biquote REST client and symbol cache
│   ├── chart.rs        # Area/candles, indicators (MA/RSI), zoom/pan, hit testing
│   ├── waveform.rs     # Ringtone waveform trim math and canvas drawing
│   ├── config.rs       # config.json / backup envelope / alert sanitizing / ringtone files
│   ├── history.rs      # alert_state.json + alert_history.json shared with the service
│   ├── i18n.rs         # English / Bahasa Indonesia strings and locale resolution
│   ├── tray.rs         # Windows system tray icon, menu and click actions (Windows only)
│   ├── android.rs      # JNI bridge to RingtoneBridge and PlatformBridge (Android only)
│   ├── lib.rs          # Module wiring and android_main
│   └── main.rs         # Desktop entry point (cpui::run_in_background on Windows)
├── vendor/             # Patched winit 0.30.13 and cpui 0.4.3 (Android Activity recreation fix)
├── assets/             # Tray icon RGBA bytes
├── android/            # Gradle project (Java layer + manifest + widget resources)
├── docs/               # Landing page, privacy policy and README screenshots (GitHub Pages /docs)
├── store/              # Play Store icon, feature graphic, FGS declaration video and listing checklist
├── scripts/            # Small API probe scripts
├── memory/             # Development notes and build/test findings
├── dist/               # Local release APK/AAB/EXE/MP4 output (gitignored; uploaded to Releases)
└── Cargo.toml
```

## Known limitations

- **Activity teardown on Android (fixed in 0.4.1)**: the app vendors `winit` 0.30.13 and `cpui`
  0.4.3 under `vendor/` (selected through `[patch.crates-io]`) with two patches: winit exits the
  event loop on `MainEvent::Destroy` and lifts the non-Android one-event-loop guard for the Android
  platform, and CPUI stores the `AndroidApp` in a replaceable slot so a fresh Activity in the same
  process gets a fresh handle. `MainActivity.onDestroy()` no longer kills the UI process; Back from
  the main screen finishes the Activity cleanly and relaunching opens a new Activity in the same
  process while `AlertService`/`BootReceiver` continue in `:monitor`. Common configuration changes
  (font scale, locale, layout direction, dark mode, density and screen size) are still handled
  without recreating the Activity, and the foreground monitor + notification survive closing the
  UI, swiping the task from Recents, and sticky service restarts.
- **Full-screen alerts on Android 14+**: Android only grants full-screen notification permission
  automatically to calling and alarm apps. Rust Market asks once for this permission in system
  settings; if it is declined or later revoked, alerts fall back to a heads-up notification with
  sound, vibration and a Stop sound action. Some device vendors may also require excluding the app
  from battery optimization for reliable background alerts.
- **Do Not Disturb**: alert audio is routed to the alarm stream and is only audible while the DND
  policy allows alarms and alarm volume is nonzero; Total Silence blocks alarm audio. DND may also
  suppress the full-screen and heads-up alert UI.
- **Telegram**: delivery requires a valid bot token and chat ID with network access. Telegram is a
  third-party service; rate limits or outages can delay or drop messages, and delivery failures
  never block local notifications. The token is stored locally in `config.json` and masked in the
  UI; it is redacted from logs.
- **Widgets**: home-screen widgets are Android-only and read the current watchlist from
  `config.json`; they show the first pair (2×1) or first four pairs (4×2) and update on the
  monitor poll or manual refresh.
- **Custom symbols**: symbols not in the catalogue can be added manually, but prices and charts
  only appear if biquote accepts and returns data for that code.
- **Catalogue coverage**: the Add pair catalogue lists instruments quoted within the last 7 days;
  other instruments have to be added by code.
- **Limits**: up to 20 watchlist pairs, up to 200 alerts, percent alerts up to 100%, alert history
  200 entries, backup files up to 2 MiB, minimum trim clip 1 second, ring duration up to
  300 seconds. Waveform decoding covers the first 20 minutes of a track and is unavailable for
  formats without a decodable audio track (e.g. MIDI).
- **Desktop**: the desktop target compiles and shares the same UI; Android remains the primary
  tested target. Custom ringtone preview/playback, vibration, volume escalation, full-screen
  alerts, notification actions and home-screen widgets are Android-only; desktop alert popups are
  shown in-app and recorded in `alert_history.json`. On Windows (0.4.1) closing the window hides it
  to the tray while background monitoring, alert checks and Telegram delivery keep running; tray
  icon and menu are Windows-only (other desktop platforms exit on window close). Telegram alert
  delivery happens while the desktop process is running.
- biquote.io is a third-party data source; quotes may be delayed, stale, or unavailable, and
  markets can be closed. Alerts are checked on an adaptive poll (15 seconds while live quotes are
  present) and are not guaranteed to catch every price movement.

## Disclaimer

Rust Market is an unofficial hobby app, not affiliated with biquote.io. Nothing in the app is
financial advice; market data is provided by biquote.io and should be verified before making any
decision.

## Credits

- UI framework: [CPUI](https://cpui.io) (built on [winit](https://github.com/rust-windowing/winit))
- Market data: [biquote.io](https://biquote.io)
- Android runtime glue: `android-activity`, `jni`, `android-ndk`
