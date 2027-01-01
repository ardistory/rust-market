//! Application configuration and settings

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

static DATA_DIR: OnceLock<PathBuf> = OnceLock::new();

pub const DEFAULT_WATCHLIST: [&str; 6] = ["BTCUSD", "XAUUSD", "USTEC", "USOIL", "EURUSD", "GBPUSD"];
pub const MAX_WATCHLIST: usize = 20;

/// Sets the directory `rust-market/` lives in (Android's app data dir, or `%APPDATA%` on desktop).
pub fn set_data_dir(dir: PathBuf) {
    let _ = DATA_DIR.set(dir);
}

/// The directory holding `config.json`, the symbol cache and ringtone files.
pub fn market_dir() -> PathBuf {
    let base = DATA_DIR.get().cloned().unwrap_or_else(|| {
        std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."))
    });
    base.join("rust-market")
}

fn config_path() -> PathBuf {
    market_dir().join("config.json")
}

pub fn symbol_cache_path() -> PathBuf {
    market_dir().join("symbols.json")
}

fn ringtone_meta_path() -> PathBuf {
    market_dir().join("ringtone.json")
}

/// Trims, uppercases and validates a symbol code, e.g. `" ethusd "` -> `Some("ETHUSD")`.
pub fn normalize_symbol(input: &str) -> Option<String> {
    let code = input.trim().to_ascii_uppercase();
    if !(2..=16).contains(&code.len()) || code.starts_with('.') || code.ends_with('.') {
        return None;
    }
    let valid = code
        .bytes()
        .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'.');
    (valid && code.bytes().any(|b| b.is_ascii_alphanumeric())).then_some(code)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Condition {
    Above,
    Below,
}

impl std::fmt::Display for Condition {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Condition::Above => write!(f, "Above"),
            Condition::Below => write!(f, "Below"),
        }
    }
}

impl Default for Condition {
    fn default() -> Self {
        Condition::Above
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Alert {
    pub symbol: String,
    pub price: f64,
    pub condition: Condition,
    pub triggered: bool,
    /// Display decimals captured when the alert was created, so Java can format custom symbols.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decimals: Option<usize>,
}

impl Alert {
    pub fn new(symbol: impl Into<String>, price: f64, condition: Condition) -> Self {
        Self {
            symbol: symbol.into(),
            price,
            condition,
            triggered: false,
            decimals: None,
        }
    }
}

impl Default for Alert {
    fn default() -> Self {
        Self::new("BTCUSD", 0.0, Condition::Above)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ChartStyle {
    #[default]
    Area,
    Candles,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RingtoneSettings {
    pub use_custom: bool,
    pub start_sec: u32,
    pub duration_sec: u32,
}

impl Default for RingtoneSettings {
    fn default() -> Self {
        Self { use_custom: false, start_sec: 0, duration_sec: 45 }
    }
}

impl RingtoneSettings {
    fn sanitize(&mut self) {
        self.start_sec = self.start_sec.min(3600);
        self.duration_sec = self.duration_sec.clamp(1, 3600);
    }
}

/// Metadata Java writes to `ringtone.json` when an audio file is attached.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RingtoneMeta {
    #[serde(default)]
    pub file: String,
    #[serde(default)]
    pub name: String,
    #[serde(default, rename = "durationMs")]
    pub duration_ms: u64,
}

fn default_watchlist() -> Vec<String> {
    DEFAULT_WATCHLIST.iter().map(|s| s.to_string()).collect()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub alerts: Vec<Alert>,
    pub telegram_enabled: bool,
    pub telegram_token: Option<String>,
    pub telegram_chat_id: Option<String>,
    #[serde(default = "default_watchlist")]
    pub watchlist: Vec<String>,
    #[serde(default)]
    pub chart_style: ChartStyle,
    #[serde(default)]
    pub ringtone: RingtoneSettings,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            alerts: Vec::new(),
            telegram_enabled: false,
            telegram_token: None,
            telegram_chat_id: None,
            watchlist: default_watchlist(),
            chart_style: ChartStyle::default(),
            ringtone: RingtoneSettings::default(),
        }
    }
}

impl Config {
    pub fn load() -> Self {
        let Ok(text) = std::fs::read_to_string(config_path()) else {
            return Config::default();
        };
        let mut config: Config = serde_json::from_str(&text).unwrap_or_default();
        config.watchlist = sanitize_watchlist(config.watchlist);
        config.ringtone.sanitize();
        config
    }

    pub fn save(&self) {
        let path = config_path();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, text);
        }
    }

    pub fn add_alert(&mut self, alert: Alert) {
        self.alerts.push(alert);
        self.save();
    }

    pub fn remove_alert(&mut self, index: usize) {
        if index < self.alerts.len() {
            self.alerts.remove(index);
            self.save();
        }
    }
}

pub fn sanitize_watchlist(list: Vec<String>) -> Vec<String> {
    let mut out = Vec::new();
    for item in list {
        if let Some(code) = normalize_symbol(&item) {
            if !out.contains(&code) {
                out.push(code);
            }
        }
        if out.len() >= MAX_WATCHLIST {
            break;
        }
    }
    out
}

/// Reads the attached custom ringtone metadata; `None` when nothing is attached or the file is gone.
pub fn load_ringtone_meta() -> Option<RingtoneMeta> {
    let text = std::fs::read_to_string(ringtone_meta_path()).ok()?;
    let mut meta: RingtoneMeta = serde_json::from_str(&text).ok()?;
    let file = Path::new(&meta.file).file_name()?.to_string_lossy().to_string();
    if file.is_empty() || !market_dir().join(&file).is_file() {
        return None;
    }
    if meta.name.trim().is_empty() {
        meta.name = file.clone();
    }
    meta.file = file;
    Some(meta)
}

/// Copies a chosen audio file into app storage (desktop picker path) and records its metadata.
#[cfg(not(target_os = "android"))]
pub fn import_ringtone(source: &Path) -> Option<RingtoneMeta> {
    let name = source.file_name()?.to_string_lossy().to_string();
    let ext = source
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .filter(|e| !e.is_empty() && e.bytes().all(|b| b.is_ascii_alphanumeric()))
        .unwrap_or_else(|| "mp3".to_string());
    let dir = market_dir();
    std::fs::create_dir_all(&dir).ok()?;
    let file_name = format!("custom_ringtone.{ext}");
    let target = dir.join(&file_name);
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let entry_name = entry.file_name().to_string_lossy().to_string();
            if entry_name.starts_with("custom_ringtone.") && entry_name != file_name {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
    std::fs::copy(source, &target).ok()?;
    let meta = RingtoneMeta { file: file_name, name, duration_ms: 0 };
    let text = serde_json::to_string(&meta).ok()?;
    std::fs::write(ringtone_meta_path(), text).ok()?;
    Some(meta)
}
