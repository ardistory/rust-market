//! Alert history and runtime state shared with the Android monitor service.
//!
//! Android's `AlertService` writes both files while it monitors in the background; the UI reads
//! them to show recent triggers and snooze badges. On desktop the UI appends triggers itself.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::config::{self, AlertKind, Condition};

pub const MAX_HISTORY: usize = 200;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlertHistoryEntry {
    pub symbol: String,
    #[serde(default)]
    pub kind: AlertKind,
    #[serde(default)]
    pub condition: Condition,
    /// Target price for Price alerts, percentage magnitude for Percent alerts.
    pub target: f64,
    #[serde(default)]
    pub baseline: f64,
    pub trigger_price: f64,
    /// Unix milliseconds when the alert triggered.
    #[serde(default)]
    pub timestamp: u64,
    #[serde(default)]
    pub once: bool,
    #[serde(default)]
    pub message: String,
}

pub fn history_path() -> std::path::PathBuf {
    config::market_dir().join("alert_history.json")
}

pub fn state_path() -> std::path::PathBuf {
    config::market_dir().join("alert_state.json")
}

/// Reads the recorded alert history, newest entries last.
pub fn load_history() -> Vec<AlertHistoryEntry> {
    let Ok(text) = std::fs::read_to_string(history_path()) else {
        return Vec::new();
    };
    let mut entries: Vec<AlertHistoryEntry> = serde_json::from_str(&text).unwrap_or_default();
    entries.retain(|e| e.symbol.len() <= 32 && e.trigger_price.is_finite());
    if entries.len() > MAX_HISTORY {
        entries.drain(0..entries.len() - MAX_HISTORY);
    }
    entries
}

pub fn save_history(entries: &[AlertHistoryEntry]) {
    let start = entries.len().saturating_sub(MAX_HISTORY);
    if let Ok(text) = serde_json::to_string_pretty(&entries[start..]) {
        let _ = config::atomic_write(&history_path(), text.as_bytes());
    }
}

/// Appends one entry on desktop where no background service records triggers.
#[cfg(not(target_os = "android"))]
pub fn append_history(entry: AlertHistoryEntry) {
    let mut entries = load_history();
    entries.push(entry);
    save_history(&entries);
}

pub fn clear_history() {
    save_history(&[]);
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct AlertRuntimeState {
    /// Alert keys (`id|updated_at`) currently in a triggered state.
    #[serde(default)]
    pub triggered: Vec<String>,
    /// Alert keys that have already fired and must not fire again (Once alerts).
    #[serde(default)]
    pub fired_once: Vec<String>,
    /// Alert key -> Unix milliseconds until which it is snoozed.
    #[serde(default)]
    pub snoozed: HashMap<String, u64>,
}

/// Reads the runtime state written by `AlertService`; defaults when the service has not run.
pub fn load_state() -> AlertRuntimeState {
    let Ok(text) = std::fs::read_to_string(state_path()) else {
        return AlertRuntimeState::default();
    };
    let mut state: AlertRuntimeState = serde_json::from_str(&text).unwrap_or_default();
    state.triggered.truncate(1024);
    state.fired_once.truncate(1024);
    if state.snoozed.len() > 1024 {
        state.snoozed.clear();
    }
    state
}

impl AlertRuntimeState {
    /// Remaining snooze time for `key` in whole minutes (rounded up), or `None` when not snoozed.
    pub fn snoozed_minutes(&self, key: &str, now_ms: u64) -> Option<u64> {
        let until = *self.snoozed.get(key)?;
        if until <= now_ms {
            return None;
        }
        Some((until - now_ms).div_ceil(60_000))
    }

    pub fn is_fired_once(&self, key: &str) -> bool {
        self.fired_once.iter().any(|k| k == key)
    }
}

/// Formats a Unix-millisecond timestamp as `MM-DD HH:MM` in the device's local timezone.
///
/// Falls back to UTC only when the platform local offset cannot be resolved.
pub fn format_timestamp(timestamp_ms: u64) -> String {
    let Some(utc) = chrono::DateTime::from_timestamp_millis(timestamp_ms.min(i64::MAX as u64) as i64) else {
        return String::from("--");
    };
    utc.with_timezone(&chrono::Local)
        .format("%m-%d %H:%M")
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timestamp_formats_in_local_timezone() {
        // 2027-01-02T06:20:00Z renders as civil time in the host's local offset.
        let ms = 1_798_870_800_000u64;
        let expected = chrono::DateTime::from_timestamp_millis(ms as i64)
            .unwrap()
            .with_timezone(&chrono::Local)
            .format("%m-%d %H:%M")
            .to_string();
        assert_eq!(format_timestamp(ms), expected);
        assert_eq!(format_timestamp(0).len(), 11);
        assert_eq!(&format_timestamp(0)[2..3], "-");
        assert_eq!(&format_timestamp(0)[8..9], ":");
        // Sub-second milliseconds truncate rather than round into the next minute.
        assert_eq!(format_timestamp(59_999), format_timestamp(0));
    }

    #[test]
    fn snooze_minutes_round_up_and_expire() {
        let mut state = AlertRuntimeState::default();
        state.snoozed.insert("1|2".to_string(), 1_000_000);
        assert_eq!(state.snoozed_minutes("1|2", 400_000), Some(10));
        assert_eq!(state.snoozed_minutes("1|2", 400_001), Some(10));
        assert_eq!(state.snoozed_minutes("1|2", 1_000_000), None);
        assert_eq!(state.snoozed_minutes("9|9", 0), None);
    }

    #[test]
    fn history_round_trip() {
        let dir = std::env::temp_dir().join(format!("rust-market-history-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        // history_path uses the global market dir; test serialization directly instead.
        let entries = vec![AlertHistoryEntry {
            symbol: "BTCUSD".to_string(),
            kind: AlertKind::Percent,
            condition: Condition::Above,
            target: 2.5,
            baseline: 100.0,
            trigger_price: 102.6,
            timestamp: 1234,
            once: true,
            message: "BTCUSD up 2.5%".to_string(),
        }];
        let text = serde_json::to_string(&entries).unwrap();
        let parsed: Vec<AlertHistoryEntry> = serde_json::from_str(&text).unwrap();
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].kind, AlertKind::Percent);
        assert_eq!(parsed[0].condition, Condition::Above);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
