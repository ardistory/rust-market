---
name: build-toolchain-fixes
description: Non-obvious Windows build workarounds needed to compile rust-market (ring/cc1 failure, libgcc_eh, environment, gradle quirks, emulator)
metadata:
  type: project
---

# Build toolchain facts (rust-market on Windows, GNU toolchain)

- Installed Rust toolchain is `x86_64-pc-windows-gnu` (not MSVC). `ring`/`rustls` need a working C compiler.
- The system MSYS2 `D:\msys64\ucrt64` gcc **cannot run cc1** on this machine: `cc1.exe` exits `-1073741515` (STATUS_DLL_NOT_FOUND) even with libs on PATH. Do not waste time on it.
- **Working fix**: portable `w64devkit` extracted to `tools/w64devkit/w64devkit/bin` (gitignored). Prepend that bin to PATH before any cargo/gradle command.
- w64devkit gcc lacks `libgcc_eh.a`, which rustc's mingw link line requires. Copy `libgcc.a` to `libgcc_eh.a` in `tools/w64devkit/w64devkit/lib/gcc/x86_64-w64-mingw32/16.2.0/`. Done once; stays.

## Build environment (PowerShell)

```powershell
$env:RUSTUP_HOME = 'S:\LARAGON\bin\rust\.rustup'
$env:CARGO_HOME  = 'S:\LARAGON\bin\rust\.cargo'
$env:ANDROID_HOME = 'D:\Aplikasi\AndroidSDK'
$env:ANDROID_NDK_HOME = 'D:\Aplikasi\AndroidSDK\ndk\27.2.12479018'
$env:PATH = 'D:\LARAGON\www\RUST\rust-market\tools\w64devkit\w64devkit\bin;S:\LARAGON\bin\rust\.rustup\toolchains\stable-x86_64-pc-windows-gnu\bin;S:\LARAGON\bin\rust\.cargo\bin;' + $env:PATH
cargo build --release                                                     # desktop exe (builds; UI untested)
.\android\gradlew.bat -p android assembleRelease --console=plain          # signed release APK (dist\rust-market-0.1.2.apk)
.\android\gradlew.bat -p android '-Pcpui.abis=x86_64' 'app:cargoBuild' --console=plain   # one-ABI native lib only
```

## Gotchas

- Gradle `app/build.gradle.kts` `workspace = rootDir.resolve("..")` — the Gradle root is `android/`, so the Cargo workspace is ONE level up (not two, as in CPUI's gallery).
- Do NOT copy cargo-ndk output into `android/app/src/main/jniLibs`: Gradle reads `android/app/build/rust` via `jniLibs.srcDir`, so a copy in `src/main/jniLibs` causes a Duplicate resources error.
- `android/gradle.properties` has `cpui.abis=arm64-v8a`; add `x86_64` there (or pass `-Pcpui.abis=arm64-v8a,x86_64`) for emulator builds. Release APK 0.1.2 contains arm64-v8a + x86_64.
- Gradle task is `app:cargoBuild` (from `-p android`); `:app:cargoBuild` resolves as a task name with a leading colon and fails ("Task not found"). Always quote `-P` properties: `'-Pcpui.abis=x86_64'`.
- `cargo ndk` cannot be called via `cargo-ndk.exe` directly from PowerShell (runner says "Rust compiler is too old and not supported by cargo-ndk"); Gradle's `cargo ndk` invocation works. To build an x86_64 `.so` manually:
  `cargo build --release --target x86_64-linux-android` with
  `CC_x86_64_linux_android` / `CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER` = NDK
  `toolchains\llvm\prebuilt\windows-x86_64\bin\x86_64-linux-android26-clang.cmd` and `AR_x86_64_linux_android` = `llvm-ar.exe`.
- `profile.release.strip = true` → native ANR/crash frames cannot be symbolized with llvm-addr2line.
  For symbolization temporarily use `--config 'profile.release.strip="none"'`; remember to reset Cargo.toml.
- Outputs for 0.1.4 (Play-target, background `:monitor` process fix): `dist\rust-market-0.1.4.apk` (release, versionName 0.1.4, versionCode 5, targetSdk 36, signed via `android/keystore.properties`, 12,429,287 bytes) and `dist\rust-market-0.1.4.aab` (signed AAB, 5,538,443 bytes, validated with bundletool 1.18.3; contains arm64-v8a + x86_64). bundletool jar downloaded to `%LOCALAPPDATA%\Temp\opencode-adb\bundletool-all-1.18.3.jar` because the `S:\Downloads\cache\opencode` path was not available in this session. Gradle intermediates in `android\app\build\outputs\apk\release\` and `...\bundle\release\`.
- Play prep assets/scripts: `S:\Downloads\cache\opencode\make_store_assets.ps1` generates `store\icon-512.png` and `store\feature-graphic.png` using System.Drawing. `docs\privacy.html` + `docs\index.html` are GitHub Pages (`/docs` on `main`). `store\listing.md` holds listing text, declarations and Console checklist.
- Release APK is not debuggable: `adb root` fails on this image and `run-as dev.rustmarket` fails; app data (`/data/data/dev.rustmarket/files/rust-market/*.json`) can only be inspected through the UI or logcat.
- Emulators: old AVD `rustmarket` = API 33 google_apis_playstore x86_64; Play test AVD `rustmarket36` = API 36 `google_apis_playstore_ps16k` x86_64, 16 KB pages, 1080x2400. Start commands (use `-dns-server 8.8.8.8 -no-audio` if emulator DNS hangs) and coordinates are in [[rust-market-project-overview]] ("Emulator Testing Notes"). On this host `TEMP`/`TMP` point at a read-only cache dir, so set `TEMP`/`TMP` to a writable dir before invoking adb/emulator. Wait ≥20 s after `sys.boot_completed=1` before launching the app. `bundletool install-apks` output is debug-signed, so uninstall the release-signed app before testing AAB-generated APKs on the same emulator.
- **Vendored crate patches (0.4.1)**: `Cargo.toml` has `[patch.crates-io] winit = { path = "vendor/winit" }` and `cpui = { path = "vendor/cpui" }`. Both crates are committed under `vendor/` (winit 0.30.13, cpui 0.4.3 with edits). The Android Activity recreation fix lives in `vendor/winit/src/platform_impl/android/mod.rs` (`MainEvent::Destroy` -> `self.window_target.exit()`), `vendor/winit/src/event_loop.rs` (`EVENT_LOOP_CREATED` cfg'd off for `android_platform`, `AtomicBool` import cfg-gated to avoid desktop unused warnings), and replaceable `Mutex<Option<AndroidApp>>` in `vendor/cpui` + `src/android.rs`. Builds stay `--offline`-compatible; Cargo.lock updated. Both desktop `cargo build --release` and Android Gradle builds compile the vendored copies (cargo reports `Checking winit v0.30.13 (D:\...\vendor\winit)`).
- **0.4.1 build notes**: Android release build with
  `.\android\gradlew.bat -p android assembleRelease bundleRelease --console=plain` (TEMP/TMP `S:\LARAGON\tmp`,
  w64devkit first on PATH); outputs copied to `dist\rust-market-0.4.1.{apk,aab}` and
  `target\release\rust-market.exe` -> `dist\rust-market-0.4.1-windows-x64.exe`. `bundletool-all-1.18.3.jar`
  at `S:\LARAGON\tmp\bundletool-all-1.18.3.jar`; Java at `S:\laragon\bin\java\jdk-21\bin\java.exe`;
  `aapt2`/`apksigner`/`zipalign` under `build-tools\36.0.0`. Helper:
  `S:\LARAGON\tmp\winprobe.ps1` (Win32 EnumWindows/SendMessage smoke probe for desktop tray tests).
- **Desktop tray test recipe**: launch exe with isolated `APPDATA` (temp dir), find windows via
  `winprobe.ps1`; window class `Window Class` title `RustMarket`, tray hidden window class
  `tray_icon_app`. `WM_CLOSE` (0x0010) hides main window; `tray_icon_app` message `6002`
  (`WM_USER_TRAYICON`) lparam `0x0202` simulates left-click Up and reopens it; `WM_COMMAND` (0x0111)
  wparam `1003` triggers the tray Quit item and exits the process.
