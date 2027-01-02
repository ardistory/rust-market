//! Rust Market - desktop entry point

#[cfg(target_os = "windows")]
fn main() -> Result<(), cpui::Error> {
    cpui::run_in_background(
        rust_market::app_options(),
        rust_market::app::AppState::default(),
    )
}

#[cfg(all(not(target_os = "android"), not(target_os = "windows")))]
fn main() -> Result<(), cpui::Error> {
    cpui::run(
        rust_market::app_options().size(420, 860),
        rust_market::app::AppState::default(),
    )
}

// On Android the binary is not launched; the shared library exports `android_main` instead.
#[cfg(target_os = "android")]
fn main() {}
