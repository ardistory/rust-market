//! Biquote.io API client for market data
//!
//! Uses unauthenticated REST endpoints:
//! - REST: GET /api/latest?symbols=X&symbols=Y
//! - REST: GET /api/{symbol}/ohlc?interval=1h&limit=48
//! - REST: GET /api/symbols?quotedWithinDays=7

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// One entry of the biquote symbol catalogue.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SymbolMeta {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub exchange: String,
    #[serde(rename = "type", default)]
    pub kind: String,
    #[serde(default = "default_digits")]
    pub digits: usize,
    #[serde(default)]
    pub has_data: bool,
    #[serde(default = "default_true")]
    pub is_active: bool,
}

fn default_digits() -> usize {
    2
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct SymbolCache {
    fetched_at: u64,
    symbols: Vec<SymbolMeta>,
}

const CACHE_TTL_SECS: u64 = 24 * 60 * 60;
const MAX_SYMBOLS: usize = 5000;
const MAX_BARS: usize = 1000;

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Reads the cached catalogue; the flag is true when it is stale and should be refreshed.
pub fn load_symbol_cache() -> Option<(Vec<SymbolMeta>, bool)> {
    let text = std::fs::read_to_string(crate::config::symbol_cache_path()).ok()?;
    let cache: SymbolCache = serde_json::from_str(&text).ok()?;
    if cache.symbols.is_empty() {
        return None;
    }
    let mut symbols = cache.symbols;
    sort_catalogue(&mut symbols);
    let stale = unix_now().saturating_sub(cache.fetched_at) > CACHE_TTL_SECS;
    Some((symbols, stale))
}

fn save_symbol_cache(symbols: &[SymbolMeta]) {
    let path = crate::config::symbol_cache_path();
    let cache = SymbolCache { fetched_at: unix_now(), symbols: symbols.to_vec() };
    if let Ok(text) = serde_json::to_string(&cache) {
        if let Err(error) = crate::config::atomic_write(&path, text.as_bytes()) {
            eprintln!("rust-market: could not save symbol cache: {error}");
        }
    }
}

/// Sorts by symbol name so the catalogue can be binary searched.
pub fn sort_catalogue(symbols: &mut [SymbolMeta]) {
    symbols.sort_by(|a, b| a.name.cmp(&b.name));
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Quote {
    pub symbol: String,
    pub bid: f64,
    pub ask: f64,
    pub mid: f64,
    pub spread: f64,
    pub last: f64,
    pub volume: f64,
    pub high: f64,
    pub low: f64,
    pub direction: String,
    pub timestamp: String,
    pub source: String,
    pub market_state: String,
    pub stale: bool,
    pub quote_age_seconds: u64,
    pub last_quote_at: String,
    #[serde(default)]
    pub day_diff_percent: f64,
    #[serde(default)]
    pub description: String,
}

impl Quote {
    pub fn is_live(&self) -> bool {
        self.market_state == "open" && !self.stale
    }

    pub fn price(&self) -> f64 {
        self.mid
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OhlcBar {
    #[serde(alias = "openTime")]
    pub open_time: String,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub volume: f64,
    pub tick_volume: u64,
    pub is_open: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct OhlcResponse {
    pub symbol: String,
    pub interval: String,
    pub bars: Vec<OhlcBar>,
}

#[derive(Debug, Clone)]
pub struct BiquoteClient {
    agent: ureq::Agent,
    base_url: String,
    symbols: Vec<String>,
}

impl BiquoteClient {
    pub fn new(symbols: Vec<String>) -> Self {
        let config = ureq::Agent::config_builder()
            .timeout_global(Some(std::time::Duration::from_secs(12)))
            .build();
        Self {
            agent: ureq::Agent::new_with_config(config),
            base_url: "https://biquote.io".to_string(),
            symbols,
        }
    }

    pub fn fetch_latest(&self) -> Result<HashMap<String, Quote>, Box<dyn std::error::Error>> {
        if self.symbols.is_empty() {
            return Ok(HashMap::new());
        }
        let params: Vec<String> = self
            .symbols
            .iter()
            .map(|s| format!("symbols={}", s))
            .collect();
        let url = format!("{}/api/latest?{}", self.base_url, params.join("&"));

        let mut resp = self.agent.get(&url).call()?;
        let status = resp.status();

        if status.is_success() {
            let maps: HashMap<String, Quote> = resp.body_mut().read_json()?;
            Ok(maps)
        } else {
            Err(format!("HTTP error {}", status).into())
        }
    }

    pub fn fetch_ohlc(
        &self,
        symbol: &str,
        interval: &str,
        limit: usize,
    ) -> Result<Vec<OhlcBar>, Box<dyn std::error::Error>> {
        let url = format!(
            "{}/api/{}/ohlc?interval={}&limit={}",
            self.base_url, symbol, interval, limit
        );

        let mut resp = self.agent.get(&url).call()?;

        if resp.status().is_success() {
            let result: OhlcResponse = resp.body_mut().read_json()?;
            let mut bars = result.bars;
            // Bars arrive newest-first; reverse for charting oldest-first, then drop non-finite
            // candles and keep only the requested window.
            bars.reverse();
            bars.retain(|b| {
                b.open.is_finite()
                    && b.high.is_finite()
                    && b.low.is_finite()
                    && b.close.is_finite()
            });
            let cap = limit.clamp(1, MAX_BARS);
            if bars.len() > cap {
                bars.drain(..bars.len() - cap);
            }
            Ok(bars)
        } else {
            Err(format!("HTTP error {}", resp.status()).into())
        }
    }

    /// Downloads the symbol catalogue (symbols quoted in the last 7 days) and updates the cache.
    pub fn fetch_symbols(&self) -> Result<Vec<SymbolMeta>, Box<dyn std::error::Error>> {
        let url = format!("{}/api/symbols?quotedWithinDays=7", self.base_url);
        let mut resp = self.agent.get(&url).call()?;
        if !resp.status().is_success() {
            return Err(format!("HTTP error {}", resp.status()).into());
        }
        let raw: Vec<SymbolMeta> = resp.body_mut().read_json()?;
        let mut symbols: Vec<SymbolMeta> = raw
            .into_iter()
            .filter_map(|mut meta| {
                let name = meta.name.trim().to_ascii_uppercase();
                if name.is_empty() || !meta.is_active {
                    return None;
                }
                meta.name = name;
                meta.digits = meta.digits.min(8);
                meta.description = meta.description.trim().to_string();
                Some(meta)
            })
            .take(MAX_SYMBOLS)
            .collect();
        symbols.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.description.cmp(&b.description)));
        symbols.dedup_by(|a, b| a.name == b.name);
        if !symbols.is_empty() {
            save_symbol_cache(&symbols);
        }
        Ok(symbols)
    }
}
