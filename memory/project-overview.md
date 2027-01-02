---
name: rust-market-project-overview
description: Overview of the rust-market Android price alert application project (features, architecture, build, emulator test notes)
metadata:
  type: project
---

## Project Goal

Android (.apk, `dev.rustmarket`) + desktop price-alert app written in Rust with the CPUI 0.4.3 UI
framework. Quotes from https://biquote.io/ (no API key). Features: live quotes & 1H sparklines,
price and percent alerts (Above/Below, Once/Repeat, snooze/dismiss, alert history, vibration
patterns, volume escalation, optional sound, Telegram delivery), pair search, custom watchlist,
custom alert ringtone (file, duration, Instagram-style waveform trim), chart style (area/candles),
MA20/MA50 + RSI(14) indicators, chart zoom/pan/more intervals, English/Bahasa Indonesia UI,
backup/restore, Android home-screen widgets and adaptive polling.

## Current Version & Deliverables

- Version 0.4.1 (versionCode 10) = follow-up release: alert-history timestamps in the device's
  local timezone (chrono `Local`), Android Activity recreation/relaunch fix via vendored patched
  winit 0.30.13 + cpui 0.4.3 (event loop exits on `MainEvent::Destroy`, replaceable AndroidApp,
  `MainActivity.onDestroy()` kill removed), Windows tray/background monitoring (close hides to tray,
  tray Open/Quit, left-click reopens, 1s hidden tick runs quotes/alerts/history/Telegram), desktop
  automatic Telegram alert delivery with status in settings, fresh 0.4.1 screenshots and FGS
  declaration video. Builds on 0.4.0 (versionCode 9, full roadmap release). targetSdk 36,
  compileSdk 36, minSdk 26, 16 KB page-size aligned. Local outputs:
  `dist\rust-market-0.4.1.apk`, `dist\rust-market-0.4.1.aab` (arm64-v8a + x86_64),
  `dist\rust-market-0.4.1-windows-x64.exe` and `dist\rust-market-0.4.1-fgs-declaration.mp4`.
  Earlier builds: 0.1.0–0.1.4 (versionCodes 1–5), 0.2.0 (versionCode 6), 0.2.1 (versionCode 7),
  0.3.0 (versionCode 8), 0.4.0 (versionCode 9).
- GitHub: public repo <https://github.com/ardistory/rust-market> (branch `main`), releases
  `v0.1.2`, `v0.1.3`, `v0.1.4`, `v0.2.0`, `v0.2.1`, `v0.3.0`, `v0.4.0` and new `v0.4.1`
  (Android APK + AAB + Windows x64 exe; 0.4.0 release/tag/assets remain untouched). APKs/AABs/exes
  are gitignored and published only as Release assets. Auth for pushes/API: token from
  `~/.config/opencode/opencode.jsonc` (`mcp.github.headers`), passed ephemerally via
  `GIT_CONFIG_*` env vars (never stored in remote/config).
- Play Store preparation: listing text + Console checklist in `store/listing.md`; icon
  `store/icon-512.png` (512x512 ARGB), feature graphic `store/feature-graphic.png` (1024x500
  RGB), FGS declaration video `store/fgs-declaration-0.4.1.mp4`; `docs/index.html` and
  `docs/privacy.html` served via GitHub Pages (branch `main`, `/docs`):
  <https://ardistory.github.io/rust-market/> and
  <https://ardistory.github.io/rust-market/privacy.html>. **Not yet published on Play**; user must
  own/verify Play Console account, supply public contact email, upload the FGS video unlisted,
  upload `rust-market-0.4.1.aab`.
- Release build: `.\android\gradlew.bat -p android assembleRelease bundleRelease --console=plain`
  (signs with `android/keystore.properties` if present). `cpui.abis` in `android/gradle.properties`
  is `arm64-v8a,x86_64`. Copy outputs to `dist\rust-market-0.4.1.{apk,aab}`.
- Desktop build: `cargo build --release` → `target\release\rust-market.exe`; copies to
  `dist\rust-market-0.4.1-windows-x64.exe` (Windows entry uses `cpui::run_in_background` + tray).

## Features Implemented in 0.4.1

- **Local-timezone history**: `history::format_timestamp` uses `chrono::DateTime::from_timestamp_millis`
  + `.with_timezone(&chrono::Local)` -> `%m-%d %H:%M`; `chrono` (0.4, no default features, `clock`
  + `std`) added to Cargo.toml. Test `timestamp_formats_in_local_timezone`; verified on emulator
  (15:02:59 +07 -> `01-02 15:02`).
- **Android Activity recreation fix**: `vendor/winit` (0.30.13) Android `MainEvent::Destroy` now
  calls `self.window_target.exit()`, the `EVENT_LOOP_CREATED` one-loop guard is cfg'd off for
  `android_platform` (AtomicBool import cfg-gated to avoid desktop warnings); `vendor/cpui`
  (0.4.3) and `src/android.rs` store the AndroidApp in `Mutex<Option<AndroidApp>>` so a recreated
  Activity replaces the stale handle. `MainActivity.onDestroy()` process-kill workaround removed;
  BACK finishes the Activity cleanly, same-process relaunch works without `EventLoop can't be
  recreated` or ANR. `[patch.crates-io]` points at `vendor/winit` and `vendor/cpui`.
- **Windows desktop tray/background**: `src/tray.rs` (`tray-icon` 0.21, `assets/tray-icon-32.rgba`,
  menu Open Rust Market / Quit Rust Market, left-click/double-click Open); `src/main.rs` uses
  `cpui::run_in_background`; `AppState::close_requested` hides the window on Windows instead of
  exiting; `ensure_started` factored out of `ui_pass` and also called from `update_pass` so the
  hidden window keeps a 1s tick running quotes/alerts/history; initial window opened once; tray
  actions Open/Quit handled in `update_pass`.
- **Desktop automatic Telegram delivery**: `spawn_desktop_telegram_message(token, chat, text,
  result_path)` shared by Test message (`telegram-test.json`) and triggered alerts
  (`telegram-delivery.json`); triggered desktop alerts send `Rust Market: <message>` when
  Telegram is enabled; `telegram-delivery.json` consumed into `telegram_status` with localized
  `telegram_alert_sent` / `telegram_alert_failed` strings (EN/ID).
- **Store assets**: 8 fresh emulator screenshots in `docs/screenshots/` (market, add-pair,
  chart-candles, chart-area, settings with waveform, alerts with local-time history,
  alert-notification, alert-screen-off); FGS declaration recording
  `store/fgs-declaration-0.4.1.mp4` (31.5 s, 1080x2400, 2,777,392 bytes).

## Features Implemented in 0.4.0

- **Alert model** (`src/config.rs`): `Alert` now carries `id`, `kind` (`Price` | `Percent`),
  `baseline`, `once`, `updated_at` besides symbol/price/condition/triggered/decimals. Runtime keys
  are `id|updated_at` (mirrored in Java `Alert.key()`); edits bump `updated_at` so stale
  trigger/snooze state is ignored. Percent alerts compare `(price-baseline)/baseline*100` against
  magnitude (max 100%). `MAX_PERCENT`, sanitize assigns ids/updated_at and drops invalid alerts.
- **Alert UX**: Once alerts persist a `fired_once` mark; Repeat alerts re-arm on cross-back.
  Notifications/actions localized: Stop sound / Snooze 15m / Dismiss, full-screen alert adds
  Snooze 1h; snoozes expire automatically (1..24h). Expired snoozes clear `triggered` so a still-hit
  repeat alert rings again; once alerts never re-fire. Alert history `alert_history.json` cap 200.
- **Persistence**: `alert_state.json` `{triggered, fired_once, snoozed}`; `alert_history.json`;
  `widget.json` `{updatedAt, language, entries}`; `import-pending.json`; `telegram-test.json`
  `{ok, message, at}`. Backup format `BackupFile {format:"rust-market-backup", version:1,
  exported_at, app_version, config}`; `parse_backup` accepts envelope or raw config, 2 MiB cap.
- **Telegram**: `TelegramSender.java` async Bot API `sendMessage` from the monitor service;
  Settings fields for enable/token (masked)/chat ID and Test message. Token redacted from logs.
  Desktop test message uses a ureq thread writing `telegram-test.json`.
- **Localization**: `src/i18n.rs` (`Lang::{En,Id}`, `Language::{System,English,Bahasa}` resolved
  from `cpui::preferred_languages`; `in`/`id` -> Bahasa) and Java mirror `L10n.java` for
  notifications/actions/status/widgets. Applies immediately without restart.
- **Charts**: `src/chart.rs` adds SMA20/SMA50 overlays, Wilder RSI(14) sub-panel (`RSI_HEIGHT`),
  zoom window (min `MIN_VIEW_BARS`=12 bars), pinch/button zoom, pan mode, prev/next chevrons,
  crosshair alert action, intervals 5m/15m/30m/1H/4H/1D. Settings toggles `chart_ma`, `chart_rsi`.
- **Audio/feedback**: vibration patterns Default/Pulse/Long/Off; optional volume escalation
  0.2→1.0 over up to 15s via `USAGE_ALARM`; preview/stop retained.
- **Widgets (Android)**: `WatchlistWidgetSmall` 2x1 and `WatchlistWidgetLarge` 4x2, shared
  `WidgetRenderer` (cached quotes in `widget.json`, refresh button, tap opens app, localized
  placeholders); updated by `AlertService` poll and manual refresh.
- **Adaptive polling**: Rust and Java use 15s while live quotes are present, 30s with alerts in
  closed markets, 60s idle; sparkline/catalogue caches unchanged.
- **Backup/restore**: Android `PlatformBridge` document pickers (export/import, 2 MiB cap,
  `import-pending.json` staging for Rust); desktop native `FileDialog` for backup/ringtone;
  shared sanitize/save path; monitors reload config.
- **Desktop parity**: same settings, chart indicators/zoom/pan, alert history/state, Telegram
  test, native file dialogs, adaptive polling. Widgets/audio playback remain Android-only.

## Features Implemented in 0.1.2

- **Pair search** on Market tab (filters watchlist cards by code/name).
- **Custom watchlist** persisted in `files/rust-market/config.json` (`watchlist: Vec<String>`, default
  6 built-ins BTCUSD, XAUUSD, USTEC, USOIL, EURUSD, GBPUSD; explicit empty list is preserved).
  Max 20 pairs (`MAX_WATCHLIST`), symbol validation `[A-Z0-9.]`, 2..=16 chars (`config::normalize_symbol`).
  Remove via card X; add via "Add pair" drawer (catalogue search or free-form "Add X as custom symbol").
  Ops: `Remove BTCUSD from watchlist`, add/remove persisted across restarts.
- **Symbol catalogue**: `GET /api/symbols?quotedWithinDays=7` (692 symbols, includes `hasData:false`,
  do not filter by hasData), cached `files/rust-market/symbols.json`, TTL 24h, sorted by name.
  Built-in 6 keep original names/decimals (USOIL 3, EURUSD/GBPUSD 5, others 2); catalogue entries
  use `name` + `digits` clamped 0..8; unknown symbols show name "Custom symbol", decimals 2.
  Dynamic fetch: `BiquoteClient::new(Vec<String>)` → `/api/latest?symbols=A&symbols=B...`;
  empty watchlist skips network.
- **Chart style**: detail dialog + Settings switch Area line / Candlestick, persisted
  (`chart_style: "Area" | "Candles"`, default Area). Card sparklines stay area-style; detail chart
  (and its "+" alert from chart) supports both; crosshair works for both.
- **Settings drawer** (sliders icon top-right): Chart style; Alert ringtone → Sound (System default /
  Custom track); audio card with track name + length + "Change audio file"; **Waveform trim**
  (0.3.0, CPUI canvas 104 px tall, 240 peaks, dimmed background, accent selection backdrop, tall
  handle pills + grip): drag Start/End handles, slide highlighted window (keeps clip length), tap
  outside jumps nearest handle to pointer (grab radius 22 px, min clip 1000 ms), Start / Clip / End
  `mm:ss` labels; saves config on release. Ring duration select (5,10,15,20,30,45,60,90,120,180,300 s;
  default 45); Preview / Stop (Android only); Done.
- **Custom ringtone pipeline**:
  - Java `RingtoneBridge.pickAudio(activity)` opens DocumentsUI (`audio/*`), copies chosen file to
    `files/rust-market/custom_ringtone.<ext>`, decodes waveform peaks via `MediaExtractor` +
    `MediaCodec` (240 normalized 0..100 buckets, PCM16/float, stride sampling, first 20 min, stall
    guard), writes `ringtone.json`
    `{"file","name","durationMs","attachedAt","waveform"}` (MediaMetadataRetriever for duration).
    Old attachments without waveform trigger `RingtoneBridge.ensureWaveform` (`fillMissingWaveform`)
    on the Rust side; metadata writes are serialized by `META_LOCK` and atomic.
  - Rust polls `ringtone.json` every 700 ms; an `attachedAt` change resets `trim_start_ms`/
    `trim_end_ms`/`start_sec` to the full track and saves; desktop `config::import_ringtone` writes
    the same format (durationMs 0, `attached_at` set) using cpui `FileDialog`.
  - `config.json` `ringtone: {use_custom, start_sec, duration_sec, trim_start_ms, trim_end_ms}`.
    `start_sec` mirrors trim start (older readers); `trim_end_ms == 0` means until track end; old
    configs with only `start_sec > 0` migrate to `trim_start_ms = start_sec * 1000`; sanitize caps at
    `MAX_TRIM_MS` (6 h); trim math lives in `src/waveform.rs` (`effective_range`, `grab_at`,
    `drag_range`, `x_to_ms`, `draw`).
  - `AlertService` rebuilds `RingtoneConfig` on each trigger/preview: reads `trim_start_ms`/
    `trim_end_ms` (falling back to `start_sec * 1000`), custom `MediaPlayer` (non-looping) →
    `prepare()`, `seekTo(start, SEEK_CLOSEST)`, loops trimmed clip `[start,end)` via main-handler
    clip timer + completion listener (`restartLoop`, `lastLoopAt` double-loop guard), auto-stops
    after `duration_sec` via `STOP_RING`; falls back to default ringtone if disabled/unattached/
    failed; invalid start/end falls back to 0 / track end with a log warning. Logs
    `Ringtone: custom <file> start=...ms end=...ms clip=...ms track=...ms`. `ACTION_PREVIEW` handled
    after `startForeground`; `ACTION_STOP_RING` returns before `startForeground`.
  - 0.2.1: both `MediaPlayer` and default `Ringtone` set `ringtoneAttributes()` to
    `USAGE_ALARM` + `CONTENT_TYPE_SONIFICATION`, routing playback to `STREAM_ALARM`. Under DND
    Priority on API 36, `dumpsys audio` now reports `usage=USAGE_ALARM ... mutedState:none` for
    default and custom tracks (0.2.0 used `USAGE_NOTIFICATION_RINGTONE`, muted with
    `mutedState:opPlayAudio` while DND was on). Notification channel sound remains null; alert
    audio is still played/looped only by `AlertService`.
  - Alert `decimals` passed from Rust (`item.optInt("decimals", default)`, clamped 0..8) so custom
    symbols format prices correctly in alerts/notifications.
- **JNI bridge** (`src/android.rs`): `cpui::AndroidApp` stored in `Mutex<Option<AndroidApp>>` (replaceable since 0.4.1); `JavaVM::from_raw(app.vm_as_ptr())`,
  `attach_current_thread`, `with_local_frame(8, …)`, `JObject::from_raw(env, app.activity_as_ptr())`,
  `env.call_static_method(jni_str!("dev/rustmarket/RingtoneBridge"), jni_str!("pickAudio"|"preview"|"stop"|"ensureWaveform"),
  jni_sig!("(Landroid/app/Activity;)V"), &[JValue::Object(activity)])`.

## Architecture / Files

```
rust-market/
├── Cargo.toml              # cpui 0.4.3, chrono 0.4, serde, serde_json, ureq 3.6, rustls, tokio, tokio-tungstenite, jni 0.22; tray-icon 0.21 on Windows; [patch.crates-io] winit/cpui -> vendor/
├── src/
│   ├── main.rs             # desktop entry (cpui::run_in_background on Windows)
│   ├── lib.rs              # modules; android_main(): set_data_dir → android::init(app) → cpui::run(...)
│   ├── app.rs              # AppState, all CPUI UI/state (watchlist, search, drawers, alerts, chart, ringtone, settings/backup/Telegram/history); desktop tray/background/Telegram delivery (0.4.1)
│   ├── tray.rs             # Windows tray icon/menu/click actions (Windows only, 0.4.1)
│   ├── alert.rs            # legacy alert helpers
│   ├── biquote.rs          # BiquoteClient (latest, ohlc, symbols), cache
│   ├── chart.rs            # price_chart (area/candles), MA20/MA50, RSI(14), zoom/pan window, hit-test helpers
│   ├── waveform.rs         # trim math (effective_range/grab_at/drag_range) + waveform painter + tests
│   ├── config.rs           # Config, Alert/AlertKind, Language, VibrationPattern, ChartStyle, BackupFile/parse_backup, sanitize, RingtoneSettings/Meta, atomic_write
│   ├── history.rs          # alert_state.json + alert_history.json shared with the service (cap 200); format_timestamp local timezone (chrono)
│   ├── i18n.rs             # English / Bahasa Indonesia strings and locale resolution
│   └── android.rs          # JNI calls to dev.rustmarket.RingtoneBridge and PlatformBridge (Android only); Mutex<Option<AndroidApp>>
├── vendor/winit            # winit 0.30.13 patched: MainEvent::Destroy exits loop; Android event-loop recreation allowed
├── vendor/cpui             # cpui 0.4.3 patched: replaceable AndroidApp state on Android
├── assets/                 # tray-icon-32.rgba
├── android/app/src/main/
│   ├── AndroidManifest.xml # MainActivity (NativeActivity subclass, configChanges list), AlertActivity (UI process), AlertService + BootReceiver (:monitor process, stopWithTask=false), widget receivers
│   └── java/dev/rustmarket/
│       ├── MainActivity.java     # onActivityResult → RingtoneBridge/PlatformBridge; UI-process-only onDestroy exit
│       ├── AlertActivity.java    # full-screen alert over lock screen (Snooze 1h / Dismiss / Open)
│       ├── RingtoneBridge.java   # pickAudio/import + preview/stop/ensureWaveform static JNI targets
│       ├── PlatformBridge.java   # backup export/import pickers, widget refresh, bridge to Rust UI
│       ├── TelegramSender.java   # async Telegram Bot API sendMessage, token redaction
│       ├── L10n.java             # Java mirror of English/Bahasa strings for the monitor service
│       ├── WidgetRenderer.java   # shared widget rendering + widget.json cache + quote fetch
│       ├── WatchlistWidgetSmall.java / WatchlistWidgetLarge.java # 2x1 / 4x2 AppWidgetProviders
│       └── AlertService.java     # foreground service in :monitor: adaptive poll, alerts, snooze/dismiss, ringtone/volume/vibration, history, Telegram, widgets, localized notifications
├── android/app/src/main/res/     # widget layouts, drawables, xml provider info, strings/values
├── memory/                 # this file + build-toolchain-fixes.md
├── dist/                   # release APK/AAB/EXE (gitignored)
└── scripts/                # helper probes (node WS etc.)
```

### biquote API reference

- `GET /api/latest?symbols=EURUSD&symbols=XAUUSD` → array of `{symbol,bid,ask,mid,timestamp,marketState,stale,quoteAgeSeconds,lastQuoteAt}`.
  `marketState` is `"open"`/`"closed"`; `last`/`volume` are 0 → use `mid`.
- `GET /api/{symbol}/ohlc?interval=1h&limit=100` (newest first; intervals 1m,5m,15m,1h,4h,1d per API).
- `GET /api/symbols?quotedWithinDays=7` → array incl. `{symbol,name,type,digits,hasData,...}`.
- `GET /api/active`, WebSocket SignalR `wss://biquote.io/hubs/tick` (not used for alerts currently).
- Docs: https://biquote.io/docs/, https://biquote.io/llms.txt

### Build & Toolchain

- Rust stable (rustc 1.99.1) `x86_64-pc-windows-gnu`, w64devkit C compiler (see build-toolchain-fixes.md),
  cargo-ndk 4.1.2 via Gradle `cargo ndk` task, NDK 27.2.12479018, compileSdk 36, minSdk 26, targetSdk 36.
- Gradle build env reminder:
  `RUSTUP_HOME=S:\LARAGON\bin\rust\.rustup`, `CARGO_HOME=S:\LARAGON\bin\rust\.cargo`,
  `ANDROID_HOME=D:\Aplikasi\AndroidSDK`, `ANDROID_NDK_HOME=D:\Aplikasi\AndroidSDK\ndk\27.2.12479018`,
  PATH = `tools\w64devkit\w64devkit\bin;S:\LARAGON\bin\rust\.rustup\toolchains\stable-x86_64-pc-windows-gnu\bin;S:\LARAGON\bin\rust\.cargo\bin;…`.
- Gradle task names are `app:cargoBuild` (not `:app:cargoBuild` without project dir quirk); pass properties
  quoted: `.\android\gradlew.bat -p android '-Pcpui.abis=x86_64' 'app:cargoBuild' --console=plain`.
- `cargo-ndk.exe` cannot be invoked directly from PowerShell ("Rust compiler is too old" runner check);
  use Gradle `app:cargoBuild` or direct `cargo build --target x86_64-linux-android` with
  `CC_x86_64_linux_android` + `CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER` = NDK `x86_64-linux-android26-clang.cmd`.
- Stripped `.so` cannot be symbolized; for native crashes rebuild with `--config 'profile.release.strip="none"'`
  (remember to restore `strip = true` in Cargo.toml afterwards).
- Release APK is not debuggable: `run-as` fails, `adb root` unavailable on this image.

### Emulator Testing Notes

- AVD `rustmarket` (API 33 google_apis_playstore x86_64, 1080x2400, 420 dpi) is the old test AVD.
- **AVD `rustmarket36`** = API 36 Google Play x86_64 16 KB page-size image
  (`system-images;android-36;google_apis_playstore_ps16k;x86_64`, installed via sdkmanager), pixel_7
  profile 1080x2400 420 dpi, 2 GB RAM. `getconf PAGE_SIZE` = 16384, `ro.build.version.sdk` = 36.
  Cold boot ~90 s; wait ≥20 s more after `sys.boot_completed=1`. Launch:
  ```powershell
  $env:ANDROID_AVD_HOME='D:\Aplikasi\AndroidSDK\avd'
  Start-Process 'D:\Aplikasi\AndroidSDK\emulator\emulator.exe' -ArgumentList '-avd','rustmarket36','-no-window','-no-snapshot','-no-boot-anim','-gpu','swiftshader_indirect','-dns-server','8.8.8.8','-no-audio' -WindowStyle Hidden -RedirectStandardOutput 'S:\Downloads\cache\opencode\emu36_out.log' -RedirectStandardError 'S:\Downloads\cache\opencode\emu36_err.log'
  ```
  Add `-dns-server 8.8.8.8` (or another public resolver): on the default boot the emulator
  sometimes failed DNS with `No address associated with hostname` / hanging `ping biquote.io`,
  while pinging 8.8.8.8 worked. On this host TEMP/TMP default to a read-only cache directory, so
  adb/emulator temp logs need a writable TEMP override (e.g. `%LOCALAPPDATA%\Temp\opencode-adb`).
  Google Play image is non-rootable; first run asks POST_NOTIFICATIONS ("Allow"), battery
  optimization ("Allow"), and full-screen intent if `NotificationManager.canUseFullScreenIntent()`
  is false. For tests grant `pm grant dev.rustmarket android.permission.POST_NOTIFICATIONS`,
  `appops set dev.rustmarket USE_FULL_SCREEN_INTENT allow`, `cmd deviceidle whitelist +dev.rustmarket`.
  `dumpsys package` for 0.1.4 shows targetSdk=36, versionCode=5, versionName=0.1.4.
  The emulator still vanishes after ~8 min uptime (no crash log); data persists, just restart.
  AAB test: `java -jar %LOCALAPPDATA%\Temp\opencode-adb\bundletool-all-1.18.3.jar build-apks --bundle=dist\rust-market-0.1.4.aab --output=...\rm014.apks --connected-device --overwrite`
  then `install-apks --apks=...`; generated APKs are debug-signed, so uninstall the release-signed
  app first (otherwise `INSTALL_FAILED_UPDATE_INCOMPATIBLE`).
- **Wait ≥ 20 s after `sys.boot_completed=1` before launching the app** (see ANR note below).
- Screenshots are 1080x2400; chat previews are 923x2048 → multiply preview coordinates by **1.170** for
  adb taps. To avoid coordinate mistakes, measure on the full-res PNG with System.Drawing (scan dark
  pixels around a button) or crop the region first.
- Useful UI coordinates (full-res, 1080x2400, top of Market tab): Settings icon (889,218), refresh (782,220),
  theme (999,218), Market tab (290,356), Alerts tab (792,356), "Add pair" (901,476), card X (970,636),
  search field (396,482). Settings drawer: Area line (240,898), Candlestick (790,898), System default (240,1240),
  Custom track (790,1240), Done (540,2276). Add Pair drawer: search (538,1253), Done (540,2295).
  Filtered list (9 matches, "BTC"): row Add centers y = 1504, 1646, 1788, 1928, 2070, 2210, …
  (rows are ~142 px apart in full-res; the 4th row is y≈1928). Catalog add toast/banner:
  "<SYM> added to watchlist"; duplicate shows already-in-watchlist notice.
- Alert delete button on Alerts tab: trash icon at ~(970,592) for first alert card; toast "Alert removed".
- Text input: tap field, `adb shell input text 'BTC'`, `input keyevent 4` closes IME; for price fields
  after IME opens the drawer shifts up (use cropped screenshots).
- Log tags: `RustMarketAlert`, `RustMarketRingtone`; verify MediaPlayer with
  `adb shell dumpsys audio | Select-String 'state:started'`.
- Test audio file: `S:\Downloads\cache\opencode\test_ringtone.wav` (75 s, 8 kHz tones), also on emulator
  `/sdcard/Download/test_ringtone.wav` (picked via DocumentsUI → `custom_ringtone.wav`, durationMs 75000).
- Current emulator state (2027-01-02 after 0.4.1 tests): release-signed 0.4.1 APK installed
  (versionCode 10), timezone `Asia/Bangkok` (+07), custom ringtone `ring.wav` attached
  (`custom_ringtone.wav`, 15000 ms, trim start=5040 ms end=14961 ms), two triggered alerts
  (`BTCUSD Above 46600.00`, `BTCUSD Below 50000.00`) and two history entries (`01-02 15:05`,
  `01-02 15:02`), notification permission, full-screen intent appop and battery whitelist granted,
  `:monitor` running. Test video `fgs-declaration-041.mp4` copied to `S:\LARAGON\tmp\` and
  `store/fgs-declaration-0.4.1.mp4`; screenshots in `_shots041/` (temp) and docs/screenshots.

### Verified on Emulator (0.1.2)

- Market search; add pair drawer (692 symbols, custom free-form add, catalogue add, duplicate notice);
  add/remove pair + persistence; custom card "Custom symbol"/"Chart unavailable"; empty/partial results.
- Detail chart Area/Candles switch (both rendered, crosshair, "+" alert); Settings chart style
  persistence (Candles and back to Area) and detail dialog showing the selected style.
- Settings ringtone: attach via DocumentsUI → copy + metadata; duration/start selects; Preview/Stop;
  logs show seek to 60000 ms and auto-stop; start 15:00 past 75 s track → warning + log fallback to 0.
- Real alert ETHUSD Above 1000 with custom ringtone start 60 s, auto-stop after 15 s, full-screen
  AlertActivity; Alerts tab shows triggered state, deleted successfully, persisted after restart.
- Screen-off alert: added ETHUSD Below 100000, turned screen off (`mWakefulness=Asleep`), trigger fired,
  log `Alert triggered` + `Ringtone: custom custom_ringtone.wav start=60000ms track=75000ms`, screen woke
  (`mWakefulness=Awake`), full-screen AlertActivity rendered (screenshot `v012_screenoff_alert.png`).
- Screenshots: `S:\Downloads\cache\opencode\v012_*.png` (latest: `v012_r3_*.png` for remove/readd/
  alert delete/Area switch/settings).

### Verified on Emulator API 36 / 16 KB pages (0.1.3)

- `adb install -r dist\rust-market-0.1.3.apk` on `rustmarket36` succeeds; launches without native
  crash; UI edge-to-edge with insets respected (`p36_after_battery.png`).
- Predictive back (default `enableOnBackInvokedCallback=true`): back closes Add Pair sheet via
  CPUI `OnBackInvokedCallback`; back on main finishes activity, `onDestroy` kills process, log
  `Process dev.rustmarket (pid ...) has died`, `Scheduling restart of crashed service
  dev.rustmarket/.AlertService`, service restarts as new pid with foreground notification
  (`foregroundId=1001`, `types=0x40000000`, `isForeground=true`). No ANR. **Do NOT set
  `enableOnBackInvokedCallback="false"`**: back key then reached neither the callback nor
  `onBackPressed` (NativeActivity/winit consumed it), so back did nothing on main and in sheets.
- Config changes: font scale 1.15 and `cmd uimode night yes/no` → same ActivityRecord, same pid,
  no recreation/ANR (`configChanges` extended with `locale|layoutDirection|fontScale|fontWeightAdjustment`).
- Detail sheet renders (Area chart, interval tabs, style switch); Settings drawer renders; Alerts
  tab renders. Created BTCUSD Above 40000 alert via UI: Rust UI showed Triggered, AlertService
  logged `Alert triggered: BTCUSD is above 40000.00 (now 49304.65)`, posted `rm_alert` notification
  (`id=2001`, HIGH_PRIORITY, category=alarm, action 1 Stop sound) + heads-up notification with
  "Stop sound". Alert notification left on screen; fresh install from AAB cleared data.
- `bundletool build-apks --connected-device` from `dist\rust-market-0.1.3.aab` succeeded and
  `install-apks` installed after uninstalling release APK; app launched (permission prompt).
  AAB manifest minSdkVersion=26, targetSdkVersion=36; device-spec APK generated by bundletool has
  minSdk=32 (device-optimized, expected).
- No `FATAL EXCEPTION` / `Fatal signal` / `ANR in` / native linker errors in logcat.
- Screenshots: `S:\Downloads\cache\opencode\p36_*.png`.

### Verified on Emulator API 36 / 16 KB pages (0.3.0 — waveform trim slider)

- Rust: `cargo test --lib` 8 tests pass (waveform range/drag/x-ms round trip + old
  `start_sec` migration + config sanitize/atomic). `cargo build --release` clean, no warnings.
- Android: `.\android\gradlew.bat -p android assembleRelease bundleRelease --console=plain`
  BUILD SUCCESSFUL. `dist\rust-market-0.3.0.apk` (12,539,095 bytes, sha256
  `6DFDB403C0EA683485F0BAE6A8F7559F2D3B4144443163A22C610E4B3D722B62`),
  `dist\rust-market-0.3.0.aab` (5,577,716 bytes, sha256
  `E1E1D74B6E085B426D6D88163EAE49E9FBD41CA95BF683F0A0180CFBE42CC755`). `bundletool validate`
  passes; manifest `versionCode=8`, `versionName=0.3.0`, minSdk 26, targetSdk 36; `apksigner verify`
  cert SHA-256 `2d672b460f84afc01d5b851136d4139afd960f0c23ff4042c78bae72ff203b6d`.
- Desktop: `dist\rust-market-0.3.0-windows-x64.exe` (6,038,016 bytes, sha256
  `3A0D6997B69443E786683370A68305994B93B340765340B807F524281C0DC8FB`).
- Installed 0.3.0 APK over 0.2.1 (`versionCode=8`, `versionName=0.3.0`). Old attached 15 s
  `ring.wav` had no waveform: Rust requested backfill, log
  `Waveform backfilled for custom_ringtone.wav (240 buckets)`; Settings showed the waveform canvas
  and Start/Clip/End labels with no Start at selects. Dragged start handle (00:03), end handle
  (00:11), slid window (00:07–00:15); labels updated live. A first build did not persist trim on
  release because the in-memory config already held the new values; fixed save gating
  (`(changed && trim_drag.is_none()) || trim_commit`). Rebuilt, reinstalled, dragged 00:03–00:11,
  force-stopped and relaunched: Settings restored Start 00:03 / Clip 00:07 / End 00:11; Preview
  logged `start=3424ms end=11232ms clip=7808ms`.
- Attached a new 6 s amplitude-burst WAV (`music.wav`, 240 waveform buckets) via DocumentsUI:
  trim reset to 00:00–00:06 and the waveform painted 9 visible bursts. Preview after trimming to
  `start=1366ms end=4472ms clip=3106ms track=6000ms`: `dumpsys audio` showed the `MediaPlayer`
  still `state:started` at 6 s (past the 3.1 s clip, so the clip loop works),
  `usage=USAGE_ALARM content=CONTENT_TYPE_SONIFICATION mutedState:none`; Stop removed the player.
  Repeated under DND Priority (`mInterruptionFilter=2`): same `USAGE_ALARM` / `mutedState:none`;
  DND restored to off (`mInterruptionFilter=1`). No `FATAL EXCEPTION`/`ANR in` in logcat.
- Screenshots: `%LOCALAPPDATA%\Temp\opencode-adb\{settings1..5,persist,music_attached,music_trimmed}.png`;
  `docs/screenshots/settings.png` updated to the trimmed waveform capture (`music_trimmed.png`).

### Verified on Emulator API 36 / 16 KB pages (0.4.1 — local time, Activity fix, desktop tray/Telegram)

- Rust: `cargo test --offline --lib` 19/19 pass, including
  `history::tests::timestamp_formats_in_local_timezone`; `cargo check --offline --all-targets`
  exit 0; `cargo build --release --offline` exit 0. Android Gradle build
  `.\android\gradlew.bat -p android assembleRelease bundleRelease --console=plain` BUILD SUCCESSFUL
  (1m 32s, log `S:\LARAGON\tmp\gradle-041b.log`), no Rust warnings.
  Outputs: `dist\rust-market-0.4.1.apk` (13,165,963 bytes, sha256
  `2BE2B5D6621935B6F1505739F4906BC574F3D374CD27B2B569B98A383BAFD510`),
  `dist\rust-market-0.4.1.aab` (5,818,565 bytes, sha256
  `33D0C794C5A96C63BD0AE69676A1F623D119AF3E5FDC1398B69EDD6FAB50FB7B`), and
  `dist\rust-market-0.4.1-windows-x64.exe` (6,435,840 bytes, sha256
  `9528B3BB802114256639FDB6726FF90D358CB154D869B3F3440C73F52DAB62B7`).
- Validation: `bundletool-all-1.18.3.jar validate` exit 0 on 0.4.1 AAB; manifest versionCode 10,
  versionName 0.4.1; `Config` shows `uncompressNativeLibraries.alignment = PAGE_ALIGNMENT_16K`;
  `aapt2 dump badging` package `dev.rustmarket`, minSdk 26, targetSdk 36, native-code
  `arm64-v8a` + `x86_64`; `apksigner verify` cert SHA-256
  `2d672b460f84afc01d5b851136d4139afd960f0c23ff4042c78bae72ff203b6d`; `zipalign -c -P 16 -v 4`
  successful; `llvm-readelf -lW` LOAD segments aligned `0x4000` on both ABIs.
- Emulator (0.4.1 release APK installed over 0.4.0):
  - Local-timezone history: alert triggered at `15:02:59` local (+07) displayed `01-02 15:02`
    in Alert history (previously UTC `08:02`); second alert `15:05:23` -> `01-02 15:05`.
  - Activity recreation: force-stop + launch renders normally; BACK on the main screen finishes
    `MainActivity` (launcher resumes) while the UI process and `:monitor` stay alive; `am start
    -n dev.rustmarket/.MainActivity` creates a new task (Task 30) and a second Activity in the
    same pid, renders the UI, and Alerts tab / theme toggle / Settings / charts respond. Logcat
    `Creating: Activity` twice, no `EventLoop can't be recreated`, no FATAL/ANR. (Setting
    `always_finish_activities=1` + HOME did not destroy the Activity on this image, value reset to 0.)
  - Screen-off alert + FGS recording: created `BTCUSD Below 50000.00`, HOME, KEYCODE_POWER off,
    ~20 s later `Alert triggered: BTCUSD is below 50000.00 (now 46867.28)` + `Ringtone: custom
    custom_ringtone.wav start=5040ms end=14961ms clip=9921ms track=15000ms`; `dumpsys power`
    `mWakefulness=Awake`, focus `dev.rustmarket/.AlertActivity`; screenshot
    `_shots041/after-screenoff.png` shows full-screen alert. Video recorded with `screenrecord`
    at 1080x2400, 31.5 s, H.264 (`S:\LARAGON\tmp\fgs-declaration-041.mp4`, 2,777,392 bytes,
    sha256 `83196290325D33797210AB70AE6189D54666FD6172A936876DDD6BAA77B03621`).
  - Notification shade showed `BTCUSD price alert` / `BTCUSD is below 50000.00 (now 46867.28)`
    with Stop sound / Snooze 15m / Dismiss, plus ongoing `Rust Market is running` /
    `Monitoring 2 alerts · ...`; Dismiss logged `Alert dismissed: 2|...` and returned to the UI.
  - Fresh 0.4.1 screenshots in `docs/screenshots/` (market, add-pair, chart-area,
    chart-candles, settings with waveform, alerts with local-time history, alert-notification,
    alert-screen-off).
- Desktop 0.4.1 exe smoke (isolated `APPDATA`, helper `S:\LARAGON\tmp\winprobe.ps1`): window
  `RustMarket` visible; `WM_CLOSE` hid the window (`IsWindowVisible=False`) while the process
  stayed alive; tray window `tray_icon_app` message 6002 (`WM_USER_TRAYICON`) with lparam `0x0202`
  reopened the window; tray `WM_COMMAND` wparam 1003 exited the process; temp APPDATA got
  `rust-market\config.json` and `symbols.json`. (Desktop Telegram delivery and hidden-tick alert
  evaluation code-verified; no live Telegram credentials on the bench.)
- Docs refreshed: README, privacy policy, landing page, `store/listing.md` and both memory files
  updated for 0.4.1.

### Verified on Emulator API 36 / 16 KB pages (0.4.0 — full roadmap release)

- Rust: `cargo test --lib --offline` 19/19 pass (config/backup/sanitize, atomic writes, waveform,
  percent/alert key/hit logic, history helpers). `cargo build --release` clean, zero warnings
  (`AUDIO_FILTER` desktop-gated); desktop smoke: launched
  `dist\rust-market-0.4.0-windows-x64.exe` with temp APPDATA, window `RustMarket` responsive
  (63.4 MB), wrote `rust-market\config.json` (487 bytes) and `symbols.json` (91,417 bytes), closed
  cleanly.
- Android: `.\android\gradlew.bat -p android assembleRelease bundleRelease --console=plain`
  BUILD SUCCESSFUL (final build 14:07, 0 warnings in cargo; Javac deprecation note only).
  `dist\rust-market-0.4.0.apk` (13,029,355 bytes, sha256
  `5F994F8674400E9AA53A149DCCA02B7263A68ADE73F2DEB6FBD49F1D0F399A40`),
  `dist\rust-market-0.4.0.aab` (5,749,153 bytes, sha256
  `42DBAE1F15EC1CAB3E1844B1BB037A15F5B3028B747FFD545456A5B5E74E090B`) and
  `dist\rust-market-0.4.0-windows-x64.exe` (6,287,360 bytes, sha256
  `A570592FF3338668BF5A21A0815FF566AA11BD8E06F1A6CDC58809F89C0B1948`). `bundletool validate`
  exit 0 (arm64-v8a + x86_64, widget resources present); `apksigner verify` cert SHA-256
  `2d672b460f84afc01d5b851136d4139afd960f0c23ff4042c78bae72ff203b6d`. Installed package reports
  versionCode=9, versionName=0.4.0, minSdk 26, targetSdk 36 on API 36 / PAGE_SIZE 16384.
- Emulator checks (release APK, installed over 0.3.0):
  - Alert notification English `BTCUSD percent alert` / `BTCUSD is above 1.00% (now 46925.61)`
    with Stop sound / Snooze 15m / Dismiss actions; history entry `BTCUSD Above 1.00%` /
    `Triggered 46925.61`; full-screen alert layout; custom ringtone trim 1366..6000 ms logged and
    `dumpsys audio` confirmed `usage=USAGE_ALARM`.
  - Indonesian switch applies immediately to Settings, Alerts, notifications/actions (`Stop suara`,
    `Tunda 15 mnt`, `Abaikan`), status title `Rust Market berjalan`, widget strings; English switch
    restores the same.
  - Telegram test error path: `Unauthorized` shown in UI (and token redacted from logs).
  - Backup export produced envelope (format/version/config), import of a custom backup restored
    Bahasa, chart style/indicators, vibration, volume escalation, ringtone trim and alerts, and
    the monitor reloaded config.
  - Detail chart: MA20/MA50 overlays + RSI(14) panel, all six intervals, zoom buttons/pinch, pan
    mode drag, previous/next chevrons, crosshair and alert-from-chart.
  - Preview/Stop rings via `USAGE_ALARM`; adaptive polling measured ~16.2 s between live quotes
    (15 s target + dumpsys overhead).
  - Widgets: 2x1 `BTCUSD 46902.56 -4.89%` and 4x2 four-pair rows rendered on Pixel Launcher;
    manual refresh updated snapshots and `AppWidgetServiceImpl` logged update broadcasts for ids
    2 and 3; picker labels `Watchlist (2×1)` / `Watchlist (4×2)`.
  - No `FATAL EXCEPTION` / `ANR in` in logcat.
- Snooze fix after initial 0.4.0 build: expired snoozes remove both `snoozed` and `triggered` so a
  still-hit repeat alert re-arms; `ACTION_SNOOZE` clears `triggered` immediately; once alerts skip
  permanently after `fired_once`. Final APK/AAB rebuilt and reinstalled; percent alert triggered
  and actions re-verified.
- Fresh-state check after `pm clear`: `:monitor` foreground notification `Rust Market is running`
  / `Active · no alerts set`; default watchlist restored. Screenshots/evidence in
  `%LOCALAPPDATA%\Temp\opencode-adb\s040-*.png`; final build log
  `%LOCALAPPDATA%\Temp\opencode-build\gradle-040-final.log`.
- Minor known quirk fixed in 0.4.1: alert-history timestamps now render in the device's local
  timezone via chrono instead of UTC.

### Verified on Emulator API 36 / 16 KB pages (0.2.1 — DND alarm stream)

- Root cause reproduced on 0.2.0: under DND Priority (`cmd notification set_dnd priority`,
  `mInterruptionFilter=2`, policy allows ALARMS), preview playback showed
  `usage=USAGE_NOTIFICATION_RINGTONE ... mutedState:opPlayAudio`; with DND off the same player
  showed `mutedState:none`.
- `AlertService.ringtoneAttributes()` changed to `USAGE_ALARM` +
  `CONTENT_TYPE_SONIFICATION`; version bumped to 0.2.1 (versionCode 7).
- Release build: `.\android\gradlew.bat -p android assembleRelease bundleRelease --console=plain`
  BUILD SUCCESSFUL; `dist\rust-market-0.2.1.apk` (12,494,631 bytes, sha256
  `94651AD1CFCCC59D67471EFE09BB713865F009A71035B32040B83EC213D4EBDE`),
  `dist\rust-market-0.2.1.aab` (5,560,499 bytes, sha256
  `0123997207B7C931B00B6FF9CE8FDE1B6BFC2BD23533AC71DDAEADAA3CBACD4E`). `bundletool validate`
  passed; `apksigner verify` cert SHA-256 `2d672b460f84afc01d5b851136d4139afd960f0c23ff4042c78bae72ff203b6d`.
- Desktop: `cargo test --lib` 3 tests pass; `cargo build --release` -> 6,008,320 bytes;
  `dist\rust-market-0.2.1-windows-x64.exe` sha256
  `DECFA6E1D26E5B90964EC5639AD2319200BD603B4ACAF7BBED54F6172755DEA8`; launched on Windows
  (window `RustMarket`, responding, ~64.7 MB working set) then closed.
- Installed 0.2.1 APK over 0.2.0 (`versionCode=7`, `versionName=0.2.1`, `targetSdk=36`), granted
  POST_NOTIFICATIONS, USE_FULL_SCREEN_INTENT appop, battery whitelist. DND Priority enabled.
  - Default ringtone preview: log `Ringtone: default`; `dumpsys audio` showed `MediaPlayer ...
    state:started`, `usage=USAGE_ALARM content=CONTENT_TYPE_SONIFICATION ... mutedState:none`.
  - Custom track: pushed generated 15 s 440 Hz WAV to `/sdcard/Download/ring.wav`, picked through
    DocumentsUI in Settings; UI showed `ring.wav · Length 00:15`. Preview under DND Priority logged
    `Ringtone: custom custom_ringtone.wav start=0ms track=15000ms`; `dumpsys audio` showed
    `usage=USAGE_ALARM ... mutedState:none` (`sampleRate=8000`). After 16 s the player was still
    `state:started` (looping past 15 s); tapping Stop ended playback. DND off preview also showed
    `usage=USAGE_ALARM ... mutedState:none`. Crash buffer empty (`FATAL`/`Fatal signal` none).
  - DND was restored to off after testing. `cmd notification set_dnd` with no argument errors
    ("Argument expected"); use `off`/`priority`.
- Limit: alarm volume must be nonzero and DND must allow alarms; Total Silence blocks alarms.
  Under DND the visual full-screen/heads-up presentation can still be suppressed by system policy.

### Verified on Emulator API 36 / 16 KB pages (0.2.0 — confirmation dialog + anti-crash)

- Rust: `cargo test --lib` passes 3 tests (atomic replace, alert sanitize/cap, watchlist
  sanitize/cap). `cargo build --release` builds `target\release\rust-market.exe` (6,008,320 bytes;
  imports only system DLLs); `dist\rust-market-0.2.0-windows-x64.exe` sha256
  `DB9AEB8113E45D0DDA070C7DCEF9AECC549295048B3DD9B2A436FA132D56A395`.
- Desktop smoke: launched 0.2.0 exe on Windows, window `RustMarket` responsive, ~65 MB working set,
  fetched symbols; with malformed `config.json` and malformed `symbols.json` the app still launched
  responsive and rewrote a fresh symbols cache with no `.tmp` leftovers (original files restored).
- Android: `.\android\gradlew.bat -p android assembleRelease bundleRelease --console=plain` BUILD
  SUCCESSFUL; outputs copied to `dist\rust-market-0.2.0.apk` (12,494,631 bytes, sha256
  `F6F3D85004D2DB89A1C632B431DBE95CA875F7ACB8BE7A3D280DF044FCB18917`) and
  `dist\rust-market-0.2.0.aab` (5,560,474 bytes, sha256
  `8D2F6025FE5F0B8979F877548BFF442DF092DFFD6894BF36B54669C8CBEF322F`). `bundletool validate`
  passes; `Config` has `PAGE_ALIGNMENT_16K` and `lib/arm64-v8a` + `lib/x86_64`. `apksigner verify`
  shows upload certificate DN and SHA-256 matching the Play listing.
- Installed `dist\rust-market-0.2.0.apk` over 0.1.4 (`versionCode=6`, `versionName=0.2.0`,
  targetSdk 36); started UI and foreground `:monitor`; default watchlist BTCUSD/XAUUSD/USTEC/... and
  2 alerts loaded.
- Pair-remove dialog: tapping card X opened CPUI alert dialog `Remove pair?` with description
  `Remove BTCUSD · Bitcoin from your watchlist? Existing price alerts for this pair are kept.` and
  Cancel / Remove buttons. Cancel kept BTCUSD. Tapping X then Remove deleted BTCUSD, toast
  `BTCUSD removed from watchlist`, Alerts tab still showed 2. Pressing Back closed the UI process,
  `:monitor` stayed foreground (notification 1001); relaunching showed BTCUSD still gone (persisted)
  and Alerts still 2. No FATAL / ANR / native linker errors in logcat.
- Screenshots: `%LOCALAPPDATA%\Temp\opencode-adb\v02_market.png`, `v02_dialog.png`,
  `v02_cancel.png`, `v02_removed.png`, `v02_persist.png`.

### Verified on Emulator API 36 / 16 KB pages (0.1.4 — swipe/background fix)

- Install: uninstalled AAB-generated 0.1.3 build, installed `dist\rust-market-0.1.4.apk` (release
  signed, versionCode 5/0.1.4); `ps -A` shows two processes: `dev.rustmarket` (UI) and
  `dev.rustmarket:monitor` (service). Foreground `AlertService` in `:monitor`, notification id 1001,
  types=0x40000000.
- Swipe away from Recents: opened app -> Recents (KEYCODE_APP_SWITCH 187) -> swiped card up.
  `Task removed; monitor stays in foreground` logged from `:monitor`; UI process died
  (`Process dev.rustmarket (pid ...) has died`), `:monitor` pid unchanged, foreground notification
  1001 stayed listed. This is the reported 0.1.3 regression fixed.
- Background alert after swipe: created BTCUSD Below 47173.33 via UI (price then ~47145), swiped
  task away immediately; 10 s later `:monitor` logged `Alert triggered: BTCUSD is below 47173.33
  (now 47145.36)` and `Ringtone: default`, posted notification id 2002 (`rm_alert`, HIGH_PRIORITY,
  category=alarm, Stop sound action) with UI process absent. Notification shade showed both
  `BTCUSD price alert` and `Rust Market is running` ("Monitoring 2 alerts · BTCUSD 47145.36").
  Tapping `Stop sound` did not kill `:monitor`, service stayed foreground, notifications remained.
- BootReceiver in `:monitor`: after emulator reboot with network available, only
  `dev.rustmarket:monitor` started (no UI process), foreground service/notification 1001 posted,
  and pending alert fired automatically (`Alert triggered: BTCUSD is above 1.00 (now 47188.75)`).
- Back-to-exit preserved: launch app -> back on main -> UI process dies, `:monitor` pid unchanged,
  foreground and alert notifications remain, no ANR/crash log.
- `bundletool validate` passes on `dist\rust-market-0.1.4.aab`; AAB contains
  `lib/arm64-v8a/librust_market.so` and `lib/x86_64/librust_market.so`.
- No `FATAL EXCEPTION` / `Fatal signal` / `ANR in` / native linker errors during the run.

### Known Issue (fixed in 0.4.1): ANR on Activity recreation / Destroy (pre-existing CPUI 0.4.3 + winit 0.30.13 limitation)

- **Resolved in 0.4.1** with vendored patched crates (`vendor/winit`, `vendor/cpui`,
  `[patch.crates-io]`):
  - `vendor/winit/src/platform_impl/android/mod.rs`: `MainEvent::Destroy` now calls
    `self.window_target.exit()` so `android_main` returns and `android-activity` can finish
    teardown.
  - `vendor/winit/src/event_loop.rs`: the `EVENT_LOOP_CREATED` one-event-loop-per-process guard is
    cfg'd off for `android_platform` (each new Activity in the same process creates a fresh
    event loop); `AtomicBool` import cfg-gated to keep desktop builds warning-free.
  - `vendor/cpui` + `src/android.rs`: `AndroidApp` stored in `Mutex<Option<AndroidApp>>` and
    replaced on each `android_main` (previously `OnceLock` kept the stale first Activity).
  - `MainActivity.onDestroy()` process-kill workaround removed; BACK finishes the Activity
    cleanly while the `:monitor` process keeps running, and relaunch works in the same process.
    Verified on emulator 0.4.1 (see above). Original analysis retained below.
- Symptom: "RustMarket isn't responding" (ANR, main thread blocked in
  `NativeActivity.onDestroy → unloadNativeCode → ~NativeCode` inside `libapp.so`).
- Root cause: `android-activity` 0.6.2 `notify_destroyed()` waits for the Rust thread to set
  `thread_state = Stopped` (i.e. `android_main` must return). Winit 0.30.13 Android backend handles
  `MainEvent::Destroy` with only a `warn!("TODO: forward onDestroy…")` and never exits the event loop;
  CPUI `Runner` never sees Destroy. So when the Activity is destroyed/recreated, teardown deadlocks on
  the Java main thread. CPUI also keeps the Activity in a `OnceLock` (`platform/android.rs::set_app`)
  and the app has background fetch threads, so Activity recreation is not supported by the stack at all.
- Trigger observed: app launched ~2 s after cold boot while the system applied overlays
  (`Config changes=80000000` = CONFIG_ASSETS_PATHS) → `wm_relaunch_resume_activity` → old activity
  destroyed → deadlock. `android:configChanges` in the manifest covers orientation/screenSize/
  screenLayout/smallestScreenSize/keyboard/keyboardHidden/uiMode/density, but assetsPaths and
  fontScale/fontWeightAdjustment/locale etc. are not covered (assetsPaths is not a public manifest flag).
- Mitigations added in 0.1.3:
  - `android:configChanges` extended with `locale|layoutDirection|fontScale|fontWeightAdjustment`
    (font scale 1.15 and dark mode changes verified: same ActivityRecord/pid, no ANR).
  - `MainActivity.onDestroy()` calls `android.os.Process.killProcess(android.os.Process.myPid())`
    before `super.onDestroy()`, so the native teardown deadlock cannot block the main thread.
    In 0.1.3 this killed the shared process including `AlertService` (the swipe-away regression:
    notification disappeared). In 0.1.4 `AlertService` and `BootReceiver` are declared in the
    separate `dev.rustmarket:monitor` process (`android:process=":monitor"`,
    `android:stopWithTask="false"`), so `onDestroy` kills only the UI process; the monitor, its
    polling thread and its notification keep running without a restart.
  - `AlertActivity` lives in the UI process while the ringtone plays in `:monitor`;
    `AlertService.requestStopRinging(context)` now sends the `ACTION_STOP_RING` intent through
    `startService` instead of touching the local static `MediaPlayer`, so Dismiss/Open stop sound
    cross-process correctly. `onStartCommand` guards FGS startup with a `RuntimeException` catch
    and returns `START_NOT_STICKY` if an orphan stop-ring arrives when not running; `runLoop`
    catches transient `RuntimeException`s and continues; `updateStatus` guards `nm.notify`.
  - Predictive back left enabled (default for targetSdk 36). Back closes CPUI drawers via
    `OnBackInvokedCallback`; on main screen system finishes the activity. Earlier idea of setting
    `enableOnBackInvokedCallback="false"` was wrong: back events were swallowed (neither callback
    nor `onBackPressed` ran) and back did nothing. Removed in final 0.1.3 build.
  - Still launch the app ≥20 s after cold boot on the emulator (asset-path config change right
    after boot is not a public manifest flag; activity recreation there could still be abrupt).
  - A complete fix still needs upstream winit/CPUI changes (exit event loop on Destroy, replace
    stale AndroidApp, stop background threads).
- Not caused by app features; desktop build unaffected.
- Background polling in `AlertService.runLoop` uses `HttpURLConnection` to biquote `/api/latest`
  and `config.json` written by Rust; alert keys `SYMBOL|Condition|price` in SharedPreferences
  `rm_service`/`triggered` prevent retrigger until price crosses back or alert is removed.

### Possible Next Steps

- Publish on Google Play: requires user Play Console account ($25 + identity verification), public
  contact email, unlisted upload of `store/fgs-declaration-0.4.1.mp4` with link pasted into the
  FGS declaration, and for new personal accounts 12 testers opted in for 14 days before
  production. After production access, upload `dist\rust-market-0.4.1.aab`.
- Verify desktop automatic Telegram delivery against a real bot token, and verify hidden-tick
  alert triggering end-to-end on Windows (code paths unit/smoke checked only without credentials).
- Verify 0.4.1 on a physical Android device (emulator only so far).
- Desktop runtime UI verification (file dialog import + log output; preview is Android-only).
- Optional: expand ringtone start options (currently 00:00–15:55), larger catalogue windows.
