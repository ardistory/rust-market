//! Main app state and UI

use cpui::{
    Appearance, App, AppControl, BaseColor, Color, IconName, Sizing, Theme, Ui, Waker, Window,
};
#[cfg(not(target_os = "android"))]
use cpui::{FileDialog, FileDialogOutcome};
use std::collections::HashMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Arc, Mutex, Once};
use std::time::{Duration, Instant};

use crate::biquote::{self, BiquoteClient, OhlcBar, Quote, SymbolMeta};
use crate::chart::{self, ChartOptions, Indicators, View};
use crate::config::{
    self, Alert as ConfigAlert, AlertKind, ChartStyle, Condition as ConfigCondition, Config,
    Language, RingtoneMeta, VibrationPattern, MAX_PERCENT, MAX_WATCHLIST,
};
use crate::history::{self, AlertHistoryEntry, AlertRuntimeState};
use crate::i18n::Lang;
use crate::waveform::{self, TrimPart};

const QUOTE_REFRESH_LIVE: Duration = Duration::from_secs(15);
const QUOTE_REFRESH_ALERTS: Duration = Duration::from_secs(30);
const QUOTE_REFRESH_IDLE: Duration = Duration::from_secs(60);
const HISTORY_REFRESH: Duration = Duration::from_secs(300);
const HISTORY_BARS: usize = 48;
const DETAIL_BARS: usize = 96;
const RINGTONE_POLL: Duration = Duration::from_millis(700);
const FILE_POLL: Duration = Duration::from_millis(900);
const TELEGRAM_TIMEOUT: Duration = Duration::from_secs(20);

#[cfg(not(target_os = "android"))]
const AUDIO_FILTER: [&str; 9] = ["mp3", "m4a", "aac", "wav", "ogg", "opus", "flac", "mid", "midi"];

static UI_PANIC_LOGGED: Once = Once::new();

/// Keeps the app alive if a UI pass hits an unexpected panic; the next pass resumes from state.
fn report_panic(scope: &str, payload: Box<dyn std::any::Any + Send>) {
    UI_PANIC_LOGGED.call_once(|| {
        let message = payload
            .downcast_ref::<&str>()
            .copied()
            .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
            .unwrap_or("unknown panic");
        eprintln!("rust-market: recovered from {scope} panic: {message}");
    });
}

const DURATION_OPTIONS: [u32; 11] = [5, 10, 15, 20, 30, 45, 60, 90, 120, 180, 300];

/// Adaptive polling: live quotes refresh fast, alerts-only medium, idle slow.
fn poll_interval(quotes: &HashMap<String, Quote>, alert_count: usize) -> Duration {
    if quotes.values().any(|q| q.is_live()) {
        QUOTE_REFRESH_LIVE
    } else if alert_count > 0 {
        QUOTE_REFRESH_ALERTS
    } else {
        QUOTE_REFRESH_IDLE
    }
}

fn market_file(name: &str) -> std::path::PathBuf {
    config::market_dir().join(name)
}

fn telegram_test_path() -> std::path::PathBuf {
    market_file("telegram-test.json")
}

fn telegram_delivery_path() -> std::path::PathBuf {
    market_file("telegram-delivery.json")
}

fn import_pending_path() -> std::path::PathBuf {
    market_file("import-pending.json")
}

#[derive(Debug, serde::Deserialize)]
struct TelegramTestResult {
    #[serde(default)]
    ok: bool,
    #[serde(default)]
    message: String,
    #[serde(default)]
    #[allow(dead_code)]
    at: u64,
}

#[cfg(not(target_os = "android"))]
fn spawn_desktop_telegram_message(
    token: String,
    chat_id: String,
    text: String,
    result_path: std::path::PathBuf,
) {
    std::thread::spawn(move || {
        let config = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(12)))
            .build();
        let agent = ureq::Agent::new_with_config(config);
        let url = format!("https://api.telegram.org/bot{token}/sendMessage");
        let body = serde_json::json!({
            "chat_id": chat_id,
            "text": text
        });
        let (ok, message) = match agent.post(&url).send_json(&body) {
            Ok(_) => (true, "Message sent".to_string()),
            Err(error) => (false, error.to_string()),
        };
        let payload = serde_json::json!({ "ok": ok, "message": message, "at": config::now_ms() });
        if let Ok(text) = serde_json::to_string(&payload) {
            let _ = config::atomic_write(&result_path, text.as_bytes());
        }
    });
}

fn format_percent_input(value: f64) -> String {
    let text = format!("{value:.4}");
    let trimmed = text.trim_end_matches('0').trim_end_matches('.');
    if trimmed.is_empty() || trimmed == "-" {
        "0".to_string()
    } else {
        trimmed.to_string()
    }
}

#[derive(Clone, Copy)]
struct BuiltinSymbol {
    code: &'static str,
    name: &'static str,
    decimals: usize,
}

const BUILTINS: [BuiltinSymbol; 6] = [
    BuiltinSymbol { code: "BTCUSD", name: "Bitcoin", decimals: 2 },
    BuiltinSymbol { code: "XAUUSD", name: "Gold Spot", decimals: 2 },
    BuiltinSymbol { code: "USTEC", name: "US Tech 100", decimals: 2 },
    BuiltinSymbol { code: "USOIL", name: "US Crude Oil", decimals: 3 },
    BuiltinSymbol { code: "EURUSD", name: "Euro / US Dollar", decimals: 5 },
    BuiltinSymbol { code: "GBPUSD", name: "Pound / US Dollar", decimals: 5 },
];

struct SymbolView {
    code: String,
    name: String,
    decimals: usize,
}

/// Resolves display metadata for a watchlist symbol: built-in pairs first, then the catalogue.
fn symbol_view(code: &str, catalogue: &[SymbolMeta]) -> SymbolView {
    if let Some(builtin) = BUILTINS.iter().find(|b| b.code == code) {
        return SymbolView {
            code: builtin.code.to_string(),
            name: builtin.name.to_string(),
            decimals: builtin.decimals,
        };
    }
    if let Ok(index) = catalogue.binary_search_by(|m| m.name.as_str().cmp(code)) {
        let meta = &catalogue[index];
        let name = if meta.description.is_empty() {
            meta.name.clone()
        } else {
            meta.description.clone()
        };
        return SymbolView { code: meta.name.clone(), name, decimals: meta.digits.min(8) };
    }
    SymbolView { code: code.to_string(), name: "Custom symbol".to_string(), decimals: 2 }
}

fn alert_decimals(alert: &ConfigAlert, catalogue: &[SymbolMeta]) -> usize {
    alert
        .decimals
        .filter(|d| *d <= 8)
        .unwrap_or_else(|| symbol_view(&alert.symbol, catalogue).decimals)
}

fn contains_ignore_case(haystack: &str, needle_upper: &str) -> bool {
    let needle = needle_upper.as_bytes();
    if needle.is_empty() {
        return true;
    }
    if needle.len() > haystack.len() {
        return false;
    }
    haystack.as_bytes().windows(needle.len()).any(|w| w.eq_ignore_ascii_case(needle))
}

fn ellipsize(text: &str, max_chars: usize) -> String {
    let count = text.chars().count();
    if count <= max_chars {
        return text.to_string();
    }
    let head = max_chars.saturating_sub(1) / 2;
    let tail = max_chars.saturating_sub(1) - head;
    let start: String = text.chars().take(head).collect();
    let end: String = text.chars().skip(count - tail).collect();
    format!("{start}…{end}")
}

fn format_ms(ms: u64) -> String {
    let total = ms / 1000;
    format!("{:02}:{:02}", total / 60, total % 60)
}

fn format_track_length(duration_ms: u64) -> String {
    format_ms(duration_ms)
}

/// Light theme: slate grays with an indigo accent.
pub fn light_theme() -> Theme {
    Theme::light()
        .with_base_color(BaseColor::Slate)
        .with_accent(Color::hex(0x4f46e5))
        .with_radius(14.0)
}

/// Dark theme: slate grays with an indigo accent.
pub fn dark_theme() -> Theme {
    Theme::dark()
        .with_base_color(BaseColor::Slate)
        .with_accent(Color::hex(0x6366f1))
        .with_radius(14.0)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Interval {
    M5,
    M15,
    M30,
    H1,
    H4,
    D1,
}

impl Interval {
    const ALL: [Interval; 6] = [
        Interval::M5,
        Interval::M15,
        Interval::M30,
        Interval::H1,
        Interval::H4,
        Interval::D1,
    ];

    fn api(self) -> &'static str {
        match self {
            Interval::M5 => "5m",
            Interval::M15 => "15m",
            Interval::M30 => "30m",
            Interval::H1 => "1h",
            Interval::H4 => "4h",
            Interval::D1 => "1d",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Interval::M5 => "5m",
            Interval::M15 => "15m",
            Interval::M30 => "30m",
            Interval::H1 => "1H",
            Interval::H4 => "4H",
            Interval::D1 => "1D",
        }
    }

    fn intraday(self) -> bool {
        !matches!(self, Interval::D1)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Market,
    Alerts,
}

#[derive(Clone)]
struct DetailData {
    symbol: String,
    interval: Interval,
    bars: Vec<OhlcBar>,
    loading: bool,
    error: Option<String>,
}

struct Shared {
    quotes: HashMap<String, Quote>,
    history: HashMap<String, Vec<OhlcBar>>,
    history_at: Option<Instant>,
    detail: Option<DetailData>,
    error: Option<String>,
    loading: bool,
    last_fetch: Option<Instant>,
    refresh_queued: bool,
    catalogue: Vec<SymbolMeta>,
    catalogue_rev: u64,
    catalogue_stale: bool,
    catalogue_loading: bool,
    catalogue_error: Option<String>,
}

type SharedState = Arc<Mutex<Shared>>;

pub struct AppState {
    shared: SharedState,
    alerts: Vec<ConfigAlert>,
    config: Config,
    catalogue: Vec<SymbolMeta>,
    catalogue_rev: u64,
    catalogue_loading: bool,
    catalogue_error: Option<String>,
    tab: Tab,
    search: String,
    pair_query: String,
    pair_notice: Option<String>,
    detail_symbol: Option<String>,
    pending_remove: Option<String>,
    detail_interval: Interval,
    crosshair: Option<chart::Crosshair>,
    chart_view_start: usize,
    chart_view_count: usize,
    chart_pan_mode: bool,
    chart_pan: Option<(f32, usize, usize)>,
    add_symbol: usize,
    add_symbol_code: String,
    add_price: String,
    add_condition: ConfigCondition,
    add_kind: AlertKind,
    last_add_kind: AlertKind,
    add_once: bool,
    add_baseline: f64,
    add_error: Option<String>,
    edit_alert: Option<usize>,
    alert_history: Vec<AlertHistoryEntry>,
    runtime_state: AlertRuntimeState,
    toast: Option<String>,
    started: bool,
    ringtone_meta: Option<RingtoneMeta>,
    ringtone_checked: Option<Instant>,
    /// `(file, attached_at)` of the attachment currently reflected in `config.ringtone`.
    ringtone_key: Option<(String, u64)>,
    /// Attachment for which a waveform decode was already requested from Java.
    waveform_requested: Option<(String, u64)>,
    trim_drag: Option<TrimPart>,
    trim_grab_offset_ms: i64,
    file_checked: Option<Instant>,
    telegram_token: String,
    telegram_chat_id: String,
    telegram_testing: bool,
    telegram_test_started: Option<Instant>,
    telegram_status: Option<(bool, String)>,
    backup_status: Option<String>,
    #[cfg(not(target_os = "android"))]
    desktop_pick_pending: bool,
    #[cfg(not(target_os = "android"))]
    desktop_save_pending: bool,
    #[cfg(not(target_os = "android"))]
    desktop_open_pending: bool,
    #[cfg(target_os = "windows")]
    desktop_tray: Option<crate::tray::DesktopTray>,
    #[cfg(target_os = "windows")]
    desktop_tick_started: bool,
    #[cfg(target_os = "windows")]
    hide_on_next_frame: bool,
}

impl Default for AppState {
    fn default() -> Self {
        // ureq is built with `rustls-no-provider`; rustls needs a process-default
        // CryptoProvider before the first TLS handshake.
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
        Self {
            shared: Arc::new(Mutex::new(Shared {
                quotes: HashMap::new(),
                history: HashMap::new(),
                history_at: None,
                detail: None,
                error: None,
                loading: false,
                last_fetch: None,
                refresh_queued: false,
                catalogue: Vec::new(),
                catalogue_rev: 0,
                catalogue_stale: false,
                catalogue_loading: false,
                catalogue_error: None,
            })),
            alerts: Vec::new(),
            config: Config::default(),
            catalogue: Vec::new(),
            catalogue_rev: 0,
            catalogue_loading: false,
            catalogue_error: None,
            tab: Tab::Market,
            search: String::new(),
            pair_query: String::new(),
            pair_notice: None,
            detail_symbol: None,
            pending_remove: None,
            detail_interval: Interval::H1,
            crosshair: None,
            chart_view_start: 0,
            chart_view_count: 0,
            chart_pan_mode: false,
            chart_pan: None,
            add_symbol: 0,
            add_symbol_code: String::new(),
            add_price: String::new(),
            add_condition: ConfigCondition::Above,
            add_kind: AlertKind::Price,
            last_add_kind: AlertKind::Price,
            add_once: false,
            add_baseline: 0.0,
            add_error: None,
            edit_alert: None,
            alert_history: Vec::new(),
            runtime_state: AlertRuntimeState::default(),
            toast: None,
            started: false,
            ringtone_meta: None,
            ringtone_checked: None,
            ringtone_key: None,
            waveform_requested: None,
            trim_drag: None,
            trim_grab_offset_ms: 0,
            file_checked: None,
            telegram_token: String::new(),
            telegram_chat_id: String::new(),
            telegram_testing: false,
            telegram_test_started: None,
            telegram_status: None,
            backup_status: None,
            #[cfg(not(target_os = "android"))]
            desktop_pick_pending: false,
            #[cfg(not(target_os = "android"))]
            desktop_save_pending: false,
            #[cfg(not(target_os = "android"))]
            desktop_open_pending: false,
            #[cfg(target_os = "windows")]
            desktop_tray: None,
            #[cfg(target_os = "windows")]
            desktop_tick_started: false,
            #[cfg(target_os = "windows")]
            hide_on_next_frame: false,
        }
    }
}

impl App for AppState {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        if let Err(payload) = catch_unwind(AssertUnwindSafe(|| self.ui_pass(ui))) {
            report_panic("UI", payload);
        }
    }

    fn update(&mut self, app: &mut AppControl<'_>) {
        if let Err(payload) = catch_unwind(AssertUnwindSafe(|| self.update_pass(app))) {
            report_panic("update", payload);
        }
    }

    fn close_requested(&mut self, _window: Window) -> bool {
        #[cfg(target_os = "windows")]
        {
            // Keep background monitoring alive; the tray menu quits for real.
            self.hide_on_next_frame = true;
            false
        }
        #[cfg(not(target_os = "windows"))]
        {
            true
        }
    }
}

fn ringtone_key_of(meta: &Option<RingtoneMeta>) -> Option<(String, u64)> {
    meta.as_ref().map(|m| (m.file.clone(), m.attached_at))
}

impl AppState {
    fn lang(&self) -> Lang {
        Lang::resolve(self.config.language)
    }

    fn notify_widgets(&self) {
        #[cfg(target_os = "android")]
        {
            let _ = crate::android::refresh_widgets();
        }
    }

    /// Asks the Android bridge to decode waveform peaks when an attached track has none yet.
    fn request_waveform_if_needed(&mut self) {
        let Some(meta) = &self.ringtone_meta else {
            return;
        };
        if meta.duration_ms == 0 || !meta.waveform.is_empty() {
            return;
        }
        let key = (meta.file.clone(), meta.attached_at);
        if self.waveform_requested.as_ref() == Some(&key) {
            return;
        }
        self.waveform_requested = Some(key);
        #[cfg(target_os = "android")]
        {
            crate::android::ensure_waveform();
        }
    }

    /// Trims the Telegram draft fields into the config; returns whether anything changed.
    fn sync_telegram_drafts(&mut self) -> bool {
        let token = self.telegram_token.trim();
        let token_opt = if token.is_empty() { None } else { Some(token.to_string()) };
        let chat = self.telegram_chat_id.trim();
        let chat_opt = if chat.is_empty() { None } else { Some(chat.to_string()) };
        let mut changed = false;
        if self.config.telegram_token != token_opt {
            self.config.telegram_token = token_opt;
            changed = true;
        }
        if self.config.telegram_chat_id != chat_opt {
            self.config.telegram_chat_id = chat_opt;
            changed = true;
        }
        if changed {
            self.config.save();
        }
        changed
    }

    fn start_telegram_test(&mut self) {
        let lang = self.lang();
        let s = lang.strings();
        let token = self.telegram_token.trim().to_string();
        let chat = self.telegram_chat_id.trim().to_string();
        if token.is_empty() || chat.is_empty() {
            self.telegram_status = Some((false, s.telegram_missing.to_string()));
            return;
        }
        self.config.telegram_token = Some(token.clone());
        self.config.telegram_chat_id = Some(chat.clone());
        self.config.save();
        let _ = std::fs::remove_file(telegram_test_path());
        self.telegram_testing = true;
        self.telegram_test_started = Some(Instant::now());
        self.telegram_status = None;
        #[cfg(target_os = "android")]
        {
            if !crate::android::test_telegram(&token, &chat) {
                self.telegram_testing = false;
                self.telegram_status = Some((false, s.telegram_failed.to_string()));
            }
        }
        #[cfg(not(target_os = "android"))]
        {
            spawn_desktop_telegram_message(
                token,
                chat,
                "Rust Market test message".to_string(),
                telegram_test_path(),
            );
        }
    }

    fn apply_import(&mut self, text: &str, waker: &Waker) {
        let lang = self.lang();
        match Config::parse_backup(text) {
            Ok(config) => {
                self.config = config;
                self.config.save();
                self.alerts = self.config.alerts.clone();
                self.telegram_token = self.config.telegram_token.clone().unwrap_or_default();
                self.telegram_chat_id = self.config.telegram_chat_id.clone().unwrap_or_default();
                self.edit_alert = None;
                self.trim_drag = None;
                let msg = lang.strings().backup_imported.to_string();
                self.backup_status = Some(msg.clone());
                self.toast = Some(msg);
                self.spawn_fetch(waker.clone(), true);
                self.notify_widgets();
            }
            Err(error) => {
                let msg = format!("{}: {error}", lang.strings().backup_import_failed);
                self.backup_status = Some(msg);
            }
        }
    }

    fn poll_files(&mut self, waker: &Waker) {
        self.alert_history = history::load_history();
        self.runtime_state = history::load_state();

        if self.telegram_testing
            && self
                .telegram_test_started
                .map_or(true, |t| t.elapsed() >= TELEGRAM_TIMEOUT)
        {
            self.telegram_testing = false;
            let lang = self.lang();
            self.telegram_status = Some((false, lang.strings().telegram_failed.to_string()));
        }

        let test_path = telegram_test_path();
        if test_path.is_file() {
            if let Ok(text) = std::fs::read_to_string(&test_path) {
                let _ = std::fs::remove_file(&test_path);
                if let Ok(result) = serde_json::from_str::<TelegramTestResult>(&text) {
                    let lang = self.lang();
                    let s = lang.strings();
                    self.telegram_testing = false;
                    let message = if result.ok {
                        s.telegram_ok.to_string()
                    } else if result.message.trim().is_empty() {
                        s.telegram_failed.to_string()
                    } else {
                        format!("{}: {}", s.telegram_failed, result.message.trim())
                    };
                    self.telegram_status = Some((result.ok, message.clone()));
                    self.toast = Some(message);
                }
            }
        }

        let delivery_path = telegram_delivery_path();
        if delivery_path.is_file() {
            if let Ok(text) = std::fs::read_to_string(&delivery_path) {
                let _ = std::fs::remove_file(&delivery_path);
                if let Ok(result) = serde_json::from_str::<TelegramTestResult>(&text) {
                    let lang = self.lang();
                    let s = lang.strings();
                    let message = if result.ok {
                        s.telegram_alert_sent.to_string()
                    } else if result.message.trim().is_empty() {
                        s.telegram_alert_failed.to_string()
                    } else {
                        format!("{}: {}", s.telegram_alert_failed, result.message.trim())
                    };
                    self.telegram_status = Some((result.ok, message));
                }
            }
        }

        let pending = import_pending_path();
        if pending.is_file() {
            let text = std::fs::read_to_string(&pending).ok();
            let _ = std::fs::remove_file(&pending);
            if let Some(text) = text {
                self.apply_import(&text, waker);
            }
        }
    }

    /// Loads config and starts the background workers. Runs once, before the first frame draws.
    fn ensure_started(&mut self, waker: &Waker) -> bool {
        if self.started {
            return false;
        }
        self.started = true;
        self.config = Config::load();
        // Persist migrated ids/edit stamps before Java reads the config file.
        self.config.save();
        self.alerts = self.config.alerts.clone();
        self.telegram_token = self.config.telegram_token.clone().unwrap_or_default();
        self.telegram_chat_id = self.config.telegram_chat_id.clone().unwrap_or_default();
        self.alert_history = history::load_history();
        self.runtime_state = history::load_state();
        if let Some((cached, stale)) = biquote::load_symbol_cache() {
            let mut s = self.shared.lock().unwrap_or_else(|e| e.into_inner());
            s.catalogue = cached;
            s.catalogue_rev += 1;
            s.catalogue_stale = stale;
        }
        self.ringtone_meta = config::load_ringtone_meta();
        self.ringtone_key = ringtone_key_of(&self.ringtone_meta);
        self.ringtone_checked = Some(Instant::now());
        self.file_checked = Some(Instant::now());
        self.request_waveform_if_needed();
        self.spawn_catalogue_refresh(waker.clone(), false);
        self.spawn_fetch(waker.clone(), true);
        true
    }

    fn ui_pass(&mut self, ui: &mut Ui<'_>) {
        let waker = ui.waker();

        #[cfg(target_os = "windows")]
        if std::mem::take(&mut self.hide_on_next_frame) {
            ui.hide_window();
        }

        self.ensure_started(&waker);

        // Keeps the periodic quote refresh and the loading indicators moving.
        ui.request_repaint_after(Duration::from_secs(1));

        if self.ringtone_checked.map_or(true, |t| t.elapsed() >= RINGTONE_POLL) {
            self.ringtone_checked = Some(Instant::now());
            let meta = config::load_ringtone_meta();
            let key = ringtone_key_of(&meta);
            if let Some(key) = key {
                if self.ringtone_key.as_ref() != Some(&key) {
                    // A new audio file was attached: start with the whole track selected.
                    self.ringtone_key = Some(key);
                    let ring = &mut self.config.ringtone;
                    ring.trim_start_ms = 0;
                    ring.trim_end_ms = 0;
                    ring.start_sec = 0;
                    self.trim_drag = None;
                    self.config.save();
                }
            }
            self.ringtone_meta = meta;
            self.request_waveform_if_needed();
        }

        if self.file_checked.map_or(true, |t| t.elapsed() >= FILE_POLL) {
            self.file_checked = Some(Instant::now());
            self.poll_files(&waker);
        }

        #[cfg(not(target_os = "android"))]
        if self.desktop_pick_pending {
            let outcome = ui.file_dialog_outcome("ringtone-pick").map(|outcome| match outcome {
                FileDialogOutcome::Chosen(paths) => Some(paths.to_vec()),
                _ => None,
            });
            if let Some(chosen) = outcome {
                self.desktop_pick_pending = false;
                let lang = self.lang();
                if let Some(src) = chosen.and_then(|paths| paths.into_iter().next()) {
                    match config::import_ringtone(&src) {
                        Some(meta) => {
                            self.ringtone_meta = Some(meta);
                            self.toast = Some(lang.strings().ringtone_attached.to_string());
                        }
                        None => {
                            self.toast = Some(lang.strings().ringtone_copy_failed.to_string())
                        }
                    }
                }
            }
        }

        #[cfg(not(target_os = "android"))]
        if self.desktop_save_pending {
            let outcome = ui.file_dialog_outcome("backup-save").map(|outcome| match outcome {
                FileDialogOutcome::Chosen(paths) => Some(paths.to_vec()),
                _ => None,
            });
            if let Some(chosen) = outcome {
                self.desktop_save_pending = false;
                let lang = self.lang();
                if let Some(path) = chosen.and_then(|paths| paths.into_iter().next()) {
                    let json = self.config.to_backup_json();
                    match std::fs::write(&path, json) {
                        Ok(()) => {
                            let msg = lang.strings().backup_exported.to_string();
                            self.backup_status = Some(msg.clone());
                            self.toast = Some(msg);
                        }
                        Err(error) => {
                            let msg = format!("{}: {error}", lang.strings().backup_save_failed);
                            self.backup_status = Some(msg.clone());
                            self.toast = Some(msg);
                        }
                    }
                }
            }
        }

        #[cfg(not(target_os = "android"))]
        if self.desktop_open_pending {
            let outcome = ui.file_dialog_outcome("backup-open").map(|outcome| match outcome {
                FileDialogOutcome::Chosen(paths) => Some(paths.to_vec()),
                _ => None,
            });
            if let Some(chosen) = outcome {
                self.desktop_open_pending = false;
                if let Some(path) = chosen.and_then(|paths| paths.into_iter().next()) {
                    match std::fs::read_to_string(&path) {
                        Ok(text) => self.apply_import(&text, &waker),
                        Err(error) => {
                            let lang = self.lang();
                            let msg =
                                format!("{}: {error}", lang.strings().backup_import_failed);
                            self.backup_status = Some(msg);
                        }
                    }
                }
            }
        }

        let (quotes, history, loading, error) = {
            let s = self.shared.lock().unwrap_or_else(|e| e.into_inner());
            (s.quotes.clone(), s.history.clone(), s.loading, s.error.clone())
        };

        {
            let s = self.shared.lock().unwrap_or_else(|e| e.into_inner());
            if s.catalogue_rev != self.catalogue_rev {
                self.catalogue = s.catalogue.clone();
                self.catalogue_rev = s.catalogue_rev;
            }
            self.catalogue_loading = s.catalogue_loading;
            self.catalogue_error = s.catalogue_error.clone();
        }

        // Check alerts against latest quotes
        self.check_alerts(&quotes);

        self.main_view(ui, &quotes, &history, loading, error, &waker);

        self.detail_drawer(ui, &quotes, &waker);
        self.add_alert_drawer(ui, &quotes);
        self.add_pair_drawer(ui, &waker);
        self.settings_drawer(ui);
        self.remove_pair_dialog(ui, &waker);

        if let Some(msg) = self.toast.take() {
            ui.toast(msg).success();
        }

        // Adaptive periodic refresh
        let alert_count = self.alerts.len();
        let should_refresh = {
            let s = self.shared.lock().unwrap_or_else(|e| e.into_inner());
            let interval = poll_interval(&s.quotes, alert_count);
            !s.loading && s.last_fetch.map_or(true, |t| t.elapsed() > interval)
        };
        if should_refresh {
            self.spawn_fetch(waker, false);
        }
    }

    fn update_pass(&mut self, app: &mut AppControl<'_>) {
        let waker = app.waker();
        let fresh = self.ensure_started(&waker);
        #[cfg(not(target_os = "windows"))]
        let _ = fresh;

        #[cfg(target_os = "windows")]
        {
            if self.desktop_tray.is_none() {
                self.desktop_tray = crate::tray::DesktopTray::install(&waker);
            } else {
                crate::tray::DesktopTray::update_waker(&waker);
            }
            if fresh && !app.windows().contains(&Window::MAIN) {
                app.open_window(Window::MAIN, crate::app_options().size(420, 860));
            }
            let mut quit = false;
            for action in crate::tray::DesktopTray::drain() {
                match action {
                    crate::tray::Action::Open => {
                        if app.windows().contains(&Window::MAIN) {
                            app.focus_window(Window::MAIN);
                        } else {
                            app.open_window(Window::MAIN, crate::app_options().size(420, 860));
                        }
                    }
                    crate::tray::Action::Quit => quit = true,
                }
            }
            if quit {
                app.quit();
                return;
            }
            if !self.desktop_tick_started {
                self.desktop_tick_started = true;
                let tick = waker.clone();
                std::thread::spawn(move || loop {
                    std::thread::sleep(Duration::from_secs(1));
                    tick.wake();
                });
            }
        }

        #[cfg(not(target_os = "android"))]
        {
            if self.file_checked.map_or(true, |t| t.elapsed() >= FILE_POLL) {
                self.file_checked = Some(Instant::now());
                self.poll_files(&waker);
            }
            let quotes = {
                let s = self.shared.lock().unwrap_or_else(|e| e.into_inner());
                s.quotes.clone()
            };
            self.check_alerts(&quotes);
        }

        let alert_count = self.alerts.len();
        let should_refresh = {
            let s = self.shared.lock().unwrap_or_else(|e| e.into_inner());
            let interval = poll_interval(&s.quotes, alert_count);
            !s.loading && s.last_fetch.map_or(true, |t| t.elapsed() > interval)
        };
        if should_refresh {
            self.spawn_fetch(waker, false);
        }
    }

    fn main_view(
        &mut self,
        ui: &mut Ui<'_>,
        quotes: &HashMap<String, Quote>,
        history: &HashMap<String, Vec<OhlcBar>>,
        loading: bool,
        error: Option<String>,
        waker: &Waker,
    ) {
        let lang = self.lang();
        let s = lang.strings();
        let theme = ui.theme();
        let is_dark = theme.is_dark();
        let alert_count = self.alerts.len();

        ui.scroll().fill().children(|ui| {
            ui.column().w_fill().p(16).gap(14).children(|ui| {
                // Header
                ui.row().w_fill().items_center().gap(8).children(|ui| {
                    ui.column().gap(2).children(|ui| {
                        ui.text("Rust Market").text_size(22).font_bold();
                        ui.text(s.app_subtitle).text_sm().muted();
                    });
                    ui.spacer();
                    if ui.button(s.refresh).icon(IconName::Refresh).icon_only().ghost().clicked() {
                        self.spawn_fetch(waker.clone(), true);
                    }
                    if ui.button(s.settings).icon(IconName::Settings).icon_only().ghost().clicked() {
                        ui.open_dialog("settings");
                    }
                    let theme_icon = if is_dark { IconName::Sun } else { IconName::Moon };
                    if ui.button(s.theme).icon(theme_icon).icon_only().ghost().clicked() {
                        let next = if is_dark { Appearance::Light } else { Appearance::Dark };
                        ui.set_appearance(next);
                    }
                });

                // Section picker
                ui.segmented(&mut self.tab).w_fill().aria_label(s.sections).children(|group| {
                    group.item(Tab::Market, s.market);
                    let alerts = group.item(Tab::Alerts, s.alerts);
                    if alert_count > 0 {
                        alerts.badge(alert_count);
                    }
                });

                if let Some(err) = error {
                    let message = if err == "unexpected error" {
                        format!("{}: {}", s.fetch_failed, s.unexpected_error)
                    } else {
                        format!("{}: {err}", s.fetch_failed)
                    };
                    ui.alert(message).danger();
                }

                match self.tab {
                    Tab::Market => self.market_tab(ui, quotes, history, loading, waker),
                    Tab::Alerts => self.alerts_tab(ui, quotes),
                }
            });
        });
    }

    fn market_tab(
        &mut self,
        ui: &mut Ui<'_>,
        quotes: &HashMap<String, Quote>,
        history: &HashMap<String, Vec<OhlcBar>>,
        loading: bool,
        waker: &Waker,
    ) {
        let lang = self.lang();
        let s = lang.strings();
        let mut open_detail: Option<String> = None;
        let mut add_alert_for: Option<String> = None;
        let mut remove_code: Option<String> = None;
        let mut open_add_pair = false;

        let needle = self.search.trim().to_ascii_uppercase();
        let watchlist: Vec<String> = self.config.watchlist.clone();
        let entries: Vec<SymbolView> = watchlist
            .iter()
            .map(|code| symbol_view(code, &self.catalogue))
            .filter(|view| {
                needle.is_empty()
                    || contains_ignore_case(&view.code, &needle)
                    || contains_ignore_case(&view.name, &needle)
            })
            .collect();
        let is_empty_watchlist = watchlist.is_empty();

        ui.column().w_fill().gap(12).children(|ui| {
            let t = ui.theme();

            // Watchlist search and add-pair entry point
            ui.row().w_fill().items_center().gap(8).children(|ui| {
                ui.text_input(&mut self.search)
                    .placeholder(s.search_watchlist)
                    .icon(IconName::Search)
                    .clearable()
                    .w_fill();
                if ui.button(s.add_pair).icon(IconName::Plus).outline().clicked() {
                    open_add_pair = true;
                }
            });

            if is_empty_watchlist {
                ui.column()
                    .w_fill()
                    .items_center()
                    .p(24)
                    .gap(8)
                    .bg(t.surface)
                    .border(1, t.border)
                    .rounded(t.radius_lg)
                    .children(|ui| {
                        ui.icon(IconName::List).size(28).text_color(t.muted_foreground);
                        ui.text(s.empty_watchlist_title).font_semibold();
                        ui.text(s.empty_watchlist_body).text_sm().muted();
                        if ui.button(s.add_pair).icon(IconName::Plus).primary().clicked() {
                            open_add_pair = true;
                        }
                    });
            } else if entries.is_empty() {
                ui.column()
                    .w_fill()
                    .items_center()
                    .p(24)
                    .gap(8)
                    .bg(t.surface)
                    .border(1, t.border)
                    .rounded(t.radius_lg)
                    .children(|ui| {
                        ui.icon(IconName::Search).size(24).text_color(t.muted_foreground);
                        ui.text(format!("{} \"{}\"", s.no_pairs_match, self.search.trim()))
                            .font_semibold();
                        ui.text(s.no_pairs_match_body).text_sm().muted();
                    });
            }

            for view in &entries {
                let code = view.code.as_str();
                let quote = quotes.get(code);
                let bars = history.get(code).map(Vec::as_slice);
                let t = ui.theme();

                let card = ui
                    .column()
                    .w_fill()
                    .p(14)
                    .gap(10)
                    .bg(t.surface)
                    .border(1, t.border)
                    .rounded(t.radius_lg)
                    .shadow(10, 2, t.shadow)
                    .hover(|s| s.border(1, t.border_strong));

                let ((removed, alert_clicked), card) = card.children_with_response(|ui| {
                    let mut removed = false;
                    let mut alert_clicked = false;

                    // Symbol, name, market state and remove button
                    ui.row().w_fill().items_center().gap(8).children(|ui| {
                        ui.column().gap(0).children(|ui| {
                            ui.text(view.code.as_str()).text_size(16).font_bold();
                            ui.text(view.name.as_str()).text_sm().muted();
                        });
                        ui.spacer();
                        if let Some(q) = quote {
                            if q.is_live() {
                                ui.badge(s.badge_live).success();
                            } else {
                                ui.badge(s.badge_closed);
                            }
                        }
                        if ui
                            .button(s.remove_from_watchlist)
                            .icon(IconName::Close)
                            .icon_only()
                            .ghost()
                            .small()
                            .clicked()
                        {
                            removed = true;
                        }
                    });

                    // Price, bid/ask and daily change
                    let change = quote
                        .map(|q| q.day_diff_percent)
                        .filter(|p| p.is_finite())
                        .unwrap_or(0.0);
                    ui.row().w_fill().items_center().gap(8).children(|ui| {
                        ui.column().gap(2).children(|ui| {
                            let price_text = quote
                                .map(|q| chart::format_price(q.mid, view.decimals))
                                .unwrap_or_else(|| "—".to_string());
                            ui.text(price_text).text_size(24).font_bold().tabular_nums(true).mono();
                            if let Some(q) = quote {
                                ui.text(s.bid_ask.replacen(
                                    "{}",
                                    &chart::format_price(q.bid, view.decimals),
                                    1,
                                )
                                .replacen("{}", &chart::format_price(q.ask, view.decimals), 1))
                                .text_size(10)
                                .muted()
                                .tabular_nums(true);
                            }
                        });
                        ui.spacer();
                        if quote.is_some() {
                            let up = change >= 0.0;
                            let badge = ui
                                .badge(format!("{:+.2}%", change))
                                .icon(if up { IconName::ArrowUp } else { IconName::ArrowDown });
                            if up {
                                badge.success();
                            } else {
                                badge.danger();
                            }
                        }
                    });

                    // 48-hour trend chart
                    match bars {
                        Some(bars) if bars.len() >= 2 => {
                            ui.canvas(Sizing::FILL, 72).paint(|p| chart::sparkline(p, bars));
                        }
                        _ if loading => {
                            ui.skeleton().w_fill().h(72);
                        }
                        _ => {
                            ui.row().w_fill().h(72).center().children(|ui| {
                                ui.text(s.chart_unavailable).text_sm().muted();
                            });
                        }
                    }

                    // Footer: range caption and alert shortcut
                    ui.row().w_fill().items_center().gap(8).children(|ui| {
                        ui.text(s.candles_caption.replacen("{}", &HISTORY_BARS.to_string(), 1))
                            .text_size(10)
                            .muted();
                        ui.spacer();
                        if ui.button(s.alert_button).icon(IconName::Bell).small().outline().clicked() {
                            alert_clicked = true;
                        }
                    });

                    (removed, alert_clicked)
                });

                if removed {
                    remove_code = Some(view.code.clone());
                } else if alert_clicked {
                    add_alert_for = Some(view.code.clone());
                } else if card.clicked() {
                    open_detail = Some(view.code.clone());
                }
            }
        });

        if open_add_pair {
            self.open_add_pair(ui, waker);
        }
        if let Some(code) = remove_code {
            self.pending_remove = Some(code);
            ui.open_dialog("remove-pair");
        }
        if let Some(code) = open_detail {
            self.open_detail(&code, Interval::H1, waker.clone(), ui);
        }
        if let Some(code) = add_alert_for {
            self.open_add_alert(&code, quotes, ui);
        }
    }

    fn alerts_tab(&mut self, ui: &mut Ui<'_>, quotes: &HashMap<String, Quote>) {
        let lang = self.lang();
        let s = lang.strings();
        let mut remove_idx: Option<usize> = None;
        let mut edit_idx: Option<usize> = None;
        let mut open_add = false;
        let mut clear_history = false;
        let t = ui.theme();
        let catalogue = &self.catalogue;
        let now = config::now_ms();

        ui.column().w_fill().gap(10).children(|ui| {
            ui.row().w_fill().items_center().children(|ui| {
                ui.text(lang.alert_count(self.alerts.len())).font_semibold();
                ui.spacer();
                if ui.button(s.add_alert).icon(IconName::Plus).primary().small().clicked() {
                    open_add = true;
                }
            });

            if self.alerts.is_empty() {
                ui.column()
                    .w_fill()
                    .items_center()
                    .p(24)
                    .gap(8)
                    .bg(t.surface)
                    .border(1, t.border)
                    .rounded(t.radius_lg)
                    .children(|ui| {
                        ui.icon(IconName::Bell).size(28).text_color(t.muted_foreground);
                        ui.text(s.no_alerts_title).font_semibold();
                        ui.text(s.no_alerts_body).text_sm().muted();
                        if ui.button(s.create_alert).icon(IconName::Plus).primary().clicked() {
                            open_add = true;
                        }
                    });
            } else {
                for (i, alert) in self.alerts.iter().enumerate() {
                    let view = symbol_view(&alert.symbol, catalogue);
                    let decimals = alert_decimals(alert, catalogue);
                    let key = alert.key();
                    let snoozed = self.runtime_state.snoozed_minutes(&key, now);
                    let fired_once = self.runtime_state.is_fired_once(&key);
                    let cond_str = match alert.condition {
                        ConfigCondition::Above => s.above,
                        ConfigCondition::Below => s.below,
                    };
                    let target = match alert.kind {
                        AlertKind::Price => chart::format_price(alert.price, decimals),
                        AlertKind::Percent => {
                            format!("{:.2}%", alert.price)
                        }
                    };
                    ui.column()
                        .w_fill()
                        .p(12)
                        .gap(4)
                        .bg(t.surface)
                        .border(1, t.border)
                        .rounded(t.radius_lg)
                        .children(|ui| {
                            ui.row().w_fill().items_center().gap(6).children(|ui| {
                                ui.text(alert.symbol.as_str()).font_bold();
                                ui.text(format!("{cond_str} {target}")).text_sm().mono().muted();
                                ui.spacer();
                                if alert.kind == AlertKind::Percent {
                                    ui.badge(s.percent_badge);
                                }
                                if alert.once {
                                    ui.badge(s.once_badge);
                                }
                                if let Some(mins) = snoozed {
                                    ui.badge(lang.snoozed_label(mins)).warning();
                                } else if alert.triggered || fired_once {
                                    ui.badge(s.triggered_badge).success();
                                } else {
                                    ui.badge(s.watching_badge).warning();
                                }
                            });
                            ui.row().w_fill().items_center().gap(6).children(|ui| {
                                let subtitle = match alert.kind {
                                    AlertKind::Price => format!("{} · {}", view.code, view.name),
                                    AlertKind::Percent => format!(
                                        "{} · {} · {}",
                                        view.code,
                                        view.name,
                                        s.baseline_label.replacen(
                                            "{}",
                                            &chart::format_price(alert.baseline, decimals),
                                            1
                                        )
                                    ),
                                };
                                ui.text(subtitle).text_size(10).muted();
                                ui.spacer();
                                if ui
                                    .button(s.edit)
                                    .icon(IconName::Edit)
                                    .icon_only()
                                    .ghost()
                                    .small()
                                    .clicked()
                                {
                                    edit_idx = Some(i);
                                }
                                if ui
                                    .button(s.delete)
                                    .icon(IconName::Trash)
                                    .icon_only()
                                    .ghost()
                                    .small()
                                    .danger()
                                    .clicked()
                                {
                                    remove_idx = Some(i);
                                }
                            });
                        });
                }
            }

            // Trigger history (written by AlertService on Android, by check_alerts on desktop).
            ui.row().w_fill().items_center().gap(6).children(|ui| {
                ui.icon(IconName::History).size(14).text_color(t.muted_foreground);
                ui.text(s.history_title).font_semibold();
                ui.spacer();
                if !self.alert_history.is_empty()
                    && ui.button(s.clear_history).ghost().small().clicked()
                {
                    clear_history = true;
                }
            });
            if self.alert_history.is_empty() {
                ui.text(s.history_empty).text_sm().muted();
            } else {
                let entries: Vec<&AlertHistoryEntry> =
                    self.alert_history.iter().rev().take(8).collect();
                for entry in entries {
                    let decimals = symbol_view(&entry.symbol, catalogue).decimals;
                    let cond_str = match entry.condition {
                        ConfigCondition::Above => s.above,
                        ConfigCondition::Below => s.below,
                    };
                    let target = match entry.kind {
                        AlertKind::Price => chart::format_price(entry.target, decimals),
                        AlertKind::Percent => format!("{:.2}%", entry.target),
                    };
                    let timestamp = history::format_timestamp(entry.timestamp);
                    ui.column()
                        .w_fill()
                        .p(10)
                        .gap(2)
                        .bg(t.surface)
                        .border(1, t.border)
                        .rounded(t.radius)
                        .children(|ui| {
                            ui.row().w_fill().items_center().gap(6).children(|ui| {
                                ui.text(entry.symbol.as_str()).text_sm().font_semibold();
                                ui.text(format!("{cond_str} {target}"))
                                    .text_size(10)
                                    .mono()
                                    .muted();
                                ui.spacer();
                                ui.text(timestamp).text_size(10).muted();
                            });
                            ui.row().w_fill().items_center().gap(6).children(|ui| {
                                ui.text(format!(
                                    "{} {}",
                                    s.history_fired,
                                    chart::format_price(entry.trigger_price, decimals)
                                ))
                                .text_size(10)
                                .muted()
                                .tabular_nums(true);
                                ui.spacer();
                                if !entry.message.is_empty() {
                                    ui.text(ellipsize(&entry.message, 36)).text_size(10).muted();
                                }
                            });
                        });
                }
            }
        });

        if open_add {
            self.open_default_alert(quotes, ui);
        }
        if let Some(i) = edit_idx {
            self.open_edit_alert(i, quotes, ui);
        }

        if let Some(i) = remove_idx {
            if i < self.alerts.len() {
                self.alerts.remove(i);
                self.config.alerts = self.alerts.clone();
                self.config.save();
                self.notify_widgets();
                self.toast = Some(s.toast_alert_removed.to_string());
                if self.edit_alert == Some(i) {
                    self.edit_alert = None;
                }
            }
        }
        if clear_history {
            history::clear_history();
            self.alert_history.clear();
        }
    }

    fn detail_drawer(&mut self, ui: &mut Ui<'_>, quotes: &HashMap<String, Quote>, waker: &Waker) {
        let Some(code) = self.detail_symbol.clone() else {
            return;
        };
        let lang = self.lang();
        let s = lang.strings();
        let sym = symbol_view(&code, &self.catalogue);
        let t = ui.theme();
        let mut requested_interval: Option<Interval> = None;
        let mut open_alert = false;
        let mut open_chart_alert: Option<f64> = None;

        ui.drawer("detail")
            .title(format!("{} · {}", sym.code, sym.name))
            .children(|ui| {
                let detail = { self.shared.lock().unwrap_or_else(|e| e.into_inner()).detail.clone() };
                let quote = quotes.get(&sym.code);

                // Price header
                ui.row().w_fill().items_center().gap(8).children(|ui| {
                    ui.text(
                        quote
                            .map(|q| chart::format_price(q.mid, sym.decimals))
                            .unwrap_or_else(|| "—".to_string()),
                    )
                    .text_size(28)
                    .font_bold()
                    .tabular_nums(true)
                    .mono();
                    ui.spacer();
                    if let Some(q) = quote {
                        let up = q.day_diff_percent >= 0.0;
                        let badge = ui
                            .badge(format!("{:+.2}%", q.day_diff_percent))
                            .icon(if up { IconName::ArrowUp } else { IconName::ArrowDown });
                        if up {
                            badge.success();
                        } else {
                            badge.danger();
                        }
                        if q.is_live() {
                            ui.badge(s.badge_live).success();
                        } else {
                            ui.badge(s.badge_closed);
                        }
                    }
                });

                // Day statistics
                if let Some(q) = quote {
                    ui.grid(140).w_fill().gap(8).children(|ui| {
                        let stats = [
                            (s.day_high, chart::format_price(q.high, sym.decimals)),
                            (s.day_low, chart::format_price(q.low, sym.decimals)),
                            (s.bid, chart::format_price(q.bid, sym.decimals)),
                            (s.ask, chart::format_price(q.ask, sym.decimals)),
                        ];
                        for (label, value) in stats {
                            ui.column()
                                .w_fill()
                                .p(10)
                                .gap(2)
                                .bg(t.muted)
                                .rounded(t.radius)
                                .children(|ui| {
                                    ui.text(label).text_size(10).muted();
                                    ui.text(value).font_semibold().tabular_nums(true).mono();
                                });
                        }
                    });
                }

                // Interval picker
                let changed = ui
                    .segmented(&mut self.detail_interval)
                    .w_fill()
                    .aria_label(s.chart_interval_aria)
                    .children(|group| {
                        for interval in Interval::ALL {
                            group.item(interval, interval.label());
                        }
                    });
                if changed {
                    requested_interval = Some(self.detail_interval);
                }

                // Chart style picker (area line or candlesticks)
                let mut chart_style = self.config.chart_style;
                ui.row().w_fill().items_center().gap(8).children(|ui| {
                    ui.text(s.chart_style).text_sm().muted();
                    ui.spacer();
                    ui.segmented(&mut chart_style).aria_label(s.chart_style).children(|group| {
                        group.item(ChartStyle::Area, s.style_area);
                        group.item(ChartStyle::Candles, s.style_candles);
                    });
                });
                if chart_style != self.config.chart_style {
                    self.config.chart_style = chart_style;
                    self.config.save();
                }

                // Indicator toggles
                ui.row().w_fill().items_center().gap(8).children(|ui| {
                    let ma_clicked = {
                        if self.config.chart_ma {
                            ui.button(s.ma_toggle).small().primary().clicked()
                        } else {
                            ui.button(s.ma_toggle).small().outline().clicked()
                        }
                    };
                    if ma_clicked {
                        self.config.chart_ma = !self.config.chart_ma;
                        self.config.save();
                    }
                    let rsi_clicked = {
                        if self.config.chart_rsi {
                            ui.button(s.rsi_toggle).small().primary().clicked()
                        } else {
                            ui.button(s.rsi_toggle).small().outline().clicked()
                        }
                    };
                    if rsi_clicked {
                        self.config.chart_rsi = !self.config.chart_rsi;
                        self.config.save();
                    }
                    ui.spacer();
                    ui.text(format!("{} · {}", code, s.chart_hint))
                        .text_size(10)
                        .muted();
                });

                // Chart
                match &detail {
                    Some(d) if d.symbol == code && d.interval == self.detail_interval => {
                        if d.bars.len() >= 2 {
                            let bars = &d.bars;
                            let total = bars.len();
                            let intraday = d.interval.intraday();
                            let stored = if self.chart_view_count == 0 {
                                View::full(total)
                            } else {
                                View {
                                    start: self.chart_view_start,
                                    count: self.chart_view_count,
                                }
                            };
                            let mut chart_view = stored.clamped(total);
                            let opts = ChartOptions {
                                decimals: sym.decimals,
                                intraday,
                                crosshair: self.crosshair,
                                style: self.config.chart_style,
                                view: chart_view,
                                indicators: Indicators {
                                    ma: self.config.chart_ma,
                                    rsi: self.config.chart_rsi,
                                },
                            };
                            let height = if self.config.chart_rsi {
                                240.0 + chart::RSI_HEIGHT + 8.0
                            } else {
                                240.0
                            };
                            let resp = ui
                                .canvas(Sizing::FILL, height)
                                .track_pointer()
                                .aria_label(s.chart_aria)
                                .paint(|p| chart::price_chart(p, bars, &opts));
                            ui.grab(&resp);
                            let rect = resp.rect();
                            if let Some(pinch) = ui.pinch_on(&resp) {
                                let frac = chart::plot_fraction(rect.w, pinch.center.0);
                                let zoomed =
                                    chart::zoom_view(chart_view, total, pinch.factor, frac);
                                chart_view = zoomed.clamped(total);
                                self.chart_view_start = chart_view.start;
                                self.chart_view_count =
                                    if chart_view.count >= total { 0 } else { chart_view.count };
                                ui.request_repaint();
                            }
                            let opts_now = ChartOptions { view: chart_view, ..opts };
                            let pointer_local =
                                ui.pointer().map(|(px, py)| (px - rect.x, py - rect.y));
                            if self.chart_pan_mode {
                                if resp.pressed() {
                                    if let Some((lx, _)) = pointer_local {
                                        if self.chart_pan.is_none() {
                                            self.chart_pan =
                                                Some((lx, chart_view.start, chart_view.count));
                                        }
                                        if let Some((origin_x, ostart, ocount)) = self.chart_pan {
                                            let plot_w = (rect.w - 2.0 - 88.0).max(1.0);
                                            let delta = -(((lx - origin_x) / plot_w)
                                                * ocount as f32)
                                                .round() as i64;
                                            let base =
                                                View { start: ostart, count: ocount }.clamped(total);
                                            let moved = chart::pan_view(base, total, delta);
                                            chart_view = moved;
                                            self.chart_view_start = moved.start;
                                            self.chart_view_count = if moved.count >= total {
                                                0
                                            } else {
                                                moved.count
                                            };
                                        }
                                    }
                                } else {
                                    self.chart_pan = None;
                                }
                            } else if let Some((lx, ly)) = pointer_local {
                                if lx >= 0.0 && ly >= 0.0 && lx <= rect.w && ly <= rect.h {
                                    let on_plus = self.crosshair.is_some_and(|m| {
                                        chart::hits_plus(
                                            rect.w,
                                            rect.h,
                                            bars,
                                            m.price,
                                            lx,
                                            ly,
                                            &opts_now,
                                        )
                                    });
                                    if resp.clicked() && on_plus {
                                        open_chart_alert = self.crosshair.map(|m| m.price);
                                    } else if !on_plus
                                        && (resp.pressed() || resp.hovered() || resp.clicked())
                                    {
                                        if let Some(hit) = chart::hit_test(
                                            rect.w,
                                            rect.h,
                                            bars,
                                            lx,
                                            ly,
                                            &opts_now,
                                        ) {
                                            if self.crosshair != Some(hit) {
                                                self.crosshair = Some(hit);
                                                ui.request_repaint();
                                            }
                                        }
                                    }
                                }
                            }

                            // Zoom + pan controls
                            let mut next_view: Option<View> = None;
                            ui.row().w_fill().items_center().gap(6).children(|ui| {
                                if ui
                                    .button(s.zoom_in)
                                    .icon(IconName::ZoomIn)
                                    .icon_only()
                                    .small()
                                    .outline()
                                    .clicked()
                                {
                                    next_view =
                                        Some(chart::zoom_view(chart_view, total, 1.5, 0.5));
                                }
                                if ui
                                    .button(s.zoom_out)
                                    .icon(IconName::ZoomOut)
                                    .icon_only()
                                    .small()
                                    .outline()
                                    .clicked()
                                {
                                    next_view = Some(chart::zoom_view(
                                        chart_view,
                                        total,
                                        1.0 / 1.5,
                                        0.5,
                                    ));
                                }
                                if ui
                                    .button(s.reset_zoom)
                                    .icon(IconName::RotateCcw)
                                    .icon_only()
                                    .small()
                                    .outline()
                                    .clicked()
                                {
                                    next_view = Some(View::full(total));
                                }
                                ui.spacer();
                                let pan_clicked = {
                                    if self.chart_pan_mode {
                                        ui.button(s.pan_toggle)
                                            .icon(IconName::ArrowLeftRight)
                                            .small()
                                            .primary()
                                            .clicked()
                                    } else {
                                        ui.button(s.pan_toggle)
                                            .icon(IconName::ArrowLeftRight)
                                            .small()
                                            .outline()
                                            .clicked()
                                    }
                                };
                                if pan_clicked {
                                    self.chart_pan_mode = !self.chart_pan_mode;
                                    self.chart_pan = None;
                                }
                                if chart_view.zoomed(total) {
                                    let step = (chart_view.count / 4).max(1) as i64;
                                    if ui
                                        .button("Previous")
                                        .icon(IconName::ChevronLeft)
                                        .icon_only()
                                        .small()
                                        .ghost()
                                        .clicked()
                                    {
                                        next_view =
                                            Some(chart::pan_view(chart_view, total, -step));
                                    }
                                    if ui
                                        .button("Next")
                                        .icon(IconName::ChevronRight)
                                        .icon_only()
                                        .small()
                                        .ghost()
                                        .clicked()
                                    {
                                        next_view =
                                            Some(chart::pan_view(chart_view, total, step));
                                    }
                                }
                            });
                            if let Some(nv) = next_view {
                                let clamped = nv.clamped(total);
                                self.chart_view_start = clamped.start;
                                self.chart_view_count =
                                    if clamped.count >= total { 0 } else { clamped.count };
                                ui.request_repaint();
                            }

                            if d.loading {
                                ui.row().w_fill().gap(6).items_center().children(|ui| {
                                    ui.spinner().size(12);
                                    ui.text(s.updating).text_size(10).muted();
                                });
                            }
                        } else if d.loading {
                            ui.column().w_fill().h(220).center().children(|ui| {
                                ui.spinner();
                            });
                        } else if let Some(err) = &d.error {
                            ui.alert(format!("{}: {err}", s.chart_fetch_failed)).danger();
                        } else {
                            ui.column().w_fill().h(220).center().children(|ui| {
                                ui.text(s.no_chart_data).muted();
                            });
                        }
                    }
                    _ => {
                        ui.column().w_fill().h(220).center().children(|ui| {
                            ui.spinner();
                        });
                    }
                }

                if let Some(d) = &detail {
                    if d.symbol == code && d.interval == self.detail_interval {
                        if let Some(err) = &d.error {
                            if d.bars.len() >= 2 {
                                ui.text(format!("{}: {err}", s.chart_fetch_failed))
                                    .text_sm()
                                    .text_color(t.danger);
                            }
                        }
                        if d.bars.len() >= 2 {
                            let first = d.bars.first().map(|b| b.close).unwrap_or(0.0);
                            let last = d.bars.last().map(|b| b.close).unwrap_or(0.0);
                            let change =
                                if first != 0.0 { (last - first) / first * 100.0 } else { 0.0 };
                            ui.row().w_fill().items_center().children(|ui| {
                                ui.text(format!(
                                    "{} · {} {} ({:+.2}%)",
                                    d.interval.label(),
                                    d.bars.len(),
                                    if d.interval.intraday() { s.candles_word } else { s.days_word },
                                    change
                                ))
                                .text_size(10)
                                .muted();
                                ui.spacer();
                                ui.text(format!(
                                    "{} {}",
                                    s.close_label,
                                    chart::format_price(last, sym.decimals)
                                ))
                                .text_size(10)
                                .muted()
                                .tabular_nums(true);
                            });
                        }
                    }
                }

                ui.spacer();
                if ui
                    .button(s.set_price_alert)
                    .icon(IconName::Bell)
                    .primary()
                    .w_fill()
                    .clicked()
                {
                    open_alert = true;
                }
            });

        if let Some(interval) = requested_interval {
            self.detail_interval = interval;
            self.crosshair = None;
            self.chart_view_start = 0;
            self.chart_view_count = 0;
            self.chart_pan_mode = false;
            self.chart_pan = None;
            self.start_detail_fetch(code.clone(), interval, waker.clone());
        }
        if open_alert {
            ui.close_dialog("detail");
            self.open_add_alert(&code, quotes, ui);
        }
        if let Some(price) = open_chart_alert {
            ui.close_dialog("detail");
            self.open_add_alert_at(&code, price, quotes, ui);
        }
    }

    fn alert_symbol_options(&self) -> Vec<String> {
        let mut out = self.config.watchlist.clone();
        for alert in &self.alerts {
            if !out.contains(&alert.symbol) {
                out.push(alert.symbol.clone());
            }
        }
        out
    }

    fn add_alert_drawer(&mut self, ui: &mut Ui<'_>, quotes: &HashMap<String, Quote>) {
        let t = ui.theme();
        let lang = self.lang();
        let s = lang.strings();
        let mut close = false;
        let mut add = false;
        let symbols = self.alert_symbol_options();
        let options: Vec<(usize, String)> = symbols
            .iter()
            .enumerate()
            .map(|(i, code)| {
                let view = symbol_view(code, &self.catalogue);
                (i, format!("{} · {}", view.code, view.name))
            })
            .collect();
        let editing = self.edit_alert.and_then(|i| self.alerts.get(i).map(|_| i));

        if options.is_empty() {
            ui.drawer("add-alert")
                .title(s.new_price_alert)
                .children(|ui| {
                    ui.text(s.no_watchlist_alert).text_sm().muted();
                    ui.spacer();
                    if ui.button(s.close).ghost().w_fill().clicked() {
                        close = true;
                    }
                });
            if close {
                ui.close_dialog("add-alert");
            }
            self.edit_alert = None;
            return;
        }

        if self.add_symbol >= options.len() {
            self.add_symbol = options.len() - 1;
        }

        ui.drawer("add-alert")
            .title(if editing.is_some() { s.edit_alert } else { s.new_price_alert })
            .description(s.alert_drawer_desc)
            .children(|ui| {
                ui.text(s.market_label).text_sm().muted();
                ui.select(&mut self.add_symbol, &options).w_fill();
                if let Some(selected) = symbols.get(self.add_symbol) {
                    if self.add_symbol_code != *selected {
                        self.add_symbol_code = selected.clone();
                        if self.add_kind == AlertKind::Percent {
                            self.add_baseline =
                                quotes.get(selected).map(|q| q.price()).unwrap_or(0.0);
                        }
                    }
                }
                let selected_code = symbols
                    .get(self.add_symbol)
                    .cloned()
                    .unwrap_or_else(|| self.add_symbol_code.clone());
                let decimals = symbol_view(&selected_code, &self.catalogue).decimals;

                ui.text(s.condition_label).text_sm().muted();
                ui.segmented(&mut self.add_kind).w_fill().children(|group| {
                    group.item(AlertKind::Price, s.kind_price);
                    group.item(AlertKind::Percent, s.kind_percent);
                });

                match self.add_kind {
                    AlertKind::Price => {
                        ui.text(s.target_price).text_sm().muted();
                        ui.text_input(&mut self.add_price)
                            .placeholder(s.price_placeholder)
                            .w_fill();
                    }
                    AlertKind::Percent => {
                        ui.text(s.change_percent).text_sm().muted();
                        ui.text_input(&mut self.add_price)
                            .placeholder(s.percent_placeholder)
                            .w_fill();
                        let baseline_text = if self.add_baseline > 0.0 {
                            chart::format_price(self.add_baseline, decimals)
                        } else {
                            "—".to_string()
                        };
                        ui.text(s.baseline_label.replacen("{}", &baseline_text, 1))
                            .text_size(10)
                            .muted();
                    }
                }

                ui.text(s.condition_label).text_sm().muted();
                ui.segmented(&mut self.add_condition).w_fill().children(|group| {
                    group.item(ConfigCondition::Above, s.above);
                    group.item(ConfigCondition::Below, s.below);
                });

                ui.text(s.trigger_label).text_sm().muted();
                ui.segmented(&mut self.add_once).w_fill().children(|group| {
                    group.item(false, s.repeat_label);
                    group.item(true, s.once_label);
                });

                if let Some(err) = &self.add_error {
                    ui.text(err.as_str()).text_sm().text_color(t.danger);
                }

                ui.spacer();
                ui.row().w_fill().gap(8).children(|ui| {
                    if ui.button(s.cancel).ghost().w_fill().clicked() {
                        close = true;
                    }
                    if ui
                        .button(if editing.is_some() { s.save_changes } else { s.add_alert_button })
                        .icon(if editing.is_some() { IconName::Check } else { IconName::Plus })
                        .primary()
                        .w_fill()
                        .clicked()
                    {
                        add = true;
                    }
                });
            });

        // Reset the price draft when the kind changed via the segmented control.
        if self.last_add_kind != self.add_kind {
            self.last_add_kind = self.add_kind;
            self.add_error = None;
            match self.add_kind {
                AlertKind::Percent => {
                    self.add_price = "2".to_string();
                    if self.add_baseline <= 0.0 {
                        self.add_baseline = quotes
                            .get(&self.add_symbol_code)
                            .map(|q| q.price())
                            .unwrap_or(0.0);
                    }
                }
                AlertKind::Price => {
                    let code = self.add_symbol_code.clone();
                    let dec = symbol_view(&code, &self.catalogue).decimals;
                    self.add_price = quotes
                        .get(&code)
                        .map(|q| format!("{:.*}", dec, q.mid))
                        .unwrap_or_default();
                }
            }
        }

        let dismissed = ui.dialog_dismissed("add-alert");
        if close || dismissed {
            ui.close_dialog("add-alert");
            self.edit_alert = None;
            self.add_error = None;
            return;
        }
        if add {
            let code = symbols
                .get(self.add_symbol)
                .cloned()
                .unwrap_or_else(|| self.add_symbol_code.clone());
            let view = symbol_view(&code, &self.catalogue);
            let parsed = self.add_price.trim().replace(',', ".").parse::<f64>();
            let cond = self.add_condition;
            let cond_str = match cond {
                ConfigCondition::Above => s.above,
                ConfigCondition::Below => s.below,
            };
            let now = config::now_ms();
            match self.add_kind {
                AlertKind::Price => match parsed {
                    Ok(price) if price > 0.0 && price.is_finite() => {
                        if let Some(i) = editing.filter(|i| *i < self.alerts.len()) {
                            let alert = &mut self.alerts[i];
                            alert.symbol = code.clone();
                            alert.kind = AlertKind::Price;
                            alert.price = price;
                            alert.condition = cond;
                            alert.baseline = 0.0;
                            alert.once = self.add_once;
                            alert.decimals = Some(view.decimals);
                            alert.bump(now);
                        } else {
                            let mut alert = ConfigAlert::new(code.clone(), price, cond);
                            alert.id = self
                                .alerts
                                .iter()
                                .map(|a| a.id)
                                .max()
                                .unwrap_or(0)
                                + 1;
                            alert.kind = AlertKind::Price;
                            alert.once = self.add_once;
                            alert.decimals = Some(view.decimals);
                            alert.updated_at = now;
                            self.alerts.push(alert);
                        }
                        self.finish_alert_save();
                        self.toast = Some(lang.alert_set_toast(
                            &code,
                            cond_str,
                            &chart::format_price(price, view.decimals),
                        ));
                        self.add_error = None;
                        self.edit_alert = None;
                        ui.close_dialog("add-alert");
                    }
                    _ => {
                        self.add_error = Some(s.error_valid_price.to_string());
                    }
                },
                AlertKind::Percent => {
                    let baseline = self.add_baseline;
                    match parsed {
                        Ok(pct)
                            if pct > 0.0 && pct <= MAX_PERCENT && pct.is_finite() && baseline > 0.0 && baseline.is_finite() =>
                        {
                            if let Some(i) = editing.filter(|i| *i < self.alerts.len()) {
                                let alert = &mut self.alerts[i];
                                alert.symbol = code.clone();
                                alert.kind = AlertKind::Percent;
                                alert.price = pct;
                                alert.condition = cond;
                                alert.baseline = baseline;
                                alert.once = self.add_once;
                                alert.decimals = Some(view.decimals);
                                alert.bump(now);
                            } else {
                                let mut alert = ConfigAlert::new(code.clone(), pct, cond);
                                alert.id = self
                                    .alerts
                                    .iter()
                                    .map(|a| a.id)
                                    .max()
                                    .unwrap_or(0)
                                    + 1;
                                alert.kind = AlertKind::Percent;
                                alert.baseline = baseline;
                                alert.once = self.add_once;
                                alert.decimals = Some(view.decimals);
                                alert.updated_at = now;
                                self.alerts.push(alert);
                            }
                            self.finish_alert_save();
                            self.toast = Some(lang.alert_set_percent_toast(&code, cond_str, pct));
                            self.add_error = None;
                            self.edit_alert = None;
                            ui.close_dialog("add-alert");
                        }
                        Ok(_) if baseline <= 0.0 || !baseline.is_finite() => {
                            self.add_error = Some(s.error_no_baseline.to_string());
                        }
                        _ => {
                            self.add_error = Some(s.error_valid_percent.to_string());
                        }
                    }
                }
            }
        }
    }

    fn finish_alert_save(&mut self) {
        self.config.alerts = self.alerts.clone();
        self.config.save();
        self.notify_widgets();
    }

    fn add_pair_drawer(&mut self, ui: &mut Ui<'_>, waker: &Waker) {
        let lang = self.lang();
        let s = lang.strings();
        let mut add_code: Option<String> = None;
        let mut close = false;
        let mut retry = false;

        let catalogue = &self.catalogue;
        let watchlist = &self.config.watchlist;
        let catalogue_loading = self.catalogue_loading;
        let catalogue_error = self.catalogue_error.clone();
        let notice = self.pair_notice.clone();

        ui.drawer("add-pair")
            .title(s.add_pair)
            .description(s.add_pair_desc)
            .children(|ui| {
                ui.text_input(&mut self.pair_query)
                    .placeholder(s.search_symbol_name)
                    .icon(IconName::Search)
                    .clearable()
                    .w_fill();

                if let Some(text) = &notice {
                    let pair_theme = ui.theme();
                    ui.text(text.as_str()).text_sm().text_color(pair_theme.success);
                }

                let raw = self.pair_query.trim().to_string();
                let query_upper = raw.to_ascii_uppercase();
                let custom_candidate = config::normalize_symbol(&raw);

                if let Some(code) = &custom_candidate {
                    let in_watchlist = watchlist.contains(code);
                    let in_catalogue = catalogue
                        .binary_search_by(|m| m.name.as_str().cmp(code.as_str()))
                        .is_ok();
                    if in_watchlist && query_upper == *code {
                        ui.text(lang.already_in_watchlist(code)).text_sm().muted();
                    } else if !in_catalogue {
                        if ui
                            .button(lang.add_custom_symbol(code))
                            .icon(IconName::Plus)
                            .outline()
                            .w_fill()
                            .clicked()
                        {
                            add_code = Some(code.clone());
                        }
                    }
                }

                if catalogue.is_empty() {
                    if catalogue_loading {
                        ui.row().w_fill().items_center().gap(8).p(12).children(|ui| {
                            ui.spinner().size(14);
                            ui.text(s.loading_catalogue).text_sm().muted();
                        });
                    } else {
                        let message = catalogue_error
                            .clone()
                            .map(|err| {
                                if err == "unexpected error" {
                                    format!("{}: {}", s.catalogue_failed, s.unexpected_error)
                                } else {
                                    format!("{}: {err}", s.catalogue_failed)
                                }
                            })
                            .unwrap_or_else(|| s.catalogue_unavailable.to_string());
                        ui.alert(message).danger();
                        if ui.button(s.retry).icon(IconName::Refresh).outline().small().clicked() {
                            retry = true;
                        }
                    }
                } else {
                    let mut results: Vec<&SymbolMeta> = catalogue
                        .iter()
                        .filter(|m| {
                            if watchlist.iter().any(|w| w == &m.name) {
                                return false;
                            }
                            if query_upper.is_empty() {
                                return true;
                            }
                            contains_ignore_case(&m.name, &query_upper)
                                || contains_ignore_case(&m.description, &query_upper)
                                || contains_ignore_case(&m.kind, &query_upper)
                        })
                        .collect();
                    results.sort_by(|a, b| {
                        b.has_data.cmp(&a.has_data).then_with(|| a.name.cmp(&b.name))
                    });

                    ui.row().w_fill().items_center().children(|ui| {
                        let caption = if query_upper.is_empty() {
                            lang.symbols_caption(catalogue.len(), watchlist.len())
                        } else {
                            lang.matches_caption(results.len())
                        };
                        ui.text(caption).text_size(10).muted();
                        ui.spacer();
                        if catalogue_loading {
                            ui.spinner().size(10);
                        }
                    });

                    if results.is_empty() {
                        ui.column().w_fill().items_center().p(20).gap(4).children(|ui| {
                            ui.text(s.no_catalogue_matches).text_sm().font_semibold();
                            ui.text(s.type_custom_hint).text_size(10).muted();
                        });
                    } else {
                        let row_count = results.len();
                        ui.list(row_count)
                            .row_height(54.0)
                            .h(300.0)
                            .bordered()
                            .rounded_md()
                            .show(|ui, index| {
                                let meta = results[index];
                                let row_theme = ui.theme();
                                ui.row()
                                    .w_fill()
                                    .h_fill()
                                    .items_center()
                                    .gap(8)
                                    .px(10)
                                    .py(6)
                                    .hover(|s| s.bg(row_theme.muted))
                                    .children(|ui| {
                                        ui.column().w_fill().gap(1).children(|ui| {
                                            ui.text(meta.name.as_str()).text_sm().font_semibold();
                                            let kind = if meta.kind.is_empty() {
                                                s.symbol_word
                                            } else {
                                                meta.kind.as_str()
                                            };
                                            let subtitle = if meta.description.is_empty()
                                                || meta.description == meta.name
                                            {
                                                format!(
                                                    "{kind} · {} {}",
                                                    meta.digits, s.digits_word
                                                )
                                            } else {
                                                format!("{} · {kind}", meta.description)
                                            };
                                            ui.text(ellipsize(&subtitle, 46)).text_size(10).muted();
                                        });
                                        if ui.button(s.add_button).icon(IconName::Plus).small().outline().clicked() {
                                            add_code = Some(meta.name.clone());
                                        }
                                    });
                            });
                    }
                }

                ui.row().w_fill().children(|ui| {
                    if ui.button(s.done).outline().w_fill().clicked() {
                        close = true;
                    }
                });
            });

        if close || ui.dialog_dismissed("add-pair") {
            ui.close_dialog("add-pair");
        }
        if retry {
            self.spawn_catalogue_refresh(waker.clone(), true);
        }
        if let Some(code) = add_code {
            self.add_to_watchlist(&code, waker, ui);
        }
    }

    fn settings_drawer(&mut self, ui: &mut Ui<'_>) {
        let t = ui.theme();
        let lang = self.lang();
        let s = lang.strings();
        let mut close = false;
        let mut pick_requested = false;
        #[cfg_attr(not(target_os = "android"), allow(unused_mut))]
        let mut preview_requested = false;
        #[cfg_attr(not(target_os = "android"), allow(unused_mut))]
        let mut stop_requested = false;
        let mut test_telegram = false;
        let mut export_backup = false;
        let mut import_backup = false;

        let meta = self.ringtone_meta.clone();
        let original_style = self.config.chart_style;
        let original_custom = self.config.ringtone.use_custom;
        let original_duration = self.config.ringtone.duration_sec;
        let original_trim_start = self.config.ringtone.trim_start_ms;
        let original_trim_end = self.config.ringtone.trim_end_ms;
        let original_language = self.config.language;
        let original_vibration = self.config.vibration;
        let original_ma = self.config.chart_ma;
        let original_rsi = self.config.chart_rsi;
        let original_volume = self.config.volume_escalation;
        let original_telegram = self.config.telegram_enabled;

        let mut chart_style = original_style;
        let mut use_custom = original_custom;
        let mut duration = original_duration;
        let mut trim_start = original_trim_start;
        let mut trim_end = original_trim_end;
        let mut trim_drag = self.trim_drag;
        let mut trim_grab_offset = self.trim_grab_offset_ms;
        let mut trim_commit = false;
        let mut chart_ma = original_ma;
        let mut chart_rsi = original_rsi;
        let mut volume_escalation = original_volume;
        let mut telegram_enabled = original_telegram;

        let lang_values = [Language::System, Language::English, Language::Bahasa];
        let lang_labels = [s.lang_system, s.lang_english, s.lang_bahasa];
        let lang_options: Vec<(usize, String)> = lang_values
            .iter()
            .enumerate()
            .map(|(i, _)| (i, lang_labels[i].to_string()))
            .collect();
        let mut lang_index = lang_values
            .iter()
            .position(|l| *l == original_language)
            .unwrap_or(0);

        let vib_values = [
            VibrationPattern::Default,
            VibrationPattern::Pulse,
            VibrationPattern::Long,
            VibrationPattern::Off,
        ];
        let vib_labels = [s.vib_default, s.vib_pulse, s.vib_long, s.vib_off];
        let vib_options: Vec<(usize, String)> = vib_values
            .iter()
            .enumerate()
            .map(|(i, _)| (i, vib_labels[i].to_string()))
            .collect();
        let mut vib_index = vib_values
            .iter()
            .position(|v| *v == original_vibration)
            .unwrap_or(0);

        let mut duration_options: Vec<(u32, String)> = DURATION_OPTIONS
            .iter()
            .map(|sec| (*sec, lang.duration_option(*sec)))
            .collect();
        if !duration_options.iter().any(|(sec, _)| *sec == duration) {
            duration_options.push((duration, lang.duration_option(duration)));
            duration_options.sort_by_key(|(sec, _)| *sec);
        }

        let track_ms = meta.as_ref().map(|m| m.duration_ms).unwrap_or(0);
        let peaks: Vec<u8> = meta
            .as_ref()
            .map(|m| m.waveform.clone())
            .unwrap_or_default();
        let win_h = ui.window_size().1;
        let scroll_h = (win_h - 220.0).clamp(240.0, 640.0);

        ui.drawer("settings")
            .title(s.settings)
            .description(s.settings_desc)
            .children(|ui| {
                ui.scroll().w_fill().h(scroll_h).children(|ui| {
                    ui.column().w_fill().gap(10).children(|ui| {
                        // Language
                        ui.text(s.language_label).text_sm().font_semibold().muted();
                        ui.select(&mut lang_index, &lang_options).w_fill();

                        ui.row().w_fill().h(1).bg(t.border).children(|_| {});

                        // Chart
                        ui.text(s.chart_section).text_sm().font_semibold().muted();
                        ui.text(s.chart_style).text_sm().muted();
                        ui.segmented(&mut chart_style)
                            .w_fill()
                            .aria_label(s.chart_style)
                            .children(|group| {
                                group.item(ChartStyle::Area, s.style_area_line);
                                group.item(ChartStyle::Candles, s.style_candlestick);
                            });
                        ui.text(s.indicators_label).text_sm().muted();
                        ui.switch(&mut chart_ma, s.ma_label);
                        ui.switch(&mut chart_rsi, s.rsi_label);

                        ui.row().w_fill().h(1).bg(t.border).children(|_| {});

                        // Alerts & notifications
                        ui.text(s.notifications_section).text_sm().font_semibold().muted();
                        ui.text(s.alert_ringtone).text_sm().muted();

                        ui.text(s.sound_label).text_sm().muted();
                        ui.segmented(&mut use_custom)
                            .w_fill()
                            .aria_label(s.alert_ringtone)
                            .children(|group| {
                                group.item(false, s.sound_system);
                                group.item(true, s.sound_custom);
                            });

                        if use_custom {
                            ui.column()
                                .w_fill()
                                .p(12)
                                .gap(8)
                                .bg(t.muted)
                                .rounded(t.radius)
                                .children(|ui| {
                                    ui.row().w_fill().items_center().gap(10).children(|ui| {
                                        let attached = meta.is_some();
                                        ui.icon(IconName::Music)
                                            .size(20)
                                            .text_color(if attached { t.accent } else { t.muted_foreground });
                                        ui.column().gap(1).children(|ui| {
                                            match &meta {
                                                Some(m) => {
                                                    ui.text(ellipsize(&m.name, 34)).text_sm().font_semibold();
                                                    let detail = if m.duration_ms > 0 {
                                                        format!(
                                                            "{} {}",
                                                            s.length_prefix,
                                                            format_track_length(m.duration_ms)
                                                        )
                                                    } else {
                                                        s.audio_attached.to_string()
                                                    };
                                                    ui.text(detail).text_size(10).muted();
                                                }
                                                None => {
                                                    ui.text(s.no_audio_attached).text_sm().font_semibold();
                                                    ui.text(s.attach_music_hint).text_size(10).muted();
                                                }
                                            }
                                        });
                                    });
                                    if ui
                                        .button(if meta.is_some() {
                                            s.change_audio_file
                                        } else {
                                            s.choose_audio_file
                                        })
                                        .icon(IconName::FileAudio)
                                        .outline()
                                        .w_fill()
                                        .clicked()
                                    {
                                        pick_requested = true;
                                    }
                                });

                            if track_ms > 0 {
                                ui.text(s.trim_clip).text_sm().muted();
                                let peaks_for_draw = peaks.clone();
                                let resp = ui
                                    .canvas(Sizing::FILL, 104)
                                    .track_pointer()
                                    .aria_label(s.trim_aria)
                                    .paint(|p| {
                                        let (start, end) = waveform::effective_range(
                                            track_ms, trim_start, trim_end,
                                        );
                                        waveform::draw(p, track_ms, &peaks_for_draw, start, end, trim_drag);
                                    });
                                ui.grab(&resp);
                                let rect = resp.rect();
                                if resp.pressed() {
                                    if let Some((px, _)) = ui.pointer() {
                                        let lx = px - rect.x;
                                        let pointer_ms = waveform::x_to_ms(
                                            rect.w,
                                            track_ms,
                                            lx.clamp(0.0, rect.w),
                                        );
                                        let (eff_start, eff_end) = waveform::effective_range(
                                            track_ms, trim_start, trim_end,
                                        );
                                        let (part, offset) = if let Some(part) = trim_drag {
                                            (part, trim_grab_offset)
                                        } else {
                                            let (part, direct) = waveform::grab_at(
                                                rect.w, track_ms, eff_start, eff_end, lx,
                                            );
                                            let anchor = match part {
                                                TrimPart::Start => eff_start,
                                                TrimPart::End => eff_end,
                                                TrimPart::Window => pointer_ms,
                                            };
                                            let offset = if direct {
                                                0
                                            } else {
                                                pointer_ms as i64 - anchor as i64
                                            };
                                            (part, offset)
                                        };
                                        trim_drag = Some(part);
                                        trim_grab_offset = offset;
                                        let (ns, ne) = waveform::drag_range(
                                            track_ms,
                                            trim_start,
                                            trim_end,
                                            part,
                                            pointer_ms,
                                            offset,
                                        );
                                        if ns != eff_start || ne != eff_end {
                                            trim_start = ns;
                                            trim_end = ne;
                                            ui.request_repaint();
                                        }
                                    }
                                } else if trim_drag.is_some() {
                                    trim_drag = None;
                                    trim_commit = true;
                                    ui.request_repaint();
                                }

                                let (eff_start, eff_end) = waveform::effective_range(
                                    track_ms, trim_start, trim_end,
                                );
                                ui.row().w_fill().items_center().gap(8).children(|ui| {
                                    ui.column().gap(1).children(|ui| {
                                        ui.text(s.trim_start).text_size(10).muted();
                                        ui.text(format_ms(eff_start))
                                            .text_sm()
                                            .font_semibold()
                                            .tabular_nums(true)
                                            .mono();
                                    });
                                    ui.column().gap(1).children(|ui| {
                                        ui.text(s.trim_clip_word).text_size(10).muted();
                                        ui.text(format_ms(eff_end.saturating_sub(eff_start)))
                                            .text_sm()
                                            .font_semibold()
                                            .tabular_nums(true)
                                            .mono()
                                            .text_color(t.accent);
                                    });
                                    ui.spacer();
                                    ui.column().gap(1).children(|ui| {
                                        ui.text(s.trim_end).text_size(10).muted();
                                        ui.text(format_ms(eff_end))
                                            .text_sm()
                                            .font_semibold()
                                            .tabular_nums(true)
                                            .mono();
                                    });
                                });
                                ui.text(s.trim_help).text_size(10).muted();
                            } else {
                                ui.text(s.trim_attach_hint).text_size(10).muted();
                            }
                        }

                        ui.text(s.ring_duration).text_sm().muted();
                        ui.select(&mut duration, &duration_options).w_fill();
                        if use_custom {
                            ui.text(s.duration_custom_hint).text_size(10).muted();
                        } else {
                            ui.text(s.duration_default_hint).text_size(10).muted();
                        }

                        #[cfg(target_os = "android")]
                        ui.row().w_fill().gap(8).children(|ui| {
                            if ui.button(s.preview).icon(IconName::Play).primary().w_fill().clicked() {
                                preview_requested = true;
                            }
                            if ui.button(s.stop).icon(IconName::Stop).outline().clicked() {
                                stop_requested = true;
                            }
                        });

                        #[cfg(not(target_os = "android"))]
                        ui.text(s.preview_desktop_note).text_size(10).muted();

                        ui.text(s.vibration_label).text_sm().muted();
                        ui.select(&mut vib_index, &vib_options).w_fill();
                        ui.text(s.vib_desc).text_size(10).muted();

                        ui.switch(&mut volume_escalation, s.volume_escalation_label);
                        ui.text(s.volume_escalation_desc).text_size(10).muted();

                        ui.row().w_fill().h(1).bg(t.border).children(|_| {});

                        // Telegram
                        ui.text(s.telegram_title).text_sm().font_semibold().muted();
                        ui.switch(&mut telegram_enabled, s.telegram_enabled);
                        ui.text(s.telegram_token_label).text_sm().muted();
                        ui.text_input(&mut self.telegram_token)
                            .placeholder(s.telegram_token_placeholder)
                            .password()
                            .revealable()
                            .w_fill();
                        ui.text(s.telegram_chat_label).text_sm().muted();
                        ui.text_input(&mut self.telegram_chat_id)
                            .placeholder(s.telegram_chat_placeholder)
                            .w_fill();
                        ui.text(s.telegram_help).text_size(10).muted();
                        if self.telegram_testing {
                            ui.row().w_fill().items_center().gap(8).children(|ui| {
                                ui.spinner().size(12);
                                ui.text(s.telegram_testing).text_sm().muted();
                            });
                        } else if ui
                            .button(s.telegram_test)
                            .icon(IconName::Send)
                            .outline()
                            .w_fill()
                            .clicked()
                        {
                            test_telegram = true;
                        }
                        if let Some((ok, message)) = &self.telegram_status {
                            let color = if *ok { t.success } else { t.danger };
                            ui.text(message.as_str()).text_sm().text_color(color);
                        }

                        ui.row().w_fill().h(1).bg(t.border).children(|_| {});

                        // Backup & restore
                        ui.text(s.backup_title).text_sm().font_semibold().muted();
                        ui.text(s.backup_desc).text_size(10).muted();
                        ui.row().w_fill().gap(8).children(|ui| {
                            if ui
                                .button(s.export_backup)
                                .icon(IconName::Download)
                                .outline()
                                .w_fill()
                                .clicked()
                            {
                                export_backup = true;
                            }
                            if ui
                                .button(s.import_backup)
                                .icon(IconName::Upload)
                                .outline()
                                .w_fill()
                                .clicked()
                            {
                                import_backup = true;
                            }
                        });
                        if let Some(status) = &self.backup_status {
                            ui.text(status.as_str()).text_size(10).muted();
                        }
                    });
                });

                ui.spacer();
                if ui.button(s.done).outline().w_fill().clicked() {
                    close = true;
                }
            });

        let dismissed = ui.dialog_dismissed("settings");
        if close || dismissed {
            ui.close_dialog("settings");
        }

        let mut changed = false;
        let new_language = lang_values[lang_index.min(lang_values.len() - 1)];
        if new_language != original_language {
            self.config.language = new_language;
            changed = true;
        }
        let new_vibration = vib_values[vib_index.min(vib_values.len() - 1)];
        if new_vibration != original_vibration {
            self.config.vibration = new_vibration;
            changed = true;
        }
        if chart_ma != original_ma {
            self.config.chart_ma = chart_ma;
            changed = true;
        }
        if chart_rsi != original_rsi {
            self.config.chart_rsi = chart_rsi;
            changed = true;
        }
        if volume_escalation != original_volume {
            self.config.volume_escalation = volume_escalation;
            changed = true;
        }
        if telegram_enabled != original_telegram {
            self.config.telegram_enabled = telegram_enabled;
            changed = true;
        }
        if chart_style != original_style {
            self.config.chart_style = chart_style;
            changed = true;
        }
        if use_custom != original_custom {
            self.config.ringtone.use_custom = use_custom;
            changed = true;
        }
        if duration != original_duration {
            self.config.ringtone.duration_sec = duration;
            changed = true;
        }
        let (final_start, final_end) = if track_ms > 0 {
            waveform::effective_range(track_ms, trim_start, trim_end)
        } else {
            (trim_start, trim_end)
        };
        if use_custom {
            let stored_end = if track_ms > 0 && final_end >= track_ms {
                0
            } else {
                final_end
            };
            if final_start != original_trim_start || stored_end != original_trim_end {
                self.config.ringtone.trim_start_ms = final_start;
                self.config.ringtone.trim_end_ms = stored_end;
                self.config.ringtone.start_sec = (final_start / 1000).min(3600) as u32;
                changed = true;
            }
        }
        self.trim_drag = trim_drag;
        self.trim_grab_offset_ms = trim_grab_offset;

        if close || dismissed {
            if self.sync_telegram_drafts() {
                changed = true;
            }
        }
        if (changed && trim_drag.is_none()) || trim_commit {
            self.config.save();
            self.notify_widgets();
        }

        if test_telegram {
            self.sync_telegram_drafts();
            self.start_telegram_test();
        }

        if export_backup {
            self.sync_telegram_drafts();
            let lang = self.lang();
            let s = lang.strings();
            #[cfg(target_os = "android")]
            {
                if crate::android::export_backup(&self.config.to_backup_json()) {
                    self.backup_status = Some(s.backup_export_started.to_string());
                    self.toast = Some(s.backup_export_started.to_string());
                } else {
                    self.backup_status = Some(s.backup_save_failed.to_string());
                }
            }
            #[cfg(not(target_os = "android"))]
            {
                ui.show_file_dialog(
                    "backup-save",
                    FileDialog::save_file()
                        .file_name("rust-market-backup.json")
                        .filter("JSON", &["json"]),
                );
                self.desktop_save_pending = true;
                self.backup_status = Some(s.backup_export_started.to_string());
            }
        }
        if import_backup {
            let lang = self.lang();
            let s = lang.strings();
            #[cfg(target_os = "android")]
            {
                if crate::android::import_backup() {
                    self.backup_status = Some(s.backup_import_started.to_string());
                    self.toast = Some(s.backup_import_started.to_string());
                } else {
                    self.backup_status = Some(s.backup_import_failed.to_string());
                }
            }
            #[cfg(not(target_os = "android"))]
            {
                ui.show_file_dialog(
                    "backup-open",
                    FileDialog::open_file().filter("JSON", &["json"]),
                );
                self.desktop_open_pending = true;
                self.backup_status = Some(s.backup_import_started.to_string());
            }
        }

        if pick_requested {
            #[cfg(target_os = "android")]
            {
                if !crate::android::pick_audio() {
                    let lang = self.lang();
                    self.toast = Some(lang.strings().picker_unavailable.to_string());
                }
            }
            #[cfg(not(target_os = "android"))]
            {
                ui.show_file_dialog(
                    "ringtone-pick",
                    FileDialog::open_file().filter("Audio", &AUDIO_FILTER),
                );
                self.desktop_pick_pending = true;
            }
        }

        if preview_requested {
            #[cfg(target_os = "android")]
            {
                let lang = self.lang();
                if crate::android::preview_ringtone() {
                    self.toast = Some(lang.strings().previewing_ringtone.to_string());
                } else {
                    self.toast = Some(lang.strings().preview_failed.to_string());
                }
            }
        }
        if stop_requested {
            #[cfg(target_os = "android")]
            {
                crate::android::stop_ringtone();
            }
        }
    }

    fn open_add_pair(&mut self, ui: &mut Ui<'_>, waker: &Waker) {
        self.pair_query.clear();
        self.pair_notice = None;
        if self.catalogue.is_empty() && !self.catalogue_loading {
            self.spawn_catalogue_refresh(waker.clone(), true);
        }
        ui.open_dialog("add-pair");
    }

    fn add_to_watchlist(&mut self, code: &str, waker: &Waker, ui: &mut Ui<'_>) {
        let lang = self.lang();
        if self.config.watchlist.iter().any(|w| w == code) {
            self.pair_notice = Some(lang.already_in_watchlist(code));
            return;
        }
        if self.config.watchlist.len() >= MAX_WATCHLIST {
            let message = lang.watchlist_full(MAX_WATCHLIST);
            self.pair_notice = Some(message.clone());
            self.toast = Some(message);
            return;
        }
        self.config.watchlist.push(code.to_string());
        self.config.save();
        self.notify_widgets();
        let message = lang.added_to_watchlist(code);
        self.pair_notice = Some(message.clone());
        self.toast = Some(message);
        self.spawn_fetch(waker.clone(), false);
        ui.request_repaint();
    }

    fn remove_from_watchlist(&mut self, code: &str, waker: &Waker, ui: &mut Ui<'_>) {
        let before = self.config.watchlist.len();
        self.config.watchlist.retain(|w| w != code);
        if self.config.watchlist.len() == before {
            return;
        }
        self.config.save();
        self.notify_widgets();
        {
            let mut s = self.shared.lock().unwrap_or_else(|e| e.into_inner());
            s.quotes.remove(code);
            s.history.remove(code);
            if s.detail.as_ref().is_some_and(|d| d.symbol == code) {
                s.detail = None;
            }
        }
        if self.detail_symbol.as_deref() == Some(code) {
            self.detail_symbol = None;
            ui.close_dialog("detail");
        }
        self.toast = Some(self.lang().removed_from_watchlist(code));
        if !self.config.watchlist.is_empty() {
            self.spawn_fetch(waker.clone(), false);
        }
        ui.request_repaint();
    }

    fn remove_pair_dialog(&mut self, ui: &mut Ui<'_>, waker: &Waker) {
        let Some(code) = self.pending_remove.clone() else {
            return;
        };
        let lang = self.lang();
        let s = lang.strings();
        let view = symbol_view(&code, &self.catalogue);
        let confirmed = ui
            .alert_dialog("remove-pair", s.remove_pair_title)
            .description(lang.remove_pair_desc(&view.code, &view.name))
            .cancel(s.cancel)
            .confirm(s.remove_button)
            .danger()
            .confirmed();
        if confirmed {
            self.pending_remove = None;
            self.remove_from_watchlist(&code, waker, ui);
        } else if ui.dialog_dismissed("remove-pair") || !ui.is_dialog_open("remove-pair") {
            self.pending_remove = None;
        }
    }

    fn open_detail(&mut self, code: &str, interval: Interval, waker: Waker, ui: &mut Ui<'_>) {
        self.detail_symbol = Some(code.to_string());
        self.detail_interval = interval;
        self.crosshair = None;
        self.chart_view_start = 0;
        self.chart_view_count = 0;
        self.chart_pan_mode = false;
        self.chart_pan = None;
        self.start_detail_fetch(code.to_string(), interval, waker);
        ui.open_dialog("detail");
    }

    /// Opens the alert drawer with a price picked from the chart crosshair.
    fn open_add_alert_at(
        &mut self,
        code: &str,
        price: f64,
        quotes: &HashMap<String, Quote>,
        ui: &mut Ui<'_>,
    ) {
        self.open_add_alert(code, quotes, ui);
        let view = symbol_view(code, &self.catalogue);
        self.add_price = format!("{:.*}", view.decimals, price);
        if let Some(q) = quotes.get(code) {
            self.add_condition = if price >= q.mid {
                ConfigCondition::Above
            } else {
                ConfigCondition::Below
            };
        }
    }

    fn open_add_alert(&mut self, code: &str, quotes: &HashMap<String, Quote>, ui: &mut Ui<'_>) {
        let symbols = self.alert_symbol_options();
        if symbols.is_empty() {
            self.toast = Some(self.lang().strings().add_pair_first.to_string());
            return;
        }
        let index = symbols.iter().position(|w| w == code).unwrap_or(0);
        let selected = symbols[index].clone();
        self.edit_alert = None;
        self.add_error = None;
        self.add_symbol = index;
        self.add_symbol_code = selected.clone();
        self.add_kind = AlertKind::Price;
        self.last_add_kind = AlertKind::Price;
        self.add_once = false;
        self.add_condition = ConfigCondition::Above;
        self.add_baseline = quotes.get(&selected).map(|q| q.price()).unwrap_or(0.0);
        self.add_price = quotes
            .get(&selected)
            .map(|q| format!("{:.*}", symbol_view(&selected, &self.catalogue).decimals, q.mid))
            .unwrap_or_default();
        ui.open_dialog("add-alert");
    }

    fn open_edit_alert(&mut self, index: usize, quotes: &HashMap<String, Quote>, ui: &mut Ui<'_>) {
        let Some(alert) = self.alerts.get(index).cloned() else {
            return;
        };
        let symbols = self.alert_symbol_options();
        let sym_index = symbols.iter().position(|c| c == &alert.symbol).unwrap_or(0);
        self.edit_alert = Some(index);
        self.add_error = None;
        self.add_symbol = sym_index;
        self.add_symbol_code = symbols
            .get(sym_index)
            .cloned()
            .unwrap_or_else(|| alert.symbol.clone());
        self.add_kind = alert.kind;
        self.last_add_kind = alert.kind;
        self.add_once = alert.once;
        self.add_condition = alert.condition;
        self.add_baseline = if alert.kind == AlertKind::Percent {
            alert.baseline
        } else {
            quotes.get(&alert.symbol).map(|q| q.price()).unwrap_or(0.0)
        };
        self.add_price = match alert.kind {
            AlertKind::Price => {
                let decimals = alert_decimals(&alert, &self.catalogue);
                format!("{:.*}", decimals, alert.price)
            }
            AlertKind::Percent => format_percent_input(alert.price),
        };
        ui.open_dialog("add-alert");
    }

    fn open_default_alert(&mut self, quotes: &HashMap<String, Quote>, ui: &mut Ui<'_>) {
        let Some(first) = self.config.watchlist.first().cloned() else {
            self.toast = Some(self.lang().strings().add_pair_first.to_string());
            return;
        };
        self.open_add_alert(&first, quotes, ui);
    }

    fn start_detail_fetch(&mut self, symbol: String, interval: Interval, waker: Waker) {
        let shared = self.shared.clone();
        {
            let mut s = shared.lock().unwrap_or_else(|e| e.into_inner());
            // The 1H sparkline history doubles as an instant preview for the big chart.
            let seed = if interval == Interval::H1 {
                s.history.get(&symbol).cloned().unwrap_or_default()
            } else {
                Vec::new()
            };
            s.detail = Some(DetailData {
                symbol: symbol.clone(),
                interval,
                bars: seed,
                loading: true,
                error: None,
            });
        }
        std::thread::spawn(move || {
            let outcome = catch_unwind(AssertUnwindSafe(|| {
                let client = BiquoteClient::new(Vec::new());
                let result = client.fetch_ohlc(&symbol, interval.api(), DETAIL_BARS);
                let mut s = shared.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(d) = s.detail.as_mut() {
                    if d.symbol == symbol && d.interval == interval {
                        d.loading = false;
                        match result {
                            Ok(bars) => {
                                d.bars = bars;
                                d.error = None;
                            }
                            Err(e) => {
                                d.error = Some(e.to_string());
                            }
                        }
                    }
                }
            }));
            if outcome.is_err() {
                let mut s = shared.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(d) = s.detail.as_mut() {
                    if d.symbol == symbol && d.interval == interval {
                        d.loading = false;
                        d.error = Some("unexpected error".to_string());
                    }
                }
            }
            waker.wake();
        });
    }

    fn spawn_catalogue_refresh(&self, waker: Waker, force: bool) {
        let shared = self.shared.clone();
        {
            let mut s = shared.lock().unwrap_or_else(|e| e.into_inner());
            if s.catalogue_loading {
                return;
            }
            if !force && !s.catalogue.is_empty() && !s.catalogue_stale {
                return;
            }
            s.catalogue_loading = true;
            s.catalogue_error = None;
        }
        waker.wake();
        std::thread::spawn(move || {
            let outcome = catch_unwind(AssertUnwindSafe(|| {
                let client = BiquoteClient::new(Vec::new());
                let result = client.fetch_symbols();
                let mut s = shared.lock().unwrap_or_else(|e| e.into_inner());
                s.catalogue_loading = false;
                match result {
                    Ok(symbols) if !symbols.is_empty() => {
                        s.catalogue = symbols;
                        s.catalogue_rev += 1;
                        s.catalogue_stale = false;
                        s.catalogue_error = None;
                    }
                    Ok(_) => {
                        s.catalogue_error = Some("Symbol catalogue is empty".to_string());
                    }
                    Err(e) => {
                        s.catalogue_error = Some(e.to_string());
                    }
                }
            }));
            if outcome.is_err() {
                let mut s = shared.lock().unwrap_or_else(|e| e.into_inner());
                s.catalogue_loading = false;
                s.catalogue_error = Some("unexpected error".to_string());
            }
            waker.wake();
        });
    }

    fn spawn_fetch(&self, waker: Waker, force_history: bool) {
        let symbols = self.config.watchlist.clone();
        let shared = self.shared.clone();
        {
            let mut s = shared.lock().unwrap_or_else(|e| e.into_inner());
            if s.loading {
                s.refresh_queued = true;
                return;
            }
            s.loading = true;
            s.refresh_queued = false;
        }
        std::thread::spawn(move || {
            let outcome = catch_unwind(AssertUnwindSafe(|| {
                if symbols.is_empty() {
                    let mut s = shared.lock().unwrap_or_else(|e| e.into_inner());
                    s.quotes.clear();
                    s.history.clear();
                    s.error = None;
                    s.loading = false;
                    s.last_fetch = Some(Instant::now());
                    return;
                }

                let client = BiquoteClient::new(symbols.clone());

                // Quotes first, so prices update without waiting for the charts.
                match client.fetch_latest() {
                    Ok(q) => {
                        let mut s = shared.lock().unwrap_or_else(|e| e.into_inner());
                        s.quotes = q;
                        s.error = None;
                        s.last_fetch = Some(Instant::now());
                        drop(s);
                        waker.wake();
                    }
                    Err(e) => {
                        let mut s = shared.lock().unwrap_or_else(|e| e.into_inner());
                        s.error = Some(e.to_string());
                        s.loading = false;
                        s.refresh_queued = false;
                        s.last_fetch = Some(Instant::now());
                        return;
                    }
                }

                // 1H candles per pair for the card sparklines, plus any newly added pairs.
                let (history_due, history_symbols) = {
                    let s = shared.lock().unwrap_or_else(|e| e.into_inner());
                    let due = force_history
                        || s.history_at.map_or(true, |t| t.elapsed() > HISTORY_REFRESH);
                    let list: Vec<String> = if due {
                        symbols.clone()
                    } else {
                        symbols
                            .iter()
                            .filter(|sym| !s.history.contains_key(*sym))
                            .cloned()
                            .collect()
                    };
                    (due, list)
                };
                if !history_symbols.is_empty() {
                    let mut fetched = HashMap::new();
                    for symbol in &history_symbols {
                        if let Ok(bars) = client.fetch_ohlc(symbol, "1h", HISTORY_BARS) {
                            fetched.insert(symbol.clone(), bars);
                        }
                    }
                    if !fetched.is_empty() {
                        let mut s = shared.lock().unwrap_or_else(|e| e.into_inner());
                        s.history.retain(|k, _| symbols.contains(k));
                        s.history.extend(fetched);
                        if history_due {
                            s.history_at = Some(Instant::now());
                        }
                    }
                }

                let mut s = shared.lock().unwrap_or_else(|e| e.into_inner());
                s.quotes.retain(|k, _| symbols.contains(k));
                s.loading = false;
                let again = s.refresh_queued;
                s.refresh_queued = false;
                if again {
                    s.last_fetch = None;
                }
            }));
            if outcome.is_err() {
                let mut s = shared.lock().unwrap_or_else(|e| e.into_inner());
                s.error = Some("unexpected error".to_string());
                s.loading = false;
                s.refresh_queued = false;
                s.last_fetch = Some(Instant::now());
            }
            waker.wake();
        });
    }

    fn check_alerts(&mut self, quotes: &HashMap<String, Quote>) {
        let lang = self.lang();
        let s = lang.strings();
        let catalogue = &self.catalogue;
        let now = config::now_ms();
        let state = &self.runtime_state;
        let mut toasts: Vec<String> = Vec::new();
        let mut fired: Vec<AlertHistoryEntry> = Vec::new();
        for alert in &mut self.alerts {
            let key = alert.key();
            let snoozed = state.snoozed_minutes(&key, now).is_some();
            if alert.once && (alert.triggered || state.is_fired_once(&key)) {
                continue;
            }
            if let Some(quote) = quotes.get(&alert.symbol) {
                let current = quote.price();
                let should_trigger = alert.is_hit(current);
                if should_trigger && !alert.triggered {
                    if snoozed {
                        continue;
                    }
                    alert.triggered = true;
                    let decimals = alert_decimals(alert, catalogue);
                    let cond_str = match alert.condition {
                        ConfigCondition::Above => s.above,
                        ConfigCondition::Below => s.below,
                    };
                    let target = match alert.kind {
                        AlertKind::Price => chart::format_price(alert.price, decimals),
                        AlertKind::Percent => format!("{:.2}", alert.price),
                    };
                    toasts.push(lang.desktop_alert_toast(
                        &alert.symbol,
                        alert.kind == AlertKind::Percent,
                        cond_str,
                        &target,
                    ));
                    let message = match alert.kind {
                        AlertKind::Price => format!("{} {cond_str} {target}", alert.symbol),
                        AlertKind::Percent => {
                            format!("{} {cond_str} {target}%", alert.symbol)
                        }
                    };
                    fired.push(AlertHistoryEntry {
                        symbol: alert.symbol.clone(),
                        kind: alert.kind,
                        condition: alert.condition,
                        target: alert.price,
                        baseline: alert.baseline,
                        trigger_price: current,
                        timestamp: now,
                        once: alert.once,
                        message,
                    });
                } else if !should_trigger && alert.triggered && !alert.once {
                    alert.triggered = false;
                }
            }
        }
        #[cfg(not(target_os = "android"))]
        if !fired.is_empty() {
            // Persist triggered/once state on desktop where no monitor service owns it.
            self.config.alerts = self.alerts.clone();
            self.config.save();
            let telegram_target = if self.config.telegram_enabled {
                match (
                    self.config
                        .telegram_token
                        .as_deref()
                        .map(str::trim)
                        .filter(|value| !value.is_empty()),
                    self.config
                        .telegram_chat_id
                        .as_deref()
                        .map(str::trim)
                        .filter(|value| !value.is_empty()),
                ) {
                    (Some(token), Some(chat)) => Some((token.to_string(), chat.to_string())),
                    _ => None,
                }
            } else {
                None
            };
            for entry in fired {
                let alert_message = entry.message.clone();
                history::append_history(entry);
                if let Some((token, chat)) = &telegram_target {
                    spawn_desktop_telegram_message(
                        token.clone(),
                        chat.clone(),
                        format!("Rust Market: {alert_message}"),
                        telegram_delivery_path(),
                    );
                }
            }
        }
        #[cfg(target_os = "android")]
        let _ = fired;
        if let Some(last) = toasts.pop() {
            self.toast = Some(last);
        }
    }
}
