//! Rust Market - Android Price Alert Application (library)

#[cfg(target_os = "android")]
pub mod android;
pub mod alert;
pub mod app;
pub mod biquote;
pub mod chart;
pub mod config;
pub mod history;
pub mod i18n;
#[cfg(target_os = "windows")]
pub mod tray;
pub mod waveform;

pub use app::AppState;

/// Window options shared by the desktop and Android entry points.
pub fn app_options() -> cpui::Options {
    cpui::Options::new("RustMarket").themes(app::light_theme(), app::dark_theme())
}

#[cfg(target_os = "android")]
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
fn android_main(android: cpui::AndroidApp) {
    if let Some(dir) = android.internal_data_path() {
        config::set_data_dir(dir);
    }
    android::init(android.clone());
    if let Err(error) = cpui::run(android, app_options(), app::AppState::default()) {
        eprintln!("rust-market: {error}");
    }
}
