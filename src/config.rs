//! Application configuration and settings

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

static DATA_DIR: OnceLock<PathBuf> = OnceLock::new();

pub const DEFAULT_WATCHLIST: [&str; 6] = ["BTCUSD", "XAUUSD", "USTEC", "USOIL", "EURUSD", "GBPUSD"];
pub const MAX_WATCHLIST: usize = 20;
pub const MAX_ALERTS: usize = 200;

/// Writes `data` beside `path` and renames it over the destination so a crash or kill during
/// save cannot leave a truncated config/cache file behind.
pub(crate) fn atomic_write(path: &Path, data: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("rust-market");
    let tmp = path.with_file_name(format!(".{name}.tmp"));
    {
        let mut file = std::fs::File::create(&tmp)?;
        file.write_all(data)?;
        file.sync_all()?;
    }
    match std::fs::rename(&tmp, path) {
        Ok(()) => Ok(()),
        Err(error) => {
            let _ = std::fs::remove_file(&tmp);
            Err(error)
        }
    }
}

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
        config.alerts = sanitize_alerts(config.alerts);
        config.ringtone.sanitize();
        config
    }

    pub fn save(&self) {
        if let Ok(text) = serde_json::to_string_pretty(self) {
            if let Err(error) = atomic_write(&config_path(), text.as_bytes()) {
                eprintln!("rust-market: could not save config: {error}");
            }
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

/// Drops malformed alert entries from disk so corrupt or hand-edited configs cannot poison the
/// alert loop or the chart formatter.
pub fn sanitize_alerts(list: Vec<Alert>) -> Vec<Alert> {
    let mut out = Vec::new();
    for mut alert in list {
        let Some(code) = normalize_symbol(&alert.symbol) else {
            continue;
        };
        if !alert.price.is_finite() || alert.price < 0.0 {
            continue;
        }
        alert.symbol = code;
        alert.decimals = alert.decimals.map(|d| d.min(8));
        out.push(alert);
        if out.len() >= MAX_ALERTS {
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
    let bytes = std::fs::read(source).ok()?;
    if bytes.is_empty() {
        return None;
    }
    atomic_write(&target, &bytes).ok()?;
    let meta = RingtoneMeta { file: file_name, name, duration_ms: 0 };
    let text = serde_json::to_string(&meta).ok()?;
    atomic_write(&ringtone_meta_path(), text.as_bytes()).ok()?;
    Some(meta)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atomic_write_replaces_existing_file() {
        let dir = std::env::temp_dir().join(format!("rust-market-test-{}", std::process::id()));
        let path = dir.join("config.json");
        atomic_write(&path, b"first").expect("write first");
        atomic_write(&path, b"second").expect("replace");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "second");
        let leftovers: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(Result::ok)
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(leftovers.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sanitize_alerts_drops_bad_values_and_caps_count() {
        let mut alerts = vec![
            Alert::new("btcusd", 1.5, Condition::Above),
            Alert::new("BTCUSD", f64::NAN, Condition::Above),
            Alert::new("...", 2.0, Condition::Below),
        ];
        for _ in 0..MAX_ALERTS + 10 {
            alerts.push(Alert::new("ETHUSD", 3000.0, Condition::Below));
        }
        let clean = sanitize_alerts(alerts);
        assert_eq!(clean.len(), MAX_ALERTS);
        assert_eq!(clean[0].symbol, "BTCUSD");
        assert!(clean.iter().all(|a| a.price.is_finite()));
    }

    #[test]
    fn sanitize_watchlist_caps_and_normalizes() {
        let mut list = vec![" ethusd ".to_string(); 30];
        list.push("bad code!".to_string());
        let clean = sanitize_watchlist(list);
        assert_eq!(clean.len(), 1);
        assert_eq!(clean[0], "ETHUSD");
    }
}
