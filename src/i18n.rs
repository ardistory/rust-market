//! UI localization (English and Bahasa Indonesia).
//!
//! `Language::System` resolves from the device locale (`in`/`id` -> Bahasa, everything else ->
//! English). The Android monitor service mirrors this choice in `L10n.java`.

use crate::config::Language;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    En,
    Id,
}

impl Lang {
    pub fn resolve(setting: Language) -> Lang {
        match setting {
            Language::English => Lang::En,
            Language::Bahasa => Lang::Id,
            Language::System => {
                for tag in cpui::preferred_languages() {
                    let tag = tag.to_ascii_lowercase();
                    if tag == "id" || tag.starts_with("id-") || tag == "in" || tag.starts_with("in-")
                    {
                        return Lang::Id;
                    }
                }
                Lang::En
            }
        }
    }

    pub fn strings(self) -> &'static Strings {
        match self {
            Lang::En => &EN,
            Lang::Id => &ID,
        }
    }

    pub fn alert_count(self, n: usize) -> String {
        match self {
            Lang::En => {
                if n == 1 {
                    "1 alert".to_string()
                } else {
                    format!("{n} alerts")
                }
            }
            Lang::Id => format!("{n} alert"),
        }
    }

    pub fn snoozed_label(self, mins: u64) -> String {
        match self {
            Lang::En => format!("Snoozed {mins}m"),
            Lang::Id => format!("Ditunda {mins} mnt"),
        }
    }

    pub fn already_in_watchlist(self, code: &str) -> String {
        match self {
            Lang::En => format!("{code} is already in your watchlist."),
            Lang::Id => format!("{code} sudah ada di watchlist kamu."),
        }
    }

    pub fn add_custom_symbol(self, code: &str) -> String {
        match self {
            Lang::En => format!("Add {code} as custom symbol"),
            Lang::Id => format!("Tambah {code} sebagai simbol kustom"),
        }
    }

    pub fn symbols_caption(self, total: usize, watch: usize) -> String {
        match self {
            Lang::En => format!("{total} symbols · {watch} in watchlist"),
            Lang::Id => format!("{total} simbol · {watch} di watchlist"),
        }
    }

    pub fn matches_caption(self, n: usize) -> String {
        match self {
            Lang::En => format!("{n} matches"),
            Lang::Id => format!("{n} hasil"),
        }
    }

    pub fn duration_option(self, sec: u32) -> String {
        match self {
            Lang::En => match sec {
                5 => "5 seconds".to_string(),
                10 => "10 seconds".to_string(),
                15 => "15 seconds".to_string(),
                20 => "20 seconds".to_string(),
                30 => "30 seconds".to_string(),
                45 => "45 seconds".to_string(),
                60 => "1 minute".to_string(),
                90 => "1 min 30 s".to_string(),
                120 => "2 minutes".to_string(),
                180 => "3 minutes".to_string(),
                300 => "5 minutes".to_string(),
                other => format!("{other} seconds"),
            },
            Lang::Id => match sec {
                5 => "5 detik".to_string(),
                10 => "10 detik".to_string(),
                15 => "15 detik".to_string(),
                20 => "20 detik".to_string(),
                30 => "30 detik".to_string(),
                45 => "45 detik".to_string(),
                60 => "1 menit".to_string(),
                90 => "1 menit 30 dtk".to_string(),
                120 => "2 menit".to_string(),
                180 => "3 menit".to_string(),
                300 => "5 menit".to_string(),
                other => format!("{other} detik"),
            },
        }
    }

    pub fn added_to_watchlist(self, code: &str) -> String {
        match self {
            Lang::En => format!("{code} added to watchlist"),
            Lang::Id => format!("{code} ditambahkan ke watchlist"),
        }
    }

    pub fn removed_from_watchlist(self, code: &str) -> String {
        match self {
            Lang::En => format!("{code} removed from watchlist"),
            Lang::Id => format!("{code} dihapus dari watchlist"),
        }
    }

    pub fn watchlist_full(self, max: usize) -> String {
        match self {
            Lang::En => format!("Watchlist is full ({max} pairs max)"),
            Lang::Id => format!("Watchlist penuh (maksimal {max} pair)"),
        }
    }

    pub fn remove_pair_desc(self, code: &str, name: &str) -> String {
        match self {
            Lang::En => format!(
                "Remove {code} · {name} from your watchlist? Existing price alerts for this pair are kept."
            ),
            Lang::Id => format!(
                "Hapus {code} · {name} dari watchlist? Alert harga yang sudah ada untuk pair ini tetap disimpan."
            ),
        }
    }

    pub fn alert_percent_label(self, pct: f64) -> String {
        match self {
            Lang::En => format!("{pct:.2}%"),
            Lang::Id => format!("{pct:.2}%"),
        }
    }

    pub fn alert_set_toast(self, code: &str, condition: &str, target: &str) -> String {
        match self {
            Lang::En => format!("Alert set: {code} {condition} {target}"),
            Lang::Id => format!("Alert dibuat: {code} {condition} {target}"),
        }
    }

    pub fn alert_set_percent_toast(self, code: &str, condition: &str, pct: f64) -> String {
        match self {
            Lang::En => format!("Alert set: {code} {condition} {pct:.2}%"),
            Lang::Id => format!("Alert dibuat: {code} {condition} {pct:.2}%"),
        }
    }

    pub fn desktop_alert_toast(
        self,
        symbol: &str,
        kind_percent: bool,
        condition: &str,
        target: &str,
    ) -> String {
        match self {
            Lang::En => {
                if kind_percent {
                    format!("ALERT: {symbol} {condition} {target}%")
                } else {
                    format!("ALERT: {symbol} crossed {condition} {target}")
                }
            }
            Lang::Id => {
                if kind_percent {
                    format!("ALERT: {symbol} {condition} {target}%")
                } else {
                    format!("ALERT: {symbol} melewati {condition} {target}")
                }
            }
        }
    }
}

pub struct Strings {
    // Header and tabs
    pub app_subtitle: &'static str,
    pub refresh: &'static str,
    pub settings: &'static str,
    pub theme: &'static str,
    pub sections: &'static str,
    pub market: &'static str,
    pub alerts: &'static str,
    pub fetch_failed: &'static str,

    // Market tab
    pub search_watchlist: &'static str,
    pub add_pair: &'static str,
    pub empty_watchlist_title: &'static str,
    pub empty_watchlist_body: &'static str,
    pub no_pairs_match: &'static str,
    pub no_pairs_match_body: &'static str,
    pub badge_live: &'static str,
    pub badge_closed: &'static str,
    pub remove_from_watchlist: &'static str,
    pub bid_ask: &'static str,
    pub chart_unavailable: &'static str,
    pub candles_caption: &'static str,
    pub alert_button: &'static str,

    // Alerts tab and history
    pub add_alert: &'static str,
    pub no_alerts_title: &'static str,
    pub no_alerts_body: &'static str,
    pub create_alert: &'static str,
    pub triggered_badge: &'static str,
    pub watching_badge: &'static str,
    pub delete: &'static str,
    pub edit: &'static str,
    pub once_badge: &'static str,
    pub percent_badge: &'static str,
    pub history_title: &'static str,
    pub clear_history: &'static str,
    pub history_empty: &'static str,
    pub history_fired: &'static str,

    // Detail drawer / chart
    pub day_high: &'static str,
    pub day_low: &'static str,
    pub bid: &'static str,
    pub ask: &'static str,
    pub chart_interval_aria: &'static str,
    pub chart_style: &'static str,
    pub style_area: &'static str,
    pub style_candles: &'static str,
    pub chart_aria: &'static str,
    pub updating: &'static str,
    pub no_chart_data: &'static str,
    pub set_price_alert: &'static str,
    pub candles_word: &'static str,
    pub days_word: &'static str,
    pub close_label: &'static str,
    pub ma_toggle: &'static str,
    pub rsi_toggle: &'static str,
    pub zoom_in: &'static str,
    pub zoom_out: &'static str,
    pub reset_zoom: &'static str,
    pub pan_toggle: &'static str,
    pub chart_hint: &'static str,
    pub chart_fetch_failed: &'static str,

    // Add/edit alert drawer
    pub new_price_alert: &'static str,
    pub edit_alert: &'static str,
    pub alert_drawer_desc: &'static str,
    pub market_label: &'static str,
    pub target_price: &'static str,
    pub change_percent: &'static str,
    pub price_placeholder: &'static str,
    pub percent_placeholder: &'static str,
    pub condition_label: &'static str,
    pub above: &'static str,
    pub below: &'static str,
    pub kind_price: &'static str,
    pub kind_percent: &'static str,
    pub once_label: &'static str,
    pub repeat_label: &'static str,
    pub trigger_label: &'static str,
    pub baseline_label: &'static str,
    pub error_valid_price: &'static str,
    pub error_valid_percent: &'static str,
    pub error_no_baseline: &'static str,
    pub cancel: &'static str,
    pub add_alert_button: &'static str,
    pub save_changes: &'static str,
    pub no_watchlist_alert: &'static str,
    pub close: &'static str,
    pub toast_alert_updated: &'static str,
    pub toast_alert_removed: &'static str,
    pub add_pair_first: &'static str,

    // Add pair drawer
    pub add_pair_desc: &'static str,
    pub search_symbol_name: &'static str,
    pub loading_catalogue: &'static str,
    pub catalogue_unavailable: &'static str,
    pub catalogue_empty: &'static str,
    pub catalogue_failed: &'static str,
    pub retry: &'static str,
    pub no_catalogue_matches: &'static str,
    pub type_custom_hint: &'static str,
    pub add_button: &'static str,
    pub done: &'static str,
    pub symbol_word: &'static str,
    pub digits_word: &'static str,
    pub unexpected_error: &'static str,
    pub remove_pair_title: &'static str,
    pub remove_button: &'static str,

    // Settings
    pub settings_desc: &'static str,
    pub language_label: &'static str,
    pub lang_system: &'static str,
    pub lang_english: &'static str,
    pub lang_bahasa: &'static str,
    pub chart_section: &'static str,
    pub style_area_line: &'static str,
    pub style_candlestick: &'static str,
    pub indicators_label: &'static str,
    pub ma_label: &'static str,
    pub rsi_label: &'static str,
    pub notifications_section: &'static str,
    pub alert_ringtone: &'static str,
    pub sound_label: &'static str,
    pub sound_system: &'static str,
    pub sound_custom: &'static str,
    pub no_audio_attached: &'static str,
    pub attach_music_hint: &'static str,
    pub audio_attached: &'static str,
    pub length_prefix: &'static str,
    pub choose_audio_file: &'static str,
    pub change_audio_file: &'static str,
    pub trim_clip: &'static str,
    pub trim_aria: &'static str,
    pub trim_start: &'static str,
    pub trim_end: &'static str,
    pub trim_clip_word: &'static str,
    pub trim_help: &'static str,
    pub trim_attach_hint: &'static str,
    pub ring_duration: &'static str,
    pub duration_custom_hint: &'static str,
    pub duration_default_hint: &'static str,
    pub preview: &'static str,
    pub stop: &'static str,
    pub preview_desktop_note: &'static str,
    pub vibration_label: &'static str,
    pub vib_default: &'static str,
    pub vib_pulse: &'static str,
    pub vib_long: &'static str,
    pub vib_off: &'static str,
    pub vib_desc: &'static str,
    pub volume_escalation_label: &'static str,
    pub volume_escalation_desc: &'static str,
    pub telegram_title: &'static str,
    pub telegram_enabled: &'static str,
    pub telegram_token_label: &'static str,
    pub telegram_chat_label: &'static str,
    pub telegram_token_placeholder: &'static str,
    pub telegram_chat_placeholder: &'static str,
    pub telegram_test: &'static str,
    pub telegram_testing: &'static str,
    pub telegram_help: &'static str,
    pub telegram_missing: &'static str,
    pub telegram_ok: &'static str,
    pub telegram_failed: &'static str,
    pub telegram_alert_sent: &'static str,
    pub telegram_alert_failed: &'static str,
    pub backup_title: &'static str,
    pub backup_desc: &'static str,
    pub export_backup: &'static str,
    pub import_backup: &'static str,
    pub backup_export_started: &'static str,
    pub backup_import_started: &'static str,
    pub backup_exported: &'static str,
    pub backup_imported: &'static str,
    pub backup_save_failed: &'static str,
    pub backup_import_failed: &'static str,

    // Toasts and picker
    pub ringtone_attached: &'static str,
    pub ringtone_copy_failed: &'static str,
    pub picker_unavailable: &'static str,
    pub previewing_ringtone: &'static str,
    pub preview_failed: &'static str,
    pub alert_prefix: &'static str,
}

pub static EN: Strings = Strings {
    app_subtitle: "Live quotes & price alerts",
    refresh: "Refresh",
    settings: "Settings",
    theme: "Theme",
    sections: "Sections",
    market: "Market",
    alerts: "Alerts",
    fetch_failed: "Failed to fetch quotes",
    search_watchlist: "Search watchlist",
    add_pair: "Add pair",
    empty_watchlist_title: "Your watchlist is empty",
    empty_watchlist_body: "Add pairs from the biquote catalogue to start tracking prices.",
    no_pairs_match: "No pairs match",
    no_pairs_match_body: "Try another symbol or add a new pair to your watchlist.",
    badge_live: "LIVE",
    badge_closed: "CLOSED",
    remove_from_watchlist: "Remove from watchlist",
    bid_ask: "Bid {}  Ask {}",
    chart_unavailable: "Chart unavailable",
    candles_caption: "1H · {} candles",
    alert_button: "Alert",
    add_alert: "Add Alert",
    no_alerts_title: "No price alerts yet",
    no_alerts_body: "Tap the bell on a market card, or create one here.",
    create_alert: "Create Alert",
    triggered_badge: "Triggered",
    watching_badge: "Watching",
    delete: "Delete",
    edit: "Edit",
    once_badge: "Once",
    percent_badge: "Percent",
    history_title: "Alert history",
    clear_history: "Clear",
    history_empty: "Triggered alerts will appear here.",
    history_fired: "Triggered",
    day_high: "Day High",
    day_low: "Day Low",
    bid: "Bid",
    ask: "Ask",
    chart_interval_aria: "Chart interval",
    chart_style: "Chart style",
    style_area: "Area",
    style_candles: "Candles",
    chart_aria: "Price chart. Drag to move the crosshair, tap + to set an alert at that price.",
    updating: "Updating…",
    no_chart_data: "No chart data",
    set_price_alert: "Set price alert",
    candles_word: "candles",
    days_word: "days",
    close_label: "Close",
    ma_toggle: "MA",
    rsi_toggle: "RSI",
    zoom_in: "Zoom in",
    zoom_out: "Zoom out",
    reset_zoom: "Reset zoom",
    pan_toggle: "Pan",
    chart_hint: "Pinch to zoom. Use ◀ ▶ to pan when zoomed in.",
    chart_fetch_failed: "Failed to fetch chart",
    new_price_alert: "New Price Alert",
    edit_alert: "Edit Alert",
    alert_drawer_desc: "Get notified when the market crosses your level.",
    market_label: "Market",
    target_price: "Target price",
    change_percent: "Change (%)",
    price_placeholder: "e.g. 50000",
    percent_placeholder: "e.g. 2.5",
    condition_label: "Condition",
    above: "Above",
    below: "Below",
    kind_price: "Price",
    kind_percent: "Percent",
    once_label: "Once",
    repeat_label: "Repeat",
    trigger_label: "Trigger",
    baseline_label: "Baseline {}",
    error_valid_price: "Enter a valid price.",
    error_valid_percent: "Enter a percentage between 0.01 and 100.",
    error_no_baseline: "Waiting for a live quote to set the baseline.",
    cancel: "Cancel",
    add_alert_button: "Add Alert",
    save_changes: "Save Changes",
    no_watchlist_alert: "Add a pair to your watchlist first, then set an alert for it.",
    close: "Close",
    toast_alert_updated: "Alert updated",
    toast_alert_removed: "Alert removed",
    add_pair_first: "Add a pair to your watchlist first",
    add_pair_desc: "Pick from the biquote catalogue or type any symbol code.",
    search_symbol_name: "Search symbol or name",
    loading_catalogue: "Loading symbol catalogue…",
    catalogue_unavailable: "Symbol catalogue is not available.",
    catalogue_empty: "Symbol catalogue is empty",
    catalogue_failed: "Failed to load symbol catalogue",
    retry: "Retry",
    no_catalogue_matches: "No catalogue symbols match",
    type_custom_hint: "Type a symbol code above to add it as a custom pair.",
    add_button: "Add",
    done: "Done",
    symbol_word: "Symbol",
    digits_word: "digits",
    unexpected_error: "unexpected error",
    remove_pair_title: "Remove pair?",
    remove_button: "Remove",
    settings_desc: "Language, charts, alert sounds, Telegram and backups.",
    language_label: "Language",
    lang_system: "System",
    lang_english: "English",
    lang_bahasa: "Bahasa Indonesia",
    chart_section: "Chart",
    style_area_line: "Area line",
    style_candlestick: "Candlestick",
    indicators_label: "Indicators",
    ma_label: "Moving averages (MA20 / MA50)",
    rsi_label: "RSI (14)",
    notifications_section: "Alerts & notifications",
    alert_ringtone: "Alert ringtone",
    sound_label: "Sound",
    sound_system: "System default",
    sound_custom: "Custom track",
    no_audio_attached: "No audio file attached",
    attach_music_hint: "Attach a music file to use as the alert sound.",
    audio_attached: "Audio file attached",
    length_prefix: "Length",
    choose_audio_file: "Choose audio file",
    change_audio_file: "Change audio file",
    trim_clip: "Trim clip",
    trim_aria: "Ringtone trim waveform. Drag the start and end handles or slide the highlighted clip.",
    trim_start: "Start",
    trim_end: "End",
    trim_clip_word: "Clip",
    trim_help: "Drag the handles to trim the clip, or slide the highlighted window. The clip loops while an alert rings.",
    trim_attach_hint: "Attach an audio file to trim its waveform.",
    ring_duration: "Ring duration",
    duration_custom_hint: "How long the alert rings before stopping. The trimmed clip loops for this duration.",
    duration_default_hint: "Alerts ring with the device's default ringtone.",
    preview: "Preview",
    stop: "Stop",
    preview_desktop_note: "Preview playback is available in the Android app.",
    vibration_label: "Vibration",
    vib_default: "Default",
    vib_pulse: "Pulse",
    vib_long: "Long",
    vib_off: "Off",
    vib_desc: "Vibration pattern used when an alert triggers.",
    volume_escalation_label: "Volume escalation",
    volume_escalation_desc: "Start quietly and ramp the alert ringtone up to full volume.",
    telegram_title: "Telegram",
    telegram_enabled: "Send alerts to Telegram",
    telegram_token_label: "Bot token",
    telegram_chat_label: "Chat ID",
    telegram_token_placeholder: "123456789:AA...",
    telegram_chat_placeholder: "e.g. 123456789",
    telegram_test: "Test message",
    telegram_testing: "Sending…",
    telegram_help: "Create a bot with @BotFather, then send a message to your bot to get the chat ID.",
    telegram_missing: "Enter a bot token and chat ID first.",
    telegram_ok: "Test message sent to Telegram",
    telegram_failed: "Telegram test failed",
    telegram_alert_sent: "Alert sent to Telegram",
    telegram_alert_failed: "Telegram alert failed",
    backup_title: "Backup & restore",
    backup_desc: "Export your watchlist, alerts and settings as a JSON file, or restore from one.",
    export_backup: "Export backup",
    import_backup: "Import backup",
    backup_export_started: "Choose where to save the backup",
    backup_import_started: "Choose a backup file to import",
    backup_exported: "Backup exported",
    backup_imported: "Backup imported",
    backup_save_failed: "Could not export the backup",
    backup_import_failed: "Could not import the backup",
    ringtone_attached: "Ringtone attached",
    ringtone_copy_failed: "Could not copy the chosen audio file",
    picker_unavailable: "Could not open the audio picker",
    previewing_ringtone: "Previewing alert ringtone",
    preview_failed: "Could not start the ringtone preview",
    alert_prefix: "ALERT",
};

pub static ID: Strings = Strings {
    app_subtitle: "Harga live & alert harga",
    refresh: "Muat ulang",
    settings: "Pengaturan",
    theme: "Tema",
    sections: "Bagian",
    market: "Pasar",
    alerts: "Alert",
    fetch_failed: "Gagal mengambil harga",
    search_watchlist: "Cari watchlist",
    add_pair: "Tambah pair",
    empty_watchlist_title: "Watchlist kamu kosong",
    empty_watchlist_body: "Tambahkan pair dari katalog biquote untuk mulai memantau harga.",
    no_pairs_match: "Tidak ada pair yang cocok",
    no_pairs_match_body: "Coba simbol lain atau tambahkan pair baru ke watchlist.",
    badge_live: "LIVE",
    badge_closed: "TUTUP",
    remove_from_watchlist: "Hapus dari watchlist",
    bid_ask: "Bid {}  Ask {}",
    chart_unavailable: "Grafik tidak tersedia",
    candles_caption: "1J · {} candle",
    alert_button: "Alert",
    add_alert: "Tambah Alert",
    no_alerts_title: "Belum ada alert harga",
    no_alerts_body: "Ketuk ikon lonceng di kartu pasar, atau buat alert di sini.",
    create_alert: "Buat Alert",
    triggered_badge: "Terpicu",
    watching_badge: "Memantau",
    delete: "Hapus",
    edit: "Ubah",
    once_badge: "Sekali",
    percent_badge: "Persen",
    history_title: "Riwayat alert",
    clear_history: "Bersihkan",
    history_empty: "Alert yang terpicu akan muncul di sini.",
    history_fired: "Terpicu",
    day_high: "Tertinggi",
    day_low: "Terendah",
    bid: "Bid",
    ask: "Ask",
    chart_interval_aria: "Interval grafik",
    chart_style: "Gaya grafik",
    style_area: "Area",
    style_candles: "Candle",
    chart_aria: "Grafik harga. Geser untuk memindahkan crosshair, ketuk + untuk membuat alert di harga itu.",
    updating: "Memperbarui…",
    no_chart_data: "Tidak ada data grafik",
    set_price_alert: "Buat alert harga",
    candles_word: "candle",
    days_word: "hari",
    close_label: "Tutup",
    ma_toggle: "MA",
    rsi_toggle: "RSI",
    zoom_in: "Perbesar",
    zoom_out: "Perkecil",
    reset_zoom: "Atur ulang zoom",
    pan_toggle: "Geser",
    chart_hint: "Cubit untuk zoom. Pakai ◀ ▶ untuk menggeser saat diperbesar.",
    chart_fetch_failed: "Gagal mengambil grafik",
    new_price_alert: "Alert Harga Baru",
    edit_alert: "Ubah Alert",
    alert_drawer_desc: "Dapatkan notifikasi saat pasar melewati level kamu.",
    market_label: "Pasar",
    target_price: "Harga target",
    change_percent: "Perubahan (%)",
    price_placeholder: "mis. 50000",
    percent_placeholder: "mis. 2.5",
    condition_label: "Kondisi",
    above: "Di atas",
    below: "Di bawah",
    kind_price: "Harga",
    kind_percent: "Persen",
    once_label: "Sekali",
    repeat_label: "Ulangi",
    trigger_label: "Pemicu",
    baseline_label: "Acuan {}",
    error_valid_price: "Masukkan harga yang valid.",
    error_valid_percent: "Masukkan persentase antara 0.01 dan 100.",
    error_no_baseline: "Menunggu harga live untuk menentukan acuan.",
    cancel: "Batal",
    add_alert_button: "Tambah Alert",
    save_changes: "Simpan Perubahan",
    no_watchlist_alert: "Tambahkan pair ke watchlist dulu, lalu buat alert untuknya.",
    close: "Tutup",
    toast_alert_updated: "Alert diperbarui",
    toast_alert_removed: "Alert dihapus",
    add_pair_first: "Tambahkan pair ke watchlist dulu",
    add_pair_desc: "Pilih dari katalog biquote atau ketik kode simbol apa saja.",
    search_symbol_name: "Cari simbol atau nama",
    loading_catalogue: "Memuat katalog simbol…",
    catalogue_unavailable: "Katalog simbol tidak tersedia.",
    catalogue_empty: "Katalog simbol kosong",
    catalogue_failed: "Gagal memuat katalog simbol",
    retry: "Coba lagi",
    no_catalogue_matches: "Tidak ada simbol katalog yang cocok",
    type_custom_hint: "Ketik kode simbol di atas untuk menambahkannya sebagai pair kustom.",
    add_button: "Tambah",
    done: "Selesai",
    symbol_word: "Simbol",
    digits_word: "digit",
    unexpected_error: "kesalahan tak terduga",
    remove_pair_title: "Hapus pair?",
    remove_button: "Hapus",
    settings_desc: "Bahasa, grafik, suara alert, Telegram dan backup.",
    language_label: "Bahasa",
    lang_system: "Sistem",
    lang_english: "English",
    lang_bahasa: "Bahasa Indonesia",
    chart_section: "Grafik",
    style_area_line: "Garis area",
    style_candlestick: "Candlestick",
    indicators_label: "Indikator",
    ma_label: "Moving average (MA20 / MA50)",
    rsi_label: "RSI (14)",
    notifications_section: "Alert & notifikasi",
    alert_ringtone: "Nada dering alert",
    sound_label: "Suara",
    sound_system: "Bawaan sistem",
    sound_custom: "Trek kustom",
    no_audio_attached: "Belum ada file audio",
    attach_music_hint: "Lampirkan file musik untuk dipakai sebagai suara alert.",
    audio_attached: "File audio terlampir",
    length_prefix: "Durasi",
    choose_audio_file: "Pilih file audio",
    change_audio_file: "Ganti file audio",
    trim_clip: "Potong klip",
    trim_aria: "Gelombang potong nada dering. Geser pegangan awal dan akhir atau geser klip yang disorot.",
    trim_start: "Awal",
    trim_end: "Akhir",
    trim_clip_word: "Klip",
    trim_help: "Geser pegangan untuk memotong klip, atau geser jendela yang disorot. Klip diulang selama alert berbunyi.",
    trim_attach_hint: "Lampirkan file audio untuk memotong gelombangnya.",
    ring_duration: "Durasi bunyi",
    duration_custom_hint: "Berapa lama alert berbunyi sebelum berhenti. Klip yang dipotong diulang selama durasi ini.",
    duration_default_hint: "Alert berbunyi dengan nada dering bawaan perangkat.",
    preview: "Putar",
    stop: "Stop",
    preview_desktop_note: "Pratinjau pemutaran tersedia di aplikasi Android.",
    vibration_label: "Getaran",
    vib_default: "Bawaan",
    vib_pulse: "Pulsa",
    vib_long: "Panjang",
    vib_off: "Mati",
    vib_desc: "Pola getaran saat alert terpicu.",
    volume_escalation_label: "Volume bertahap",
    volume_escalation_desc: "Mulai pelan lalu naikkan volume nada dering alert sampai penuh.",
    telegram_title: "Telegram",
    telegram_enabled: "Kirim alert ke Telegram",
    telegram_token_label: "Token bot",
    telegram_chat_label: "Chat ID",
    telegram_token_placeholder: "123456789:AA...",
    telegram_chat_placeholder: "mis. 123456789",
    telegram_test: "Kirim pesan tes",
    telegram_testing: "Mengirim…",
    telegram_help: "Buat bot lewat @BotFather, lalu kirim pesan ke bot kamu untuk mendapatkan chat ID.",
    telegram_missing: "Isi token bot dan chat ID dulu.",
    telegram_ok: "Pesan tes terkirim ke Telegram",
    telegram_failed: "Tes Telegram gagal",
    telegram_alert_sent: "Alert terkirim ke Telegram",
    telegram_alert_failed: "Alert Telegram gagal",
    backup_title: "Backup & pulihkan",
    backup_desc: "Ekspor watchlist, alert dan pengaturan sebagai file JSON, atau pulihkan dari file tersebut.",
    export_backup: "Ekspor backup",
    import_backup: "Impor backup",
    backup_export_started: "Pilih lokasi penyimpanan backup",
    backup_import_started: "Pilih file backup untuk diimpor",
    backup_exported: "Backup diekspor",
    backup_imported: "Backup diimpor",
    backup_save_failed: "Gagal mengekspor backup",
    backup_import_failed: "Gagal mengimpor backup",
    ringtone_attached: "Nada dering terlampir",
    ringtone_copy_failed: "Gagal menyalin file audio yang dipilih",
    picker_unavailable: "Gagal membuka pemilih audio",
    previewing_ringtone: "Memutar pratinjau nada dering",
    preview_failed: "Gagal memulai pratinjau nada dering",
    alert_prefix: "ALERT",
};
