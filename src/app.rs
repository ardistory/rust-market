//! Main app state and UI

use cpui::{
    Appearance, App, AppControl, BaseColor, Color, IconName, Sizing, Theme, Ui, Waker,
};
#[cfg(not(target_os = "android"))]
use cpui::{FileDialog, FileDialogOutcome};
use std::collections::HashMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Arc, Mutex, Once};
use std::time::{Duration, Instant};

use crate::alert::Condition;
use crate::biquote::{self, BiquoteClient, OhlcBar, Quote, SymbolMeta};
use crate::chart;
use crate::config::{
    self, Alert as ConfigAlert, ChartStyle, Condition as ConfigCondition, Config, RingtoneMeta,
    MAX_WATCHLIST,
};
use crate::waveform::{self, TrimPart};

const QUOTE_REFRESH: Duration = Duration::from_secs(15);
const HISTORY_REFRESH: Duration = Duration::from_secs(300);
const HISTORY_BARS: usize = 48;
const DETAIL_BARS: usize = 96;
const RINGTONE_POLL: Duration = Duration::from_millis(700);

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

const DURATION_OPTIONS: [(u32, &str); 11] = [
    (5, "5 seconds"),
    (10, "10 seconds"),
    (15, "15 seconds"),
    (20, "20 seconds"),
    (30, "30 seconds"),
    (45, "45 seconds"),
    (60, "1 minute"),
    (90, "1 min 30 s"),
    (120, "2 minutes"),
    (180, "3 minutes"),
    (300, "5 minutes"),
];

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
    M15,
    H1,
    H4,
    D1,
}

impl Interval {
    const ALL: [Interval; 4] = [Interval::M15, Interval::H1, Interval::H4, Interval::D1];

    fn api(self) -> &'static str {
        match self {
            Interval::M15 => "15m",
            Interval::H1 => "1h",
            Interval::H4 => "4h",
            Interval::D1 => "1d",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Interval::M15 => "15m",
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
    add_symbol: usize,
    add_price: String,
    add_condition: ConfigCondition,
    add_error: Option<String>,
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
    #[cfg(not(target_os = "android"))]
    desktop_pick_pending: bool,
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
            add_symbol: 0,
            add_price: String::new(),
            add_condition: ConfigCondition::Above,
            add_error: None,
            toast: None,
            started: false,
            ringtone_meta: None,
            ringtone_checked: None,
            ringtone_key: None,
            waveform_requested: None,
            trim_drag: None,
            trim_grab_offset_ms: 0,
            #[cfg(not(target_os = "android"))]
            desktop_pick_pending: false,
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
}

fn ringtone_key_of(meta: &Option<RingtoneMeta>) -> Option<(String, u64)> {
    meta.as_ref().map(|m| (m.file.clone(), m.attached_at))
}

impl AppState {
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

    fn ui_pass(&mut self, ui: &mut Ui<'_>) {
        let waker = ui.waker();

        if !self.started {
            self.started = true;
            self.config = Config::load();
            self.alerts = self.config.alerts.clone();
            if let Some((cached, stale)) = biquote::load_symbol_cache() {
                let mut s = self.shared.lock().unwrap_or_else(|e| e.into_inner());
                s.catalogue = cached;
                s.catalogue_rev += 1;
                s.catalogue_stale = stale;
            }
            self.ringtone_meta = config::load_ringtone_meta();
            self.ringtone_key = ringtone_key_of(&self.ringtone_meta);
            self.ringtone_checked = Some(Instant::now());
            self.request_waveform_if_needed();
            self.spawn_catalogue_refresh(waker.clone(), false);
            self.spawn_fetch(waker.clone(), true);
        }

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

        #[cfg(not(target_os = "android"))]
        if self.desktop_pick_pending {
            let outcome = ui.file_dialog_outcome("ringtone-pick").map(|outcome| match outcome {
                FileDialogOutcome::Chosen(paths) => Some(paths.to_vec()),
                _ => None,
            });
            if let Some(chosen) = outcome {
                self.desktop_pick_pending = false;
                if let Some(src) = chosen.and_then(|paths| paths.into_iter().next()) {
                    match config::import_ringtone(&src) {
                        Some(meta) => {
                            self.ringtone_meta = Some(meta);
                            self.toast = Some("Ringtone attached".to_string());
                        }
                        None => self.toast = Some("Could not copy the chosen audio file".to_string()),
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
        self.add_alert_drawer(ui);
        self.add_pair_drawer(ui, &waker);
        self.settings_drawer(ui);
        self.remove_pair_dialog(ui, &waker);

        if let Some(msg) = self.toast.take() {
            ui.toast(msg).success();
        }

        // Periodic refresh (every 15 seconds)
        let should_refresh = {
            let s = self.shared.lock().unwrap_or_else(|e| e.into_inner());
            !s.loading && s.last_fetch.map_or(true, |t| t.elapsed() > QUOTE_REFRESH)
        };
        if should_refresh {
            self.spawn_fetch(waker, false);
        }
    }

    fn update_pass(&mut self, app: &mut AppControl<'_>) {
        let waker = app.waker();
        let should_refresh = {
            let s = self.shared.lock().unwrap_or_else(|e| e.into_inner());
            !s.loading && s.last_fetch.map_or(true, |t| t.elapsed() > QUOTE_REFRESH)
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
        let theme = ui.theme();
        let is_dark = theme.is_dark();
        let alert_count = self.alerts.len();

        ui.scroll().fill().children(|ui| {
            ui.column().w_fill().p(16).gap(14).children(|ui| {
                // Header
                ui.row().w_fill().items_center().gap(8).children(|ui| {
                    ui.column().gap(2).children(|ui| {
                        ui.text("Rust Market").text_size(22).font_bold();
                        ui.text("Live quotes & price alerts").text_sm().muted();
                    });
                    ui.spacer();
                    if ui.button("Refresh").icon(IconName::Refresh).icon_only().ghost().clicked() {
                        self.spawn_fetch(waker.clone(), true);
                    }
                    if ui.button("Settings").icon(IconName::Settings).icon_only().ghost().clicked() {
                        ui.open_dialog("settings");
                    }
                    let theme_icon = if is_dark { IconName::Sun } else { IconName::Moon };
                    if ui.button("Theme").icon(theme_icon).icon_only().ghost().clicked() {
                        let next = if is_dark { Appearance::Light } else { Appearance::Dark };
                        ui.set_appearance(next);
                    }
                });

                // Section picker
                ui.segmented(&mut self.tab).w_fill().aria_label("Sections").children(|group| {
                    group.item(Tab::Market, "Market");
                    let alerts = group.item(Tab::Alerts, "Alerts");
                    if alert_count > 0 {
                        alerts.badge(alert_count);
                    }
                });

                if let Some(err) = error {
                    ui.alert(format!("Failed to fetch quotes: {err}")).danger();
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
                    .placeholder("Search watchlist")
                    .icon(IconName::Search)
                    .clearable()
                    .w_fill();
                if ui.button("Add pair").icon(IconName::Plus).outline().clicked() {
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
                        ui.text("Your watchlist is empty").font_semibold();
                        ui.text("Add pairs from the biquote catalogue to start tracking prices.")
                            .text_sm()
                            .muted();
                        if ui.button("Add pair").icon(IconName::Plus).primary().clicked() {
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
                        ui.text(format!("No pairs match \"{}\"", self.search.trim())).font_semibold();
                        ui.text("Try another symbol or add a new pair to your watchlist.")
                            .text_sm()
                            .muted();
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
                                ui.badge("LIVE").success();
                            } else {
                                ui.badge("CLOSED");
                            }
                        }
                        if ui
                            .button("Remove from watchlist")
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
                    let change = quote.map(|q| q.day_diff_percent).filter(|p| p.is_finite()).unwrap_or(0.0);
                    ui.row().w_fill().items_center().gap(8).children(|ui| {
                        ui.column().gap(2).children(|ui| {
                            let price_text = quote
                                .map(|q| chart::format_price(q.mid, view.decimals))
                                .unwrap_or_else(|| "—".to_string());
                            ui.text(price_text).text_size(24).font_bold().tabular_nums(true).mono();
                            if let Some(q) = quote {
                                ui.text(format!(
                                    "Bid {}  Ask {}",
                                    chart::format_price(q.bid, view.decimals),
                                    chart::format_price(q.ask, view.decimals)
                                ))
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
                                ui.text("Chart unavailable").text_sm().muted();
                            });
                        }
                    }

                    // Footer: range caption and alert shortcut
                    ui.row().w_fill().items_center().gap(8).children(|ui| {
                        ui.text(format!("1H · {} candles", HISTORY_BARS)).text_size(10).muted();
                        ui.spacer();
                        if ui.button("Alert").icon(IconName::Bell).small().outline().clicked() {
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
        let mut remove_idx: Option<usize> = None;
        let mut open_add = false;
        let t = ui.theme();
        let catalogue = &self.catalogue;

        ui.column().w_fill().gap(10).children(|ui| {
            ui.row().w_fill().items_center().children(|ui| {
                let count = self.alerts.len();
                let label = if count == 1 { "1 alert".to_string() } else { format!("{count} alerts") };
                ui.text(label).font_semibold();
                ui.spacer();
                if ui.button("Add Alert").icon(IconName::Plus).primary().small().clicked() {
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
                        ui.text("No price alerts yet").font_semibold();
                        ui.text("Tap the bell on a market card, or create one here.")
                            .text_sm()
                            .muted();
                        if ui.button("Create Alert").icon(IconName::Plus).primary().clicked() {
                            open_add = true;
                        }
                    });
            } else {
                for (i, alert) in self.alerts.iter().enumerate() {
                    let view = symbol_view(&alert.symbol, catalogue);
                    let decimals = alert_decimals(alert, catalogue);
                    ui.column()
                        .w_fill()
                        .p(12)
                        .gap(4)
                        .bg(t.surface)
                        .border(1, t.border)
                        .rounded(t.radius_lg)
                        .children(|ui| {
                            ui.row().w_fill().items_center().gap(8).children(|ui| {
                                ui.text(alert.symbol.as_str()).font_bold();
                                ui.text(format!(
                                    "{} {}",
                                    alert.condition,
                                    chart::format_price(alert.price, decimals)
                                ))
                                .text_sm()
                                .mono()
                                .muted();
                                ui.spacer();
                                if alert.triggered {
                                    ui.badge("Triggered").success();
                                } else {
                                    ui.badge("Watching").warning();
                                }
                                if ui
                                    .button("Delete")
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
                            ui.text(format!("{} · {}", view.code, view.name)).text_size(10).muted();
                        });
                }
            }
        });

        if open_add {
            self.open_default_alert(quotes, ui);
        }

        if let Some(i) = remove_idx {
            if i < self.alerts.len() {
                self.alerts.remove(i);
                self.config.alerts = self.alerts.clone();
                self.config.save();
                self.toast = Some("Alert removed".to_string());
            }
        }
    }

    fn detail_drawer(&mut self, ui: &mut Ui<'_>, quotes: &HashMap<String, Quote>, waker: &Waker) {
        let Some(code) = self.detail_symbol.clone() else {
            return;
        };
        let view = symbol_view(&code, &self.catalogue);
        let t = ui.theme();
        let mut requested_interval: Option<Interval> = None;
        let mut open_alert = false;
        let mut open_chart_alert: Option<f64> = None;

        ui.drawer("detail")
            .title(format!("{} · {}", view.code, view.name))
            .children(|ui| {
                let detail = { self.shared.lock().unwrap_or_else(|e| e.into_inner()).detail.clone() };
                let quote = quotes.get(&view.code);

                // Price header
                ui.row().w_fill().items_center().gap(8).children(|ui| {
                    ui.text(
                        quote
                            .map(|q| chart::format_price(q.mid, view.decimals))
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
                            ui.badge("LIVE").success();
                        } else {
                            ui.badge("CLOSED");
                        }
                    }
                });

                // Day statistics
                if let Some(q) = quote {
                    ui.grid(140).w_fill().gap(8).children(|ui| {
                        let stats = [
                            ("Day High", chart::format_price(q.high, view.decimals)),
                            ("Day Low", chart::format_price(q.low, view.decimals)),
                            ("Bid", chart::format_price(q.bid, view.decimals)),
                            ("Ask", chart::format_price(q.ask, view.decimals)),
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
                    .aria_label("Chart interval")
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
                    ui.text("Chart style").text_sm().muted();
                    ui.spacer();
                    ui.segmented(&mut chart_style).aria_label("Chart style").children(|group| {
                        group.item(ChartStyle::Area, "Area");
                        group.item(ChartStyle::Candles, "Candles");
                    });
                });
                if chart_style != self.config.chart_style {
                    self.config.chart_style = chart_style;
                    self.config.save();
                }

                // Chart
                match &detail {
                    Some(d) if d.symbol == code && d.interval == self.detail_interval => {
                        if d.bars.len() >= 2 {
                            let bars = &d.bars;
                            let intraday = d.interval.intraday();
                            let mark = self.crosshair;
                            let style = self.config.chart_style;
                            let resp = ui
                                .canvas(Sizing::FILL, 220)
                                .track_pointer()
                                .aria_label("Price chart. Drag to move the crosshair, tap + to set an alert at that price.")
                                .paint(|p| {
                                    chart::price_chart(p, bars, view.decimals, intraday, mark, style)
                                });
                            ui.grab(&resp);
                            let rect = resp.rect();
                            if let Some((px, py)) = ui.pointer() {
                                let lx = px - rect.x;
                                let ly = py - rect.y;
                                if lx >= 0.0 && ly >= 0.0 && lx <= rect.w && ly <= rect.h {
                                    let on_plus = self.crosshair.is_some_and(|m| {
                                        chart::hits_plus(rect.w, rect.h, bars, m.price, lx, ly, style)
                                    });
                                    if resp.clicked() && on_plus {
                                        open_chart_alert =
                                            self.crosshair.map(|m| m.price);
                                    } else if !on_plus
                                        && (resp.pressed() || resp.hovered() || resp.clicked())
                                    {
                                        if let Some(hit) =
                                            chart::hit_test(rect.w, rect.h, bars, lx, ly, style)
                                        {
                                            if self.crosshair != Some(hit) {
                                                self.crosshair = Some(hit);
                                                ui.request_repaint();
                                            }
                                        }
                                    }
                                }
                            }
                            if d.loading {
                                ui.row().w_fill().gap(6).items_center().children(|ui| {
                                    ui.spinner().size(12);
                                    ui.text("Updating…").text_size(10).muted();
                                });
                            }
                        } else if d.loading {
                            ui.column().w_fill().h(220).center().children(|ui| {
                                ui.spinner();
                            });
                        } else if let Some(err) = &d.error {
                            ui.alert(err.clone()).danger();
                        } else {
                            ui.column().w_fill().h(220).center().children(|ui| {
                                ui.text("No chart data").muted();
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
                                ui.text(err.clone()).text_sm().text_color(t.danger);
                            }
                        }
                        if d.bars.len() >= 2 {
                            let first = d.bars.first().map(|b| b.close).unwrap_or(0.0);
                            let last = d.bars.last().map(|b| b.close).unwrap_or(0.0);
                            let change = if first != 0.0 { (last - first) / first * 100.0 } else { 0.0 };
                            ui.row().w_fill().items_center().children(|ui| {
                                ui.text(format!(
                                    "{} · {} {} ({:+.2}%)",
                                    d.interval.label(),
                                    d.bars.len(),
                                    if d.interval.intraday() { "candles" } else { "days" },
                                    change
                                ))
                                .text_size(10)
                                .muted();
                                ui.spacer();
                                ui.text(format!("Close {}", chart::format_price(last, view.decimals)))
                                    .text_size(10)
                                    .muted()
                                    .tabular_nums(true);
                            });
                        }
                    }
                }

                ui.spacer();
                if ui.button("Set price alert").icon(IconName::Bell).primary().w_fill().clicked() {
                    open_alert = true;
                }
            });

        if let Some(interval) = requested_interval {
            self.detail_interval = interval;
            self.crosshair = None;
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

    fn add_alert_drawer(&mut self, ui: &mut Ui<'_>) {
        let t = ui.theme();
        let mut close = false;
        let mut add = false;
        let watchlist = self.config.watchlist.clone();
        let options: Vec<(usize, String)> = watchlist
            .iter()
            .enumerate()
            .map(|(i, code)| {
                let view = symbol_view(code, &self.catalogue);
                (i, format!("{} · {}", view.code, view.name))
            })
            .collect();

        if options.is_empty() {
            ui.drawer("add-alert")
                .title("New Price Alert")
                .children(|ui| {
                    ui.text("Add a pair to your watchlist first, then set an alert for it.")
                        .text_sm()
                        .muted();
                    ui.spacer();
                    if ui.button("Close").ghost().w_fill().clicked() {
                        close = true;
                    }
                });
            if close {
                ui.close_dialog("add-alert");
            }
            return;
        }

        if self.add_symbol >= options.len() {
            self.add_symbol = options.len() - 1;
        }

        ui.drawer("add-alert")
            .title("New Price Alert")
            .description("Get notified when the market crosses your level.")
            .children(|ui| {
                ui.text("Market").text_sm().muted();
                ui.select(&mut self.add_symbol, &options).w_fill();

                ui.text("Target price").text_sm().muted();
                ui.text_input(&mut self.add_price).placeholder("e.g. 50000").w_fill();

                ui.text("Condition").text_sm().muted();
                ui.segmented(&mut self.add_condition).w_fill().children(|group| {
                    group.item(ConfigCondition::Above, "Above");
                    group.item(ConfigCondition::Below, "Below");
                });

                if let Some(err) = &self.add_error {
                    ui.text(err).text_sm().text_color(t.danger);
                }

                ui.spacer();
                ui.row().w_fill().gap(8).children(|ui| {
                    if ui.button("Cancel").ghost().w_fill().clicked() {
                        close = true;
                    }
                    if ui.button("Add Alert").icon(IconName::Plus).primary().w_fill().clicked() {
                        add = true;
                    }
                });
            });

        if close {
            ui.close_dialog("add-alert");
        }
        if add {
            let parsed = self.add_price.trim().replace(',', ".").parse::<f64>();
            match parsed {
                Ok(price) if price > 0.0 && price.is_finite() => {
                    let index = self.add_symbol.min(watchlist.len() - 1);
                    let code = watchlist[index].clone();
                    let view = symbol_view(&code, &self.catalogue);
                    let cond = match self.add_condition {
                        ConfigCondition::Above => Condition::Above,
                        ConfigCondition::Below => Condition::Below,
                    };
                    self.add_alert(&code, price, cond, view.decimals);
                    self.add_error = None;
                    self.toast = Some(format!(
                        "Alert set: {} {} {}",
                        code,
                        self.add_condition,
                        chart::format_price(price, view.decimals)
                    ));
                    ui.close_dialog("add-alert");
                }
                _ => {
                    self.add_error = Some("Enter a valid price.".to_string());
                }
            }
        }
    }

    fn add_pair_drawer(&mut self, ui: &mut Ui<'_>, waker: &Waker) {
        let t = ui.theme();
        let mut add_code: Option<String> = None;
        let mut close = false;
        let mut retry = false;

        let catalogue = &self.catalogue;
        let watchlist = &self.config.watchlist;
        let catalogue_loading = self.catalogue_loading;
        let catalogue_error = self.catalogue_error.clone();
        let notice = self.pair_notice.clone();

        ui.drawer("add-pair")
            .title("Add Pair")
            .description("Pick from the biquote catalogue or type any symbol code.")
            .children(|ui| {
                ui.text_input(&mut self.pair_query)
                    .placeholder("Search symbol or name")
                    .icon(IconName::Search)
                    .clearable()
                    .w_fill();

                if let Some(text) = &notice {
                    ui.text(text.as_str()).text_sm().text_color(t.success);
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
                        ui.text(format!("{code} is already in your watchlist.")).text_sm().muted();
                    } else if !in_catalogue {
                        if ui
                            .button(format!("Add {code} as custom symbol"))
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
                            ui.text("Loading symbol catalogue…").text_sm().muted();
                        });
                    } else {
                        ui.alert(
                            catalogue_error
                                .clone()
                                .unwrap_or_else(|| "Symbol catalogue is not available.".to_string()),
                        )
                        .danger();
                        if ui.button("Retry").icon(IconName::Refresh).outline().small().clicked() {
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
                            format!("{} symbols · {} in watchlist", catalogue.len(), watchlist.len())
                        } else {
                            format!("{} matches", results.len())
                        };
                        ui.text(caption).text_size(10).muted();
                        ui.spacer();
                        if catalogue_loading {
                            ui.spinner().size(10);
                        }
                    });

                    if results.is_empty() {
                        ui.column().w_fill().items_center().p(20).gap(4).children(|ui| {
                            ui.text("No catalogue symbols match").text_sm().font_semibold();
                            ui.text("Type a symbol code above to add it as a custom pair.")
                                .text_size(10)
                                .muted();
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
                                                "Symbol"
                                            } else {
                                                meta.kind.as_str()
                                            };
                                            let subtitle = if meta.description.is_empty()
                                                || meta.description == meta.name
                                            {
                                                format!("{kind} · {} digits", meta.digits)
                                            } else {
                                                format!("{} · {kind}", meta.description)
                                            };
                                            ui.text(ellipsize(&subtitle, 46)).text_size(10).muted();
                                        });
                                        if ui.button("Add").icon(IconName::Plus).small().outline().clicked() {
                                            add_code = Some(meta.name.clone());
                                        }
                                    });
                            });
                    }
                }

                ui.row().w_fill().children(|ui| {
                    if ui.button("Done").outline().w_fill().clicked() {
                        close = true;
                    }
                });
            });

        if close {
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
        let mut close = false;
        let mut pick_requested = false;
        #[cfg_attr(not(target_os = "android"), allow(unused_mut))]
        let mut preview_requested = false;
        #[cfg_attr(not(target_os = "android"), allow(unused_mut))]
        let mut stop_requested = false;

        let meta = self.ringtone_meta.clone();
        let original_style = self.config.chart_style;
        let original_custom = self.config.ringtone.use_custom;
        let original_duration = self.config.ringtone.duration_sec;
        let original_trim_start = self.config.ringtone.trim_start_ms;
        let original_trim_end = self.config.ringtone.trim_end_ms;

        let mut chart_style = original_style;
        let mut use_custom = original_custom;
        let mut duration = original_duration;
        let mut trim_start = original_trim_start;
        let mut trim_end = original_trim_end;
        let mut trim_drag = self.trim_drag;
        let mut trim_grab_offset = self.trim_grab_offset_ms;
        let mut trim_commit = false;

        let mut duration_options: Vec<(u32, String)> = DURATION_OPTIONS
            .iter()
            .map(|(sec, label)| (*sec, (*label).to_string()))
            .collect();
        if !duration_options.iter().any(|(sec, _)| *sec == duration) {
            duration_options.push((duration, format!("{duration} seconds")));
            duration_options.sort_by_key(|(sec, _)| *sec);
        }

        let track_ms = meta.as_ref().map(|m| m.duration_ms).unwrap_or(0);
        let peaks: Vec<u8> = meta
            .as_ref()
            .map(|m| m.waveform.clone())
            .unwrap_or_default();
        ui.drawer("settings")
            .title("Settings")
            .description("Chart display and alert ringtone.")
            .children(|ui| {
                ui.text("Chart style").text_sm().muted();
                ui.segmented(&mut chart_style)
                    .w_fill()
                    .aria_label("Chart style")
                    .children(|group| {
                        group.item(ChartStyle::Area, "Area line");
                        group.item(ChartStyle::Candles, "Candlestick");
                    });

                ui.row().w_fill().h(1).bg(t.border).children(|_| {});

                ui.text("Alert ringtone").text_sm().font_semibold().muted();

                ui.text("Sound").text_sm().muted();
                ui.segmented(&mut use_custom)
                    .w_fill()
                    .aria_label("Ringtone source")
                    .children(|group| {
                        group.item(false, "System default");
                        group.item(true, "Custom track");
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
                                                format!("Length {}", format_track_length(m.duration_ms))
                                            } else {
                                                "Audio file attached".to_string()
                                            };
                                            ui.text(detail).text_size(10).muted();
                                        }
                                        None => {
                                            ui.text("No audio file attached").text_sm().font_semibold();
                                            ui.text("Attach a music file to use as the alert sound.")
                                                .text_size(10)
                                                .muted();
                                        }
                                    }
                                });
                            });
                            if ui
                                .button(if meta.is_some() { "Change audio file" } else { "Choose audio file" })
                                .icon(IconName::FileAudio)
                                .outline()
                                .w_fill()
                                .clicked()
                            {
                                pick_requested = true;
                            }
                        });

                    if track_ms > 0 {
                        ui.text("Trim clip").text_sm().muted();
                        let peaks_for_draw = peaks.clone();
                        let resp = ui
                            .canvas(Sizing::FILL, 104)
                            .track_pointer()
                            .aria_label("Ringtone trim waveform. Drag the start and end handles or slide the highlighted clip.")
                            .paint(|p| {
                                let (s, e) = waveform::effective_range(track_ms, trim_start, trim_end);
                                waveform::draw(p, track_ms, &peaks_for_draw, s, e, trim_drag);
                            });
                        ui.grab(&resp);
                        let rect = resp.rect();
                        if resp.pressed() {
                            if let Some((px, _)) = ui.pointer() {
                                let lx = px - rect.x;
                                let pointer_ms =
                                    waveform::x_to_ms(rect.w, track_ms, lx.clamp(0.0, rect.w));
                                let (eff_start, eff_end) =
                                    waveform::effective_range(track_ms, trim_start, trim_end);
                                let (part, offset) = if let Some(part) = trim_drag {
                                    (part, trim_grab_offset)
                                } else {
                                    let (part, direct) =
                                        waveform::grab_at(rect.w, track_ms, eff_start, eff_end, lx);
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

                        let (eff_start, eff_end) =
                            waveform::effective_range(track_ms, trim_start, trim_end);
                        ui.row().w_fill().items_center().gap(8).children(|ui| {
                            ui.column().gap(1).children(|ui| {
                                ui.text("Start").text_size(10).muted();
                                ui.text(format_ms(eff_start))
                                    .text_sm()
                                    .font_semibold()
                                    .tabular_nums(true)
                                    .mono();
                            });
                            ui.column().gap(1).children(|ui| {
                                ui.text("Clip").text_size(10).muted();
                                ui.text(format_ms(eff_end.saturating_sub(eff_start)))
                                    .text_sm()
                                    .font_semibold()
                                    .tabular_nums(true)
                                    .mono()
                                    .text_color(t.accent);
                            });
                            ui.spacer();
                            ui.column().gap(1).children(|ui| {
                                ui.text("End").text_size(10).muted();
                                ui.text(format_ms(eff_end))
                                    .text_sm()
                                    .font_semibold()
                                    .tabular_nums(true)
                                    .mono();
                            });
                        });
                        ui.text("Drag the handles to trim the clip, or slide the highlighted window. The clip loops while an alert rings.")
                            .text_size(10)
                            .muted();
                    } else {
                        ui.text("Attach an audio file to trim its waveform.")
                            .text_size(10)
                            .muted();
                    }
                }

                ui.text("Ring duration").text_sm().muted();
                ui.select(&mut duration, &duration_options).w_fill();
                if use_custom {
                    ui.text("How long the alert rings before stopping. The trimmed clip loops for this duration.")
                        .text_size(10)
                        .muted();
                } else {
                    ui.text("Alerts ring with the device's default ringtone.")
                        .text_size(10)
                        .muted();
                }

                #[cfg(target_os = "android")]
                ui.row().w_fill().gap(8).children(|ui| {
                    if ui.button("Preview").icon(IconName::Play).primary().w_fill().clicked() {
                        preview_requested = true;
                    }
                    if ui.button("Stop").icon(IconName::Stop).outline().clicked() {
                        stop_requested = true;
                    }
                });

                #[cfg(not(target_os = "android"))]
                ui.text("Preview playback is available in the Android app.")
                    .text_size(10)
                    .muted();

                ui.spacer();
                if ui.button("Done").outline().w_fill().clicked() {
                    close = true;
                }
            });

        if close {
            ui.close_dialog("settings");
        }

        let mut changed = false;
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
        if (changed && trim_drag.is_none()) || trim_commit {
            self.config.save();
        }

        if pick_requested {
            #[cfg(target_os = "android")]
            {
                if !crate::android::pick_audio() {
                    self.toast = Some("Could not open the audio picker".to_string());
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
                if crate::android::preview_ringtone() {
                    self.toast = Some("Previewing alert ringtone".to_string());
                } else {
                    self.toast = Some("Could not start the ringtone preview".to_string());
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
        if self.config.watchlist.iter().any(|w| w == code) {
            self.pair_notice = Some(format!("{code} is already in your watchlist"));
            return;
        }
        if self.config.watchlist.len() >= MAX_WATCHLIST {
            self.pair_notice = Some(format!("Watchlist is full ({MAX_WATCHLIST} pairs max)"));
            self.toast = Some(format!("Watchlist is full ({MAX_WATCHLIST} pairs max)"));
            return;
        }
        self.config.watchlist.push(code.to_string());
        self.config.save();
        self.pair_notice = Some(format!("{code} added to watchlist"));
        self.toast = Some(format!("{code} added to watchlist"));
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
        self.toast = Some(format!("{code} removed from watchlist"));
        if !self.config.watchlist.is_empty() {
            self.spawn_fetch(waker.clone(), false);
        }
        ui.request_repaint();
    }

    fn remove_pair_dialog(&mut self, ui: &mut Ui<'_>, waker: &Waker) {
        let Some(code) = self.pending_remove.clone() else {
            return;
        };
        let view = symbol_view(&code, &self.catalogue);
        let confirmed = ui
            .alert_dialog("remove-pair", "Remove pair?")
            .description(format!(
                "Remove {} · {} from your watchlist? Existing price alerts for this pair are kept.",
                view.code, view.name
            ))
            .cancel("Cancel")
            .confirm("Remove")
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
        if self.config.watchlist.is_empty() {
            self.toast = Some("Add a pair to your watchlist first".to_string());
            return;
        }
        let index = self.config.watchlist.iter().position(|w| w == code).unwrap_or(0);
        let selected = self.config.watchlist[index].clone();
        let view = symbol_view(&selected, &self.catalogue);
        self.add_error = None;
        self.add_symbol = index;
        self.add_price = quotes
            .get(&selected)
            .map(|q| format!("{:.*}", view.decimals, q.mid))
            .unwrap_or_default();
        self.add_condition = ConfigCondition::Above;
        ui.open_dialog("add-alert");
    }

    fn open_default_alert(&mut self, quotes: &HashMap<String, Quote>, ui: &mut Ui<'_>) {
        let Some(first) = self.config.watchlist.first().cloned() else {
            self.toast = Some("Add a pair to your watchlist first".to_string());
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
                                d.error = Some(format!("Failed to fetch chart: {e}"));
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
                        d.error = Some("Failed to fetch chart: unexpected error".to_string());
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
                        s.catalogue_error = Some(format!("Failed to load symbol catalogue: {e}"));
                    }
                }
            }));
            if outcome.is_err() {
                let mut s = shared.lock().unwrap_or_else(|e| e.into_inner());
                s.catalogue_loading = false;
                s.catalogue_error = Some("Failed to load symbol catalogue: unexpected error".to_string());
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
                        s.error = Some(format!("Failed to fetch quotes: {e}"));
                        s.loading = false;
                        s.refresh_queued = false;
                        s.last_fetch = Some(Instant::now());
                        return;
                    }
                }

                // 1H candles per pair for the card sparklines, plus any newly added pairs.
                let (history_due, history_symbols) = {
                    let s = shared.lock().unwrap_or_else(|e| e.into_inner());
                    let due = force_history || s.history_at.map_or(true, |t| t.elapsed() > HISTORY_REFRESH);
                    let list: Vec<String> = if due {
                        symbols.clone()
                    } else {
                        symbols.iter().filter(|sym| !s.history.contains_key(*sym)).cloned().collect()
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
                s.error = Some("Failed to fetch quotes: unexpected error".to_string());
                s.loading = false;
                s.refresh_queued = false;
                s.last_fetch = Some(Instant::now());
            }
            waker.wake();
        });
    }

    fn check_alerts(&mut self, quotes: &HashMap<String, Quote>) {
        let catalogue = &self.catalogue;
        for alert in &mut self.alerts {
            if let Some(quote) = quotes.get(&alert.symbol) {
                let current = quote.price();
                let should_trigger = match alert.condition {
                    ConfigCondition::Above => current > alert.price,
                    ConfigCondition::Below => current < alert.price,
                };
                if should_trigger && !alert.triggered {
                    alert.triggered = true;
                    let decimals = alert_decimals(alert, catalogue);
                    let condition = alert.condition;
                    let symbol = alert.symbol.clone();
                    let price = alert.price;
                    self.toast = Some(format!(
                        "ALERT: {} crossed {} {}",
                        symbol,
                        condition,
                        chart::format_price(price, decimals)
                    ));
                } else if !should_trigger && alert.triggered {
                    alert.triggered = false;
                }
            }
        }
    }

    fn add_alert(&mut self, symbol: &str, price: f64, condition: Condition, decimals: usize) {
        let cond = match condition {
            Condition::Above => ConfigCondition::Above,
            Condition::Below => ConfigCondition::Below,
        };
        let mut alert = ConfigAlert::new(symbol, price, cond);
        alert.decimals = Some(decimals);
        self.alerts.push(alert);
        self.config.alerts = self.alerts.clone();
        self.config.save();
    }
}
