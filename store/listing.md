# Google Play Store listing — Rust Market

Draft metadata, declarations and a step-by-step Console checklist for **Rust Market 0.4.1**
(`dev.rustmarket`, versionCode 10). Nothing in this folder is uploaded automatically; the Play
Console account, the AAB upload and the declarations are completed by the account owner.

## Build to upload

| Item | Value |
| --- | --- |
| Package | `dev.rustmarket` |
| Version | `0.4.1` (versionCode `10`) |
| Bundle to upload | `dist/rust-market-0.4.1.aab` |
| APK (GitHub / direct install only) | `dist/rust-market-0.4.1.apk` |
| Windows desktop build | `dist/rust-market-0.4.1-windows-x64.exe` |
| Min SDK / target SDK | 26 / 36 (Android 16) |
| Native ABIs | `arm64-v8a`, `x86_64` |
| 16 KB page alignment | AAB `BundleConfig`: `PAGE_ALIGNMENT_16K`; ELF LOAD segments aligned to `0x4000` |
| Upload certificate | `CN=Rust Market, OU=Mobile, O=Rust Market, L=Unknown, ST=Unknown, C=ID` |
| Certificate SHA-256 | `2D:67:2B:46:0F:84:AF:C0:1D:5B:85:11:36:D4:13:9A:FD:96:0F:0C:23:FF:40:42:C7:8B:AE:72:FF:20:3B:6D` |
| AAB SHA-256 | `33D0C794C5A96C63BD0AE69676A1F623D119AF3E5FDC1398B69EDD6FAB50FB7B` (5,818,565 bytes) |
| APK SHA-256 | `2BE2B5D6621935B6F1505739F4906BC574F3D374CD27B2B569B98A383BAFD510` (13,165,963 bytes) |

Keep `android/keystore.properties` and the release keystore backed up privately (both are gitignored).
Play uses the AAB, not the APK.

## Store listing text (English, `en-US`)

### App name (max 30 characters)

**Rust Market: Price Alerts**

Alternative if you prefer brand only: `Rust Market`.

### Short description (max 80 characters)

Live crypto, gold, index & forex quotes with custom price alerts.

### Full description (max 4000 characters)

Rust Market is a fast, lightweight price-alert app for crypto, metals, indices, forex and stocks. Track the markets you care about and get notified the moment a price crosses your level.

NO ACCOUNTS. NO ADS. NO TRACKING.
Just open the app, pick your pairs and set your alerts. Rust Market has no sign-up, no advertising, no analytics SDKs and no in-app purchases.

LIVE WATCHLIST
- Follow up to 20 pairs in a custom watchlist.
- Search the biquote instrument catalogue or add any symbol code manually.
- See live price, bid/ask, daily change, market status (LIVE or CLOSED) and a 1-hour sparkline on every card.
- Adaptive polling: 15 seconds while quotes are live, 30 seconds with alerts in closed markets, 60 seconds when idle.

CHARTS
- Tap any card for a detailed chart with day high/low, bid/ask and 5m, 15m, 30m, 1H, 4H and 1D intervals.
- Switch between Area line and Candlestick chart styles.
- Toggle MA20/MA50 moving averages and a Wilder RSI(14) panel.
- Zoom with buttons or pinch, pan with a toggle and drag, and measure prices with the crosshair.

ALERTS THAT WORK IN THE BACKGROUND
- Set Price alerts Above or Below a target, or Percent alerts Above or Below a percentage move from the current quote.
- Choose Once or Repeat; edit alerts in place without losing their baseline.
- Choose the system ringtone or attach your own audio file, trim it with a waveform slider, and preview the loop.
- Pick a vibration pattern (Default, Pulse, Long, Off) and optionally ramp alert volume from 20% to full.
- When an alert triggers: heads-up notification with Stop sound, Snooze 15m and Dismiss, full-screen alert with Snooze 1h, alarm-stream ringtone and optional Telegram message.
- Alert history keeps the last 200 triggers with local-timezone timestamps.
- A foreground monitor runs in its own process, keeps checking your alerts while the app is in the background or swiped away from Recents, and is restored after reboot.

HOME-SCREEN WIDGETS
- Watchlist 2x1 shows the first pair with price, daily change and refresh.
- Watchlist 4x2 shows up to four pairs with prices and changes.

MADE FOR YOU
- English and Bahasa Indonesia, or follow the system language.
- Export and import a backup file for all settings, alerts and watchlist.
- Optional Telegram alerts through your own bot token and chat ID.
- Light and dark themes; everything else stays in private app storage.
- No login, no cloud sync, no developer server, no personal data collection.

MARKET DATA
Quotes and charts are provided by biquote.io. Data may be delayed, stale or unavailable, and markets can be closed. Alerts are evaluated on an adaptive poll and are not guaranteed to catch every price movement.

Rust Market is an open-source project. Nothing in the app is financial advice. Rust Market is not affiliated with biquote.io or any exchange. Please verify market data before making any decision.

### Optional Indonesian listing (`id-ID`)

Short description:

> Kutipan crypto, emas, indeks & forex live dengan alert harga dan nada khusus.

Full description: translate the English block above, keeping the same claims (no accounts, no
ads, no tracking, biquote.io data source, not financial advice).

### Release notes for 0.4.1 (max 500 characters)

> New in 0.4.1: alert-history timestamps now use the device timezone, Android Activity recreation and relaunch are fixed, and the Windows desktop app keeps monitoring alerts in the system tray with automatic Telegram delivery.

### Previous release notes (0.4.0)

> New in 0.4.0: percent and once alerts, snooze/dismiss actions, alert history, home-screen widgets, optional Telegram alerts, English/Bahasa Indonesia, MA/RSI chart indicators with zoom and pan, more chart intervals, backup and restore, vibration patterns, volume ramp and adaptive polling.

## Graphic assets

| Asset | File | Spec |
| --- | --- | --- |
| App icon | `store/icon-512.png` | 512×512, 32-bit PNG with alpha, 27 KB (max 1024 KB) |
| Feature graphic | `store/feature-graphic.png` | 1024×500, 24-bit PNG, no alpha, 108 KB |
| Phone screenshots | `docs/screenshots/market.png`, `add-pair.png`, `chart-candles.png`, `chart-area.png`, `settings.png`, `alerts.png`, `alert-notification.png`, `alert-screen-off.png` | 1080×2400 PNG, 8 images (Play requires 2–8), fresh 0.4.1 emulator captures |
| FGS declaration video | `store/fgs-declaration-0.4.1.mp4` (also `dist/rust-market-0.4.1-fgs-declaration.mp4`) | 1080×2400 H.264 MP4, 31.5 s, 2,777,392 bytes, sha256 `83196290325D33797210AB70AE6189D54666FD6172A936876DDD6BAA77B03621` |

Upload the eight screenshots in the order above. All are real captures from the app (0.4.1 release
APK on the API 36 / 16 KB emulator): settings shows the waveform ringtone trimmer, alerts shows two
triggered alerts plus history rows in local time, notification shows Stop sound / Snooze 15m /
Dismiss, and the screen-off shot shows the full-screen alert after the screen was turned off.

## Store settings

| Field | Suggested value |
| --- | --- |
| App or game | App |
| Free or paid | Free |
| Category | Finance |
| Tags | Market data / Investing (pick the closest available) |
| Default language | English (United States) |
| Contact email | **Required public email — fill in before publishing** (`[PLAY_CONTACT_EMAIL]`) |
| Website | `https://ardistory.github.io/rust-market/` (after GitHub Pages is enabled) |
| Privacy policy URL | `https://ardistory.github.io/rust-market/privacy.html` |
| Support URL (optional) | `https://github.com/ardistory/rust-market/issues` |
| Countries | Indonesia first, then all countries where biquote.io data use is acceptable |
| Ads | No ads |
| In-app purchases | None |

## App content declarations (Play Console → App content)

- **Privacy policy**: `https://ardistory.github.io/rust-market/privacy.html`
  (the page lives in `docs/privacy.html` and is published from the `main` branch `/docs` folder).
- **App access**: all functionality is available without special access — no login, no accounts.
- **Ads**: app contains no ads.
- **Content rating**: complete the IARC questionnaire; all content categories are "No" (no
  violence, sexuality, drugs, gambling, user-generated content or online interaction). Expected
  result: Everyone / PEGI 3. Target audience: **18 and over** (simplest; avoids Families policy).
- **Data safety**: no developer collection, no developer backend, no analytics, no crash SDK, no
  advertising ID (no `AD_ID` permission) and no account system. The watchlist, alerts and settings
  are stored on the device. Requests to `biquote.io` send only public symbol codes and standard
  HTTP request data; this is disclosed in the privacy policy. Optional Telegram alerts send the
  alert text and bot token to `api.telegram.org` only when the user enables Telegram and enters
  their own bot token/chat ID; backup export writes only to the document the user chooses in the
  system picker. If Play review requests a revision, declare the minimal network request
  information rather than adding tracking SDKs.
- **Government apps**: no.
- **Financial features**: market information and price alerts only — no trading, brokerage,
  payments, lending, crypto exchange/wallet, insurance or financial advice. Answer "No" to
  financial product/service declarations that do not apply. Do not describe the app as a trading
  or investment app.
- **Health**: no health features or permissions.
- **Full-screen intent**: complete the `USE_FULL_SCREEN_INTENT` declaration. Rust Market is not a
  calling or alarm-clock app and does not request automatic granting. The app asks the user for
  "Full-screen notifications" permission in Android settings (Android 14+); if the user declines,
  alerts gracefully degrade to a heads-up notification with sound, vibration and a Stop sound
  action. All of this is implemented in `MainActivity` and `AlertService`.
- **Foreground service types**: declare `FOREGROUND_SERVICE_SPECIAL_USE` (subtype
  `market_price_alert_monitor`). Suggested text:
  - **Functionality**: "Monitors the user's configured market price alerts in the background by
    polling biquote.io adaptively (15 seconds while live quotes are present, 30 seconds with
    alerts in closed markets, 60 seconds when idle) and notifies the user when a price or
    percentage level is crossed. It also refreshes the user's home-screen watchlist widgets. A
    persistent status notification shows that the monitor is running."
  - **If deferred**: "If the system delays the service start, background price checks begin later
    and alerts may fire late until the user opens the app again. The app checks alerts while
    open even without the service."
  - **If interrupted**: "If the system stops the service, monitoring pauses until the service is
    restarted. The monitor runs in a separate :monitor process, survives swiping the app from
    Recents, uses START_STICKY recovery after process death and restarts after reboot; a
    notification with a Stop sound action and a full-screen alert are shown when an alert fires."
  - **Video**: screen capture showing an alert being created for BTCUSD, leaving the app, turning
    the screen off and the full-screen alert appearing when the price condition is met. Recorded
    on 0.4.1: `store/fgs-declaration-0.4.1.mp4` (31.5 s, 1080×2400 H.264, sha256 above; alert
    triggered at `15:05:23` local while the screen was off). **Owner TODO: upload the MP4 unlisted
    (YouTube or Google Drive) and paste the link into Play Console before submitting.**
- **Permissions declarations**: `USE_FULL_SCREEN_INTENT` and
  `REQUEST_IGNORE_BATTERY_OPTIMIZATIONS` may trigger manual review. Justify battery-optimization
  exemption as: price alerts must keep polling in the background when the screen is off; the
  prompt is shown once and the user can decline, and monitoring still works while optimizations
  are on (subject to system limits).
- **Developer verification / Play Console requirements**: complete account and app registration
  prompts in Play Console Home (required for distribution to certified devices).

## Play Console release checklist

1. **Account prerequisites** (account owner):
   - Google Play Console account with the one-time US$25 registration fee paid.
   - Identity verification approved. Personal accounts created after 13 Nov 2023 must run a
     closed test with at least 12 testers opted in continuously for 14 days before applying for
     production access; production review usually takes up to 7 days. If your account was
     created earlier or is an organization account, check the Play Console Home banner for
     whether the closed-testing requirement applies.
   - A public contact email for the store listing.
2. **Create the app**: Play Console → Create app; app name `Rust Market: Price Alerts`,
   default language English (US), App, Free.
3. **Upload the AAB**: Testing → Internal testing → Create new release → upload
   `dist/rust-market-0.4.1.aab` → add release notes → save and roll out to internal testers.
   Add your own Google account as an internal tester, install from the Play link and smoke-test
   on a physical device. Remember to add the app to your testers list if you use a different
   account for Play.
4. **Complete App content** with the declarations above.
5. **Complete the main store listing** with the text and assets above (fill in the contact email).
6. **Closed testing** (if required): choose testers (12+ Google accounts that have never been
   testers for your apps before, or as allowed by current Play rules), send them the opt-in link,
   and make sure every tester opts in and keeps the app installed continuously for 14 days.
   Collect feedback, fix issues, and upload a new AAB only when needed (versionCode must increase).
7. **Apply for production access**: Play Console Home/Closed testing → Apply for production;
   complete the questions and submit. Wait for review (normally up to 7 days).
8. **Production release**: Create a production release with `dist/rust-market-0.4.1.aab`, choose
   countries, and roll out. A staged rollout (e.g. 20% → 50% → 100%) is optional.
9. **After publishing**: keep the upload keystore safe for future releases; bump
   `versionCode`/`versionName` in `android/app/build.gradle.kts` for every new AAB.

## Testing already done (Android 16 / API 36, 16 KB page-size emulator)

- 0.4.1 test: installed release-signed `dist/rust-market-0.4.1.apk` (versionCode 10) over 0.4.0.
  Alert history timestamps changed from UTC to local time: an alert triggered at `15:02:59` on
  `Asia/Bangkok` (+07) rendered as `01-02 15:02` (UTC would be `08:02`). A second alert
  (`BTCUSD below 50000.00`) was created, the app was backgrounded with the screen turned off, and
  the alert fired at `15:05:23` local with the screen waking to the full-screen alert (recorded in
  `store/fgs-declaration-0.4.1.mp4`); notification actions Stop sound / Snooze 15m / Dismiss and
  full-screen Open/Snooze/Dismiss were exercised and logged. Activity recreation: BACK on the main
  screen finished `MainActivity` while the process and `:monitor` stayed alive, then
  `am start dev.rustmarket/.MainActivity` created a second Activity in the same process that
  rendered and interacted normally (Alerts tab, dark/light toggle, Settings, charts) with no
  `EventLoop can't be recreated`, FATAL or ANR. `cargo test --lib --offline` 19/19; desktop
  0.4.1 exe smoke test confirmed window hide on close, tray click reopen, tray Quit exit and
  `%APPDATA%\rust-market\config.json` + `symbols.json` writes. Fresh 0.4.1 screenshots in
  `docs/screenshots/`.
- 0.4.0 test: installed release-signed `dist/rust-market-0.4.0.apk` (versionCode 9) over 0.3.0.
  Verified alert notification actions (Stop sound / Snooze 15m / Dismiss, snooze logged and
  countdown shown), percent/once alert creation and edit with preserved baseline, alert history
  clear, localized Indonesian and English UI + notifications/actions, Telegram test error path
  (`Unauthorized` surfaced in UI and logs), backup export to `Download/rust-market-backup.json`
  and import from a custom backup (language, chart style/indicators, vibration, volume ramp,
  trim and alerts restored; config/services reloaded), chart MA20/MA50 + RSI(14), interval
  switch, zoom buttons + pinch, pan mode drag and prev/next chevrons, preview/stop ringtone on
  `USAGE_ALARM`, adaptive monitor polling (~15 s with live quotes), and both widgets placed on the
  Pixel Launcher home screen (2×1 BTCUSD price/change and 4×2 four-pair list) with manual refresh
  and monitor-driven updates. `cargo test --lib` 19/19; desktop exe launched responsive and wrote
  fresh config/symbol cache. No FATAL/ANR.
- 0.3.0 test: installed release-signed `dist/rust-market-0.3.0.apk` (versionCode 8) over 0.2.1.
  The pre-existing attached 15 s WAV had its waveform backfilled automatically (`Waveform backfilled
  for custom_ringtone.wav (240 buckets)`). Settings showed the waveform trimmer with Start / Clip /
  End labels and no Start at selects. Dragging the start and end handles and sliding the highlighted
  window updated the labels; after reopening Settings the trim persisted. Preview logged
  `Ringtone: custom custom_ringtone.wav start=1366ms end=4472ms clip=3106ms track=6000ms` for an
  attached 6 s test track and `dumpsys audio` showed the player still `state:started` after 6 s
  (clip 3.1 s looped), on `usage=USAGE_ALARM`, `mutedState:none`; Stop ended playback. Attaching a
  new track reset the trim to the full track and painted its 240-bucket waveform. No FATAL/ANR.
- 0.2.1 test: installed release-signed `dist/rust-market-0.2.1.apk` (versionCode 7) over 0.2.0.
  With DND Priority enabled (`mInterruptionFilter=2`), previewing the system default ringtone and
  an attached custom WAV both started `MediaPlayer` with `usage=USAGE_ALARM` and `mutedState:none`
  (0.2.0 showed `USAGE_NOTIFICATION_RINGTONE` + `mutedState:opPlayAudio` under the same DND policy);
  the custom track looped past its 15 s length and Stop ended playback. DND off also played with
  `USAGE_ALARM` / `mutedState:none`; no FATAL/ANR. Limit: alarm volume must be nonzero and DND must
  allow alarms (Total Silence blocks alarms).
- 0.2.0 test: installed release-signed `dist/rust-market-0.2.0.apk` (versionCode 6) over 0.1.4.
  Tapping a pair's X opened the **Remove pair?** confirmation dialog (Cancel / Remove); Cancel kept
  the pair, Remove deleted it with a `removed from watchlist` toast and kept its price alerts. After
  Back closed the UI process, the `:monitor` foreground service and notification stayed alive and
  relaunching showed the removal persisted. No `FATAL EXCEPTION`, `Fatal signal`, `ANR in` or
  native linker errors. Desktop 0.2.0 exe launched responsive and survived malformed config/cache
  files (rewrote a fresh cache; unit tests cover atomic writes and config sanitizing).
- 0.1.4 regression test: installed release-signed `dist/rust-market-0.1.4.apk`; app runs as two
  processes (`dev.rustmarket` UI + `dev.rustmarket:monitor` foreground service). Swiping the app
  from Recents killed only the UI process; the `:monitor` process and foreground notification
  (`id 1001`) stayed alive. A new price alert created just before the swipe triggered 10 seconds
  after the task was gone (`Alert triggered` in `:monitor`) and both the alert notification (`id
  2002`, Stop sound action) and foreground notification remained in the panel. Tapping Stop sound
  kept the service and notifications intact. Back-to-exit also left `:monitor` and notifications
  running without ANR/crash. After reboot, `BootReceiver` in `:monitor` restarted the foreground
  service and pending alerts fired before the UI was opened.
- `bundletool validate` passed on `dist/rust-market-0.1.4.aab`; `Config` shows
  `uncompressNativeLibraries.alignment = PAGE_ALIGNMENT_16K`; release APK certificate SHA-256 matches
  the upload certificate above.
**0.1.3 baseline tests (all still applicable):**

- Installed and launched `dist/rust-market-0.1.3.apk` on a 16 KB page-size API 36 Google Play
  emulator (`rustmarket36`, x86_64): no native crash, UI renders correctly edge-to-edge.
- Installed the AAB-generated APKs via `bundletool build-apks --connected-device` +
  `install-apks` on the same emulator: install and launch succeed.
- Runtime permissions: notification prompt, battery optimization prompt and full-screen intent
  permission handled; service runs in foreground with status notification.
- Back navigation with predictive back enabled: back closes open drawers/sheets; back on the main
  screen exits to the launcher, the activity is destroyed, the process ends cleanly without ANR
  and the sticky `AlertService` restarts.
- Configuration changes (font scale 1.15, dark mode toggle): same activity instance and process,
  no recreation ANR, UI adapts correctly.
- Detail chart (Area/Candles), Settings drawer, Alerts tab, creating an alert and triggering it:
  notification (`rm_alert`) appears with the Stop sound action and the service posts the alert
  on API 36. Background alert flow also triggers while the app is open; full-screen screen-off
  behavior was verified in 0.1.2 and still relies on the Android full-screen notification
  permission described above.
- No `FATAL EXCEPTION`, `Fatal signal`, `ANR in`/`am_anr` or native linker errors on API 36.

## Known policy notes

- `USE_FULL_SCREEN_INTENT` is restricted on Android 14+ to calling/alarm apps for automatic
  granting. The app must ask users and degrade gracefully; do not claim calling/alarm core
  functionality unless accurate.
- `TYPE_SPECIAL_USE` foreground service requires the Play Console declaration **with a video
  link**. Prepare it before submitting production.
- biquote.io is a third-party public market data source; the privacy policy and listing disclose
  it. Nothing in the listing or app should claim affiliation with biquote.io or give financial
  advice.
