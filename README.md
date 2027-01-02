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

- `rust-market-0.3.0.apk` - signed release build, version 0.3.0 (versionCode 8)
- `rust-market-0.3.0-windows-x64.exe` - desktop release build for Windows (x64)
- Android APK includes `arm64-v8a` and `x86_64` native libraries
- Minimum Android 8.0 (API 26), target Android 16 (API 36), 16 KB page size compatible
- Package: `dev.rustmarket`

Install the APK on a device (`adb install rust-market-0.2.1.apk` or copy it to the phone and open
it). The APK is signed with a self-generated release key, so allow installation from unknown
sources if Android asks. Run the desktop executable directly on Windows 10/11 x64 (no installer).
The repo itself does not contain binaries; they are attached to Releases.

## Google Play

Version 0.3.0 is the current Play-target build: target SDK 36, 16 KB native page alignment,
predictive back, background monitor isolated in its own process, hardened against crashes and
corrupt state, alert audio routed to the Android alarm stream so alerts stay audible in
Do Not Disturb when alarms are allowed, and an Instagram-style waveform trimmer for the custom
alert ringtone. The store graphics and privacy policy live in this
repository. See
[`store/listing.md`](store/listing.md) for the listing text, declaration answers and Play Console
checklist. Publishing on Google Play requires the account owner's Play Console account.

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
  card. Quotes refresh every 15 seconds; sparkline history refreshes every 5 minutes.

### Charts & alerts

- Tap a card to open the **detail sheet**: day high/low, bid/ask, 15m / 1H / 4H / 1D intervals,
  crosshair readout, and a **chart style switch** between **Area line** and **Candlestick**.
- The chart style can also be changed in Settings; the choice is saved.
- Create **price alerts** from a card, from the detail sheet (including a chosen price from the
  chart), or from the Alerts tab. Alerts are `Above` or `Below` a target price, are stored locally,
  and show a `Triggered` state until the price crosses back.
- Alerts fire on every refreshed quote (15-second polling). On Android, a triggered alert:
  - posts a notification with a **Stop sound** action,
  - wakes the screen and shows a **full-screen alert** over the lock screen (`OPEN RUST MARKET` /
    `DISMISS`),
  - vibrates and plays the alert ringtone on the Android alarm stream (audible in Do Not Disturb
    when the DND policy allows alarms),
  - keeps running in a dedicated `:monitor` process: swiping the app away from Recents or
    closing the UI does not stop the foreground monitor or remove its status notification,
  - is restored after reboot (`BootReceiver`, also in `:monitor`) and restarts with `START_STICKY`.
- Alert prices are formatted with each symbol's decimals (built-in pairs, catalogue digits, or a
  sensible default for custom symbols).

### Custom alert ringtone

Open **Settings** (sliders icon in the header) to configure:

- **Chart style**: Area line or Candlestick.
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
- The trim is saved when the handle is released. Attaching a new audio file resets the trim to the
  whole track. Configs from 0.2.1 with `start_sec` migrate to a trim starting at that second and
  running to the end of the track. Tracks without decodable audio (e.g. MIDI) still play with the
  full-track clip shown as a flat baseline.
- If no file is attached, custom sound is disabled, or playback fails, the app falls back to the
  system default ringtone.

### Do Not Disturb & alarm audio (0.2.1)

- All alert and preview playback uses Android's alarm usage (`USAGE_ALARM` / `STREAM_ALARM`) for
  both the system default ringtone and a custom track. In Do Not Disturb this keeps the sound
  playing when the DND policy allows alarms (Priority / "Alarms only"), instead of being muted as a
  notification or ringtone stream.
- Alarm volume must be above zero, and the DND policy must allow alarms. Total Silence blocks
  alarm audio as well. DND can still suppress the full-screen and heads-up alert UI; 0.2.1 changes
  the audio routing only.

### Other

- Light/dark theme toggle, manual refresh, local persistence of watchlist, alerts, chart style and
  ringtone settings.
- Predictive back navigation: back closes open drawers/sheets; back on the main screen exits to
  the launcher while the alert monitor keeps running in the background.
- Desktop build shares the UI and uses a native file dialog to attach a ringtone file; audio
  preview/playback is implemented on Android only.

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
| `GET /api/{symbol}/ohlc?interval=…&limit=…` | Sparklines (`1h`, 48 bars) and detail charts (`15m`/`1h`/`4h`/`1d`, 96 bars) |
| `GET /api/symbols?quotedWithinDays=7` | Symbol catalogue for the Add pair drawer (cached for 24 hours) |

The SignalR WebSocket hub is not used; alerts are evaluated against the 15-second quote refresh.
See `memory/project-overview.md` for more detailed architecture and testing notes.

## Data files

Everything is stored in the app's private data directory under `rust-market/`:

- **Android**: `/data/data/dev.rustmarket/files/rust-market/`
- **Desktop**: `%APPDATA%\rust-market\` (or `./rust-market/` when `APPDATA` is not set)

| File | Purpose |
| --- | --- |
| `config.json` | Watchlist, alerts, chart style, ringtone settings |
| `symbols.json` | Cached symbol catalogue (24-hour TTL) |
| `ringtone.json` | Metadata of the attached custom ringtone: `{"file","name","durationMs","waveform","attachedAt"}` |
| `custom_ringtone.<ext>` | Copy of the attached audio file |

Example `config.json`:

```json
{
  "alerts": [
    {
      "symbol": "ETHUSD",
      "price": 3000.0,
      "condition": "Above",
      "triggered": false,
      "decimals": 2
    }
  ],
  "telegram_enabled": false,
  "telegram_token": null,
  "telegram_chat_id": null,
  "watchlist": ["BTCUSD", "XAUUSD", "USTEC", "USOIL", "EURUSD", "GBPUSD"],
  "chart_style": "Area",
  "ringtone": {
    "use_custom": true,
    "start_sec": 60,
    "duration_sec": 15,
    "trim_start_ms": 60000,
    "trim_end_ms": 75000
  }
}
```

`chart_style` is `"Area"` or `"Candles"`. `telegram_*` fields are placeholders from early planning
and are not used yet.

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

The 0.3.0 desktop build is published as `rust-market-0.3.0-windows-x64.exe` on the Releases page.
It uses `%APPDATA%\rust-market\` for config, symbol cache and ringtone files; no installer is
required.

## Project layout

```
├── src/
│   ├── app.rs          # App state and all CPUI screens/drawers
│   ├── alert.rs        # Alert condition helpers
│   ├── biquote.rs      # biquote REST client and symbol cache
│   ├── chart.rs        # Area/candlestick chart drawing and hit testing
│   ├── waveform.rs     # Ringtone waveform trim math and canvas drawing
│   ├── config.rs       # config.json / ringtone files
│   ├── android.rs      # JNI bridge to RingtoneBridge (Android only)
│   ├── lib.rs          # Module wiring and android_main
│   └── main.rs         # Desktop entry point
├── android/            # Gradle project (Java layer + manifest + resources)
├── docs/               # Landing page, privacy policy and README screenshots (GitHub Pages /docs)
├── store/              # Play Store icon, feature graphic and listing/declaration checklist
├── scripts/            # Small API probe scripts
├── memory/             # Development notes and build/test findings
├── dist/               # Local release APK/AAB output (gitignored; APK uploaded to Releases)
└── Cargo.toml
```

## Known limitations

- **Activity teardown on Android**: the app is built on CPUI 0.4.3 and winit 0.30.13, whose
  Android backend never exits the event loop when the native activity is destroyed. Version 0.1.4
  mitigates this: common configuration changes (font scale, locale, layout direction, dark mode,
  density and screen size) are handled without recreating the activity,
  `MainActivity.onDestroy()` ends only the UI process before the native teardown can deadlock, and
  `AlertService` plus `BootReceiver` run in the separate `:monitor` process. The foreground
  monitor, its polling loop and its notification therefore survive closing the UI, swiping the
  task from Recents, and sticky service restarts. A configuration change not listed in
  `AndroidManifest.xml` (for example the system's asset-path change right after boot) can still
  recreate the activity, so launching the app once the system has settled avoids it. A complete
  fix requires patching the upstream crates.
- **Full-screen alerts on Android 14+**: Android only grants full-screen notification permission
  automatically to calling and alarm apps. Rust Market asks once for this permission in system
  settings; if it is declined or later revoked, alerts fall back to a heads-up notification with
  sound, vibration and a Stop sound action. Some device vendors may also require excluding the app
  from battery optimization for reliable background alerts.
- **Do Not Disturb**: alert audio is routed to the alarm stream and is only audible while the DND
  policy allows alarms and alarm volume is nonzero; Total Silence blocks alarm audio. DND may also
  suppress the full-screen and heads-up alert UI.
- **Custom symbols**: symbols not in the catalogue can be added manually, but prices and charts
  only appear if biquote accepts and returns data for that code.
- **Catalogue coverage**: the Add pair catalogue lists instruments quoted within the last 7 days;
  other instruments have to be added by code.
- **Limits**: up to 20 watchlist pairs, minimum trim clip 1 second, ring duration up to
  300 seconds. Waveform decoding covers the first 20 minutes of a track and is unavailable for
  formats without a decodable audio track (e.g. MIDI).
- **Desktop**: the desktop target compiles and shares the same UI, but Android is the tested
  target; custom ringtone playback/preview is Android-only.
- biquote.io is a third-party data source; quotes may be delayed, stale, or unavailable, and
  markets can be closed. Alerts are checked on a 15-second poll and are not guaranteed to catch
  every price movement.

## Disclaimer

Rust Market is an unofficial hobby app, not affiliated with biquote.io. Nothing in the app is
financial advice; market data is provided by biquote.io and should be verified before making any
decision.

## Credits

- UI framework: [CPUI](https://cpui.io) (built on [winit](https://github.com/rust-windowing/winit))
- Market data: [biquote.io](https://biquote.io)
- Android runtime glue: `android-activity`, `jni`, `android-ndk`
