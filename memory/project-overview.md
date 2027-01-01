---
name: rust-market-project-overview
description: Overview of the rust-market Android price alert application project (features, architecture, build, emulator test notes)
metadata:
  type: project
---

## Project Goal

Android (.apk, `dev.rustmarket`) + desktop price-alert app written in Rust with the CPUI 0.4.3 UI
framework. Quotes from https://biquote.io/ (no API key). Features: live quotes & 1H sparklines,
price alerts (vibrate, screen-on, full-screen alert, optional sound), alert history, pair search,
custom watchlist, custom alert ringtone (file, duration, start offset), chart style (area/candles).
Telegram integration is **not** implemented (only listed as an old "next step").

## Current Version & Deliverables

- Version 0.1.2 (versionCode 3). Latest verified APK: `dist\rust-market-0.1.2.apk` (~12.4 MB,
  arm64-v8a + x86_64). Earlier: `dist\rust-market-0.1.0.apk`, `0.1.1.apk`.
- GitHub: public repo <https://github.com/ardistory/rust-market> (branch `main`),
  release <https://github.com/ardistory/rust-market/releases/tag/v0.1.2> with asset
  `rust-market-0.1.2.apk` (12,429,215 bytes). APKs are gitignored and published only as Release
  assets. Auth for pushes/API: token from `~/.config/opencode/opencode.jsonc` (`mcp.github.headers`),
  passed ephemerally via `GIT_CONFIG_*` env vars (never stored in remote/config).
- Release build: `.\android\gradlew.bat -p android assembleRelease --console=plain`
  (signs with `android/keystore.properties` if present). `cpui.abis` defaults to `arm64-v8a`;
  add `x86_64` (e.g. in `android/gradle.properties` or `-Pcpui.abis=arm64-v8a,x86_64`) for the emulator.
- Desktop build: `cargo build --release` (builds, but desktop runtime has not been UI-tested on this machine).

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
  Custom track); audio card with track name + length + "Change audio file"; Ring duration select
  (5,10,15,20,30,45,60,90,120,180,300 s; default 45); Start at → minutes 00..=15 + seconds 00..=55
  step 5 (default 0:00); warning when start >= track length; Preview / Stop (Android only); Done.
- **Custom ringtone pipeline**:
  - Java `RingtoneBridge.pickAudio(activity)` opens DocumentsUI (`audio/*`), copies chosen file to
    `files/rust-market/custom_ringtone.<ext>`, writes `ringtone.json`
    `{"file":"custom_ringtone.<ext>","name":"...","durationMs":...}` (MediaMetadataRetriever).
  - Rust polls `ringtone.json` every 700 ms; desktop `config::import_ringtone` writes same format
    (durationMs 0) using cpui `FileDialog`.
  - `config.json` `ringtone: {use_custom, start_sec, duration_sec}`.
  - `AlertService` rebuilds `RingtoneConfig` on each trigger/preview: custom `MediaPlayer`
    (non-looping) → `prepare()`, `seekTo(loopStart)`, loops back on completion, auto-stops after
    `duration_sec` via `STOP_RING`; falls back to default ringtone if disabled/unattached/failed;
    if `start >= trackMs - 250` falls back to 0 with a log warning. `ACTION_PREVIEW` handled after
    `startForeground`; `ACTION_STOP_RING` returns before `startForeground`.
  - Alert `decimals` passed from Rust (`item.optInt("decimals", default)`, clamped 0..8) so custom
    symbols format prices correctly in alerts/notifications.
- **JNI bridge** (`src/android.rs`): `cpui::AndroidApp` stored in `OnceLock`; `JavaVM::from_raw(app.vm_as_ptr())`,
  `attach_current_thread`, `with_local_frame(8, …)`, `JObject::from_raw(env, app.activity_as_ptr())`,
  `env.call_static_method(jni_str!("dev/rustmarket/RingtoneBridge"), jni_str!("pickAudio"|"preview"|"stop"),
  jni_sig!("(Landroid/app/Activity;)V"), &[JValue::Object(activity)])`.

## Architecture / Files

```
rust-market/
├── Cargo.toml              # cpui 0.4.3, serde, serde_json, ureq 3.6, rustls, tokio, tokio-tungstenite, jni 0.22
├── src/
│   ├── main.rs             # desktop entry
│   ├── lib.rs              # modules; android_main(): set_data_dir → android::init(app) → cpui::run(...)
│   ├── app.rs              # AppState, all CPUI UI/state (watchlist, search, drawers, alerts, chart style, ringtone UI, fetch threads)
│   ├── alert.rs            # Alert, Condition (Above/Below)
│   ├── biquote.rs          # BiquoteClient (latest, ohlc, symbols), cache
│   ├── chart.rs            # price_chart (area/candles), hit-test helpers
│   ├── config.rs           # Config, ChartStyle, RingtoneSettings, RingtoneMeta, normalize_symbol, import_ringtone
│   └── android.rs          # JNI calls to dev.rustmarket.RingtoneBridge (Android only)
├── android/app/src/main/
│   ├── AndroidManifest.xml # MainActivity (NativeActivity subclass, configChanges list), AlertActivity, AlertService, BootReceiver
│   └── java/dev/rustmarket/
│       ├── MainActivity.java     # onActivityResult → RingtoneBridge
│       ├── RingtoneBridge.java   # pickAudio/import + preview/stop static JNI targets
│       └── AlertService.java     # foreground service, alert/preview ringtone, timeout, alert decimals
├── memory/                 # this file + build-toolchain-fixes.md
├── dist/                   # release APKs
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

- AVD `rustmarket` (1080x2400, 420 dpi, userdebug google_apis image, API 35/36). Launch:
  ```powershell
  $env:ANDROID_AVD_HOME='D:\Aplikasi\AndroidSDK\avd'
  Start-Process 'D:\Aplikasi\AndroidSDK\emulator\emulator.exe' -ArgumentList '-avd','rustmarket','-no-window','-no-snapshot','-no-boot-anim','-gpu','swiftshader_indirect' -WindowStyle Hidden -RedirectStandardOutput 'S:\Downloads\cache\opencode\emu_out.log' -RedirectStandardError 'S:\Downloads\cache\opencode\emu_err.log'
  ```
  adb at `D:\Aplikasi\AndroidSDK\platform-tools\adb.exe`, device `emulator-5554`. Cold boot ~30–50 s.
  The emulator process occasionally vanishes after ~5–6 min uptime with no crash log; data persists, just restart.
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
- Current emulator persisted state (2027-01-01 after tests): watchlist 8 items
  [XAUUSD, USTEC, USOIL, EURUSD, GBPUSD, ETH, ETHUSD, BTCUSD] (BTC removed then re-added, BTCTHB test
  removed), chart_style Area, ringtone `{use_custom:true, start_sec:60, duration_sec:15}` with
  `custom_ringtone.wav`, alerts: 1 (ETHUSD Below 100000, triggered; the Above 1000 alert was deleted).
  Triggered-alert state lives in Java SharedPreferences `KEY_TRIGGERED` (`SYMBOL|Above|price`) so a
  triggered alert does not retrigger until price crosses back; use new values to test.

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

### Known Issue: ANR on Activity recreation / Destroy (pre-existing CPUI 0.4.3 + winit 0.30.13 limitation)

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
- Mitigation used: don't launch the app within the first ~20 s after emulator cold boot (overlays settle);
  normal launches are unaffected. A real fix would require patching winit (exit event loop on Destroy)
  and CPUI (replace stale AndroidApp, stop background threads) — out of scope for 0.1.2.
- Not caused by app features; desktop build unaffected.

### Possible Next Steps

- Patch/fork winit Android event loop + CPUI `APP` handling so activity recreation/finish is safe.
- Desktop runtime UI verification (file dialog import + log output; preview is Android-only).
- Optional: expand ringtone start options (currently 00:00–15:55), larger catalogue windows.
- Telegram bot integration (never implemented; old roadmap item).
