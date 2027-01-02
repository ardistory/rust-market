# Google Play Store listing — Rust Market

Draft metadata, declarations and a step-by-step Console checklist for **Rust Market 0.3.0**
(`dev.rustmarket`, versionCode 8). Nothing in this folder is uploaded automatically; the Play
Console account, the AAB upload and the declarations are completed by the account owner.

## Build to upload

| Item | Value |
| --- | --- |
| Package | `dev.rustmarket` |
| Version | `0.3.0` (versionCode `8`) |
| Bundle to upload | `dist/rust-market-0.3.0.aab` |
| APK (GitHub / direct install only) | `dist/rust-market-0.3.0.apk` |
| Min SDK / target SDK | 26 / 36 (Android 16) |
| Native ABIs | `arm64-v8a`, `x86_64` |
| 16 KB page alignment | AAB `BundleConfig`: `PAGE_ALIGNMENT_16K`; ELF LOAD segments aligned to `0x4000` |
| Upload certificate | `CN=Rust Market, OU=Mobile, O=Rust Market, L=Unknown, ST=Unknown, C=ID` |
| Certificate SHA-256 | `2D:67:2B:46:0F:84:AF:C0:1D:5B:85:11:36:D4:13:9A:FD:96:0F:0C:23:FF:40:42:C7:8B:AE:72:FF:20:3B:6D` |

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
- Quotes refresh every 15 seconds.

CHARTS
- Tap any card for a detailed chart with day high/low, bid/ask and 15m, 1H, 4H and 1D intervals.
- Switch between Area line and Candlestick chart styles.
- Inspect prices with a crosshair readout.

PRICE ALERTS THAT WORK IN THE BACKGROUND
- Set alerts Above or Below any target price.
- Choose the system ringtone or attach your own audio file as the alert sound.
- Alert audio plays on the Android alarm stream, so it stays audible in Do Not Disturb when the DND policy allows alarms (keep alarm volume up; Total Silence blocks alarm audio).
- Trim your custom track with an Instagram-style waveform slider: drag the start and end handles or slide the highlighted clip, then pick how long the alert rings and preview the loop before you need it.
- When an alert triggers, Rust Market shows a notification with a Stop sound action, vibrates, plays your ringtone and wakes the screen with a full-screen alert (requires full-screen notification permission on Android 14 and newer).
- A foreground monitor runs in its own process, keeps checking your alerts while the app is in the background or swiped away from Recents, and is restored after reboot.

BUILT FOR ANDROID
- Light and dark themes.
- Everything is stored on your device: watchlist, alerts and settings stay in private app storage.
- No login, no cloud sync, no personal data collection.

MARKET DATA
Quotes and charts are provided by biquote.io. Data may be delayed, stale or unavailable, and markets can be closed. Alerts are checked on a 15-second poll and are not guaranteed to catch every price movement.

Rust Market is an open-source project. Nothing in the app is financial advice. Rust Market is not affiliated with biquote.io or any exchange. Please verify market data before making any decision.

### Optional Indonesian listing (`id-ID`)

Short description:

> Kutipan crypto, emas, indeks & forex live dengan alert harga dan nada khusus.

Full description: translate the English block above, keeping the same claims (no accounts, no
ads, no tracking, biquote.io data source, not financial advice).

### Release notes for 0.3.0 (max 500 characters)

> Custom alert ringtones now have an Instagram-style waveform trimmer. Drag the start and end handles or slide the highlighted clip, then preview the trimmed loop. Ring duration and DND alarm audio are unchanged.

## Graphic assets

| Asset | File | Spec |
| --- | --- | --- |
| App icon | `store/icon-512.png` | 512×512, 32-bit PNG with alpha, 27 KB (max 1024 KB) |
| Feature graphic | `store/feature-graphic.png` | 1024×500, 24-bit PNG, no alpha, 108 KB |
| Phone screenshots | `docs/screenshots/market.png`, `add-pair.png`, `chart-candles.png`, `chart-area.png`, `settings.png`, `alerts.png`, `alert-notification.png`, `alert-screen-off.png` | 1080×2400 PNG, 8 images (Play requires 2–8) |

Upload the eight screenshots in the order above. All are real captures from the app.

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
- **Data safety**: no data collected, no data shared. The app has no developer backend, no
  analytics, no crash SDK, no advertising ID (no `AD_ID` permission) and no account system. The
  watchlist, alerts and settings are stored on the device. Requests to `biquote.io` send only
  public symbol codes and standard HTTP request data; this is disclosed in the privacy policy.
  If Play review requests a revision, declare the minimal network request information rather
  than adding tracking SDKs.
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
    polling biquote.io every 15 seconds and notifies the user when a price crosses the configured
    level. A persistent status notification shows that the monitor is running."
  - **If deferred**: "If the system delays the service start, background price checks begin later
    and alerts may fire late until the user opens the app again. The app checks alerts while
    open even without the service."
  - **If interrupted**: "If the system stops the service, monitoring pauses until the service is
    restarted. The monitor runs in a separate :monitor process, survives swiping the app from
    Recents, uses START_STICKY recovery after process death and restarts after reboot; a
    notification with a Stop sound action and a full-screen alert are shown when an alert fires."
  - **Video**: record a short screen capture (30–60 s) showing: set an alert → leave the app /
    turn the screen off → alert notification/full-screen alert appears. Upload it unlisted
    (YouTube or Google Drive) and paste the link. **TODO: record and add link before submitting.**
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
   `dist/rust-market-0.3.0.aab` → add release notes → save and roll out to internal testers.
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
8. **Production release**: Create a production release with `dist/rust-market-0.3.0.aab`, choose
   countries, and roll out. A staged rollout (e.g. 20% → 50% → 100%) is optional.
9. **After publishing**: keep the upload keystore safe for future releases; bump
   `versionCode`/`versionName` in `android/app/build.gradle.kts` for every new AAB.

## Testing already done (Android 16 / API 36, 16 KB page-size emulator)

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
