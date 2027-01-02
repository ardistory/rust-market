//! Price charts for market sparklines and the detail drawer.
//!
//! Drawn on `cpui::Painter` canvases: either an area gradient under a close-price
//! line or OHLC candlesticks, with grid lines and price/time labels on the large
//! chart. The large chart can overlay MA20/MA50 moving averages and an RSI(14)
//! panel, renders a zoomable/pannable window of bars, and draws a crosshair with a
//! price pill and a plus button for setting an alert at that price.

use cpui::{
    Color, ColorStop, FillRule, Font, GradientShape, LineCap, LineJoin, Painter, Path, Rect,
    StrokeStyle, Theme,
};

use crate::biquote::OhlcBar;
use crate::config::ChartStyle;

const AXIS: f32 = 88.0;
const CHART_TOP: f32 = 10.0;
const CHART_BOTTOM: f32 = 22.0;
const PLUS_RADIUS: f32 = 10.0;
/// Height reserved for the RSI sub-panel when it is enabled.
pub const RSI_HEIGHT: f32 = 64.0;
const RSI_GAP: f32 = 10.0;
/// Smallest number of bars the zoom window keeps visible.
pub const MIN_VIEW_BARS: usize = 12;

const MA20_COLOR: u32 = 0xf59e0b;
const MA50_COLOR: u32 = 0x38bdf8;
const RSI_COLOR: u32 = 0xa78bfa;

/// Formats `value` with a fixed number of decimals, e.g. `49091.50`.
pub fn format_price(value: f64, decimals: usize) -> String {
    format!("{:.*}", decimals.min(12), value)
}

/// A point selected on the detail chart: a candle and a price level.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crosshair {
    /// Absolute bar index into the full bar list.
    pub bar: usize,
    pub price: f64,
}

/// Visible window of bars: `count` bars starting at absolute index `start`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct View {
    pub start: usize,
    pub count: usize,
}

impl View {
    pub fn full(total: usize) -> Self {
        Self { start: 0, count: total.max(1) }
    }

    pub fn clamped(self, total: usize) -> Self {
        let total = total.max(1);
        let count = self.count.clamp(1, total);
        let start = self.start.min(total.saturating_sub(count));
        Self { start, count }
    }

    pub fn zoomed(self, total: usize) -> bool {
        let clamped = self.clamped(total);
        total > MIN_VIEW_BARS && clamped.count < total
    }
}

/// Zooms `view` by `factor` (> 1 zooms in) keeping the bar at `anchor_frac` (0..=1 across the
/// plot) in place, as a pinch does.
pub fn zoom_view(view: View, total: usize, factor: f32, anchor_frac: f32) -> View {
    let total = total.max(1);
    let view = view.clamped(total);
    if total <= MIN_VIEW_BARS || !factor.is_finite() || factor <= 0.0 {
        return View::full(total);
    }
    let min_count = MIN_VIEW_BARS.min(total);
    let anchor_frac = anchor_frac.clamp(0.0, 1.0);
    let anchor_index = view.start as f64 + anchor_frac as f64 * view.count.saturating_sub(1) as f64;
    let new_count = ((view.count as f64 / factor as f64).round() as usize).clamp(min_count, total);
    let new_start = anchor_index - anchor_frac as f64 * new_count.saturating_sub(1) as f64;
    View { start: new_start.round().max(0.0) as usize, count: new_count }.clamped(total)
}

/// Shifts the window by `delta_bars` (positive moves toward newer bars).
pub fn pan_view(view: View, total: usize, delta_bars: i64) -> View {
    let total = total.max(1);
    let view = view.clamped(total);
    let max_start = total.saturating_sub(view.count);
    let start = (view.start as i64 + delta_bars).clamp(0, max_start as i64) as usize;
    View { start, count: view.count }
}

/// Fraction of the plot width at canvas coordinate `x`, used to anchor pinch zoom.
pub fn plot_fraction(w: f32, x: f32) -> f32 {
    let plot_w = (w - 2.0 - AXIS).max(1.0);
    ((x - 2.0) / plot_w).clamp(0.0, 1.0)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Indicators {
    pub ma: bool,
    pub rsi: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct ChartOptions {
    pub decimals: usize,
    pub intraday: bool,
    pub crosshair: Option<Crosshair>,
    pub style: ChartStyle,
    pub view: View,
    pub indicators: Indicators,
}

fn closes(bars: &[OhlcBar]) -> Vec<f64> {
    bars.iter().map(|b| b.close).collect()
}

fn extent(values: &[f64]) -> (f64, f64) {
    let mut min = f64::INFINITY;
    let mut max = f64::NEG_INFINITY;
    for &v in values {
        if !v.is_finite() {
            continue;
        }
        min = min.min(v);
        max = max.max(v);
    }
    if !min.is_finite() || !max.is_finite() {
        return (0.0, 1.0);
    }
    if (max - min).abs() < 1e-12 {
        let pad = max.abs().max(1.0) * 0.01;
        return (min - pad, max + pad);
    }
    (min, max)
}

fn sma(bars: &[OhlcBar], period: usize) -> Vec<Option<f64>> {
    let mut out = vec![None; bars.len()];
    if period == 0 {
        return out;
    }
    let mut sum = 0.0;
    for (i, bar) in bars.iter().enumerate() {
        sum += bar.close;
        if i >= period {
            sum -= bars[i - period].close;
        }
        if i + 1 >= period && bar.close.is_finite() {
            out[i] = Some(sum / period as f64);
        }
    }
    out
}

fn rsi_value(avg_gain: f64, avg_loss: f64) -> f64 {
    if avg_loss <= 0.0 {
        100.0
    } else {
        100.0 - 100.0 / (1.0 + avg_gain / avg_loss)
    }
}

/// Wilder's RSI over the full bar list; entries before `period` are `None`.
fn rsi_series(bars: &[OhlcBar], period: usize) -> Vec<Option<f64>> {
    let n = bars.len();
    let mut out = vec![None; n];
    if period == 0 || n <= period {
        return out;
    }
    let mut gain = 0.0;
    let mut loss = 0.0;
    for i in 1..=period {
        let d = bars[i].close - bars[i - 1].close;
        if !d.is_finite() {
            return out;
        }
        if d > 0.0 {
            gain += d;
        } else {
            loss -= d;
        }
    }
    let p = period as f64;
    let mut avg_gain = gain / p;
    let mut avg_loss = loss / p;
    out[period] = Some(rsi_value(avg_gain, avg_loss));
    for i in (period + 1)..n {
        let d = bars[i].close - bars[i - 1].close;
        if !d.is_finite() {
            continue;
        }
        let g = if d > 0.0 { d } else { 0.0 };
        let l = if d < 0.0 { -d } else { 0.0 };
        avg_gain = (avg_gain * (p - 1.0) + g) / p;
        avg_loss = (avg_loss * (p - 1.0) + l) / p;
        out[i] = Some(rsi_value(avg_gain, avg_loss));
    }
    out
}

fn trend_color(p: &Painter<'_>, values: &[f64]) -> Color {
    let up = values.last().zip(values.first()).is_some_and(|(last, first)| last >= first);
    if up {
        p.theme().success
    } else {
        p.theme().danger
    }
}

struct Plot {
    x0: f32,
    y0: f32,
    w: f32,
    h: f32,
    min: f64,
    max: f64,
    n: usize,
}

impl Plot {
    fn point(&self, i: usize, value: f64) -> (f32, f32) {
        let x = if self.n <= 1 {
            self.x0 + self.w / 2.0
        } else {
            self.x0 + self.w * i as f32 / (self.n - 1) as f32
        };
        let y = self.y_of(value);
        (x, y)
    }

    fn x_of(&self, i: usize) -> f32 {
        if self.n <= 1 {
            self.x0 + self.w / 2.0
        } else {
            self.x0 + self.w * i as f32 / (self.n - 1) as f32
        }
    }

    fn y_of(&self, price: f64) -> f32 {
        let range = (self.max - self.min).max(f64::EPSILON);
        self.y0 + ((self.max - price) / range) as f32 * self.h
    }

    fn price_at(&self, y: f32) -> f64 {
        let frac = ((y - self.y0) / self.h.max(f32::EPSILON)).clamp(0.0, 1.0) as f64;
        self.max - frac * (self.max - self.min)
    }

    fn bar_at(&self, x: f32) -> usize {
        if self.n <= 1 {
            return 0;
        }
        let frac = ((x - self.x0) / self.w.max(f32::EPSILON)).clamp(0.0, 1.0) as f32;
        ((frac * (self.n - 1) as f32).round() as usize).min(self.n - 1)
    }
}

struct Layout {
    plot: Plot,
    plot_right: f32,
    view: View,
    rsi: Option<(f32, f32)>,
}

impl Layout {
    fn new(w: f32, h: f32, bars: &[OhlcBar], opts: &ChartOptions) -> Option<Layout> {
        if w < 60.0 || h < 60.0 || bars.len() < 2 {
            return None;
        }
        let view = opts.view.clamped(bars.len());
        let visible = &bars[view.start..view.start + view.count];
        if visible.len() < 2 {
            return None;
        }
        let rsi_on = opts.indicators.rsi && h >= 150.0;
        let rsi_h = if rsi_on { RSI_HEIGHT } else { 0.0 };
        let rsi_gap = if rsi_on { RSI_GAP } else { 0.0 };
        let price_h = (h - CHART_TOP - CHART_BOTTOM - rsi_h - rsi_gap).max(40.0);

        let mut values: Vec<f64> = Vec::with_capacity(visible.len() * 2);
        match opts.style {
            ChartStyle::Area => values.extend(closes(visible)),
            ChartStyle::Candles => {
                for b in visible {
                    values.push(b.low);
                    values.push(b.high);
                }
            }
        }
        if opts.indicators.ma {
            let ma20 = sma(bars, 20);
            let ma50 = sma(bars, 50);
            for i in view.start..view.start + view.count {
                if let Some(v) = ma20[i] {
                    values.push(v);
                }
                if let Some(v) = ma50[i] {
                    values.push(v);
                }
            }
        }
        let (min, max) = extent(&values);
        let span = (max - min).max(max.abs() * 0.002).max(1e-9);
        let (lo, hi) = (min - span * 0.05, max + span * 0.05);
        let plot = Plot {
            x0: 2.0,
            y0: CHART_TOP,
            w: (w - 2.0 - AXIS).max(1.0),
            h: price_h,
            min: lo,
            max: hi,
            n: visible.len(),
        };
        let plot_right = plot.x0 + plot.w;
        let rsi = rsi_on.then_some((plot.y0 + plot.h + rsi_gap, rsi_h));
        Some(Layout { plot, plot_right, view, rsi })
    }

    /// Y of the crosshair for `price`, kept clear of the plot's top and bottom edges.
    fn crosshair_y(&self, price: f64) -> f32 {
        let limit = (self.plot.h / 2.0 - 2.0).max(0.0);
        let mid = self.plot.y0 + self.plot.h / 2.0;
        self.plot.y_of(price).clamp(mid - limit, mid + limit)
    }
}

/// Maps a pointer position inside the chart canvas to a candle and price.
pub fn hit_test(
    w: f32,
    h: f32,
    bars: &[OhlcBar],
    x: f32,
    y: f32,
    opts: &ChartOptions,
) -> Option<Crosshair> {
    if !x.is_finite() || !y.is_finite() {
        return None;
    }
    let layout = Layout::new(w, h, bars, opts)?;
    let plot = &layout.plot;
    let px = x.clamp(plot.x0, layout.plot_right);
    let py = y.clamp(plot.y0, plot.y0 + plot.h);
    Some(Crosshair {
        bar: layout.view.start + plot.bar_at(px),
        price: plot.price_at(py),
    })
}

/// Center of the plus button shown next to a crosshair price pill.
pub fn plus_center(
    w: f32,
    h: f32,
    bars: &[OhlcBar],
    price: f64,
    opts: &ChartOptions,
) -> Option<(f32, f32)> {
    let layout = Layout::new(w, h, bars, opts)?;
    Some((w - PLUS_RADIUS - 3.0, layout.crosshair_y(price)))
}

/// Whether `(x, y)` in canvas coordinates hits the plus button.
pub fn hits_plus(
    w: f32,
    h: f32,
    bars: &[OhlcBar],
    price: f64,
    x: f32,
    y: f32,
    opts: &ChartOptions,
) -> bool {
    plus_center(w, h, bars, price, opts).is_some_and(|(cx, cy)| {
        (x - cx).abs() <= PLUS_RADIUS + 4.0 && (y - cy).abs() <= PLUS_RADIUS + 4.0
    })
}

fn draw_series(p: &mut Painter<'_>, plot: &Plot, values: &[f64], color: Color, width: f32) {
    if values.is_empty() {
        return;
    }

    let mut line = Path::new();
    for (i, &v) in values.iter().enumerate() {
        let (x, y) = plot.point(i, v);
        if i == 0 {
            line.move_to(x, y);
        } else {
            line.line_to(x, y);
        }
    }

    if values.len() > 1 {
        let bottom = plot.y0 + plot.h + 2.0;
        let (first_x, first_y) = plot.point(0, values[0]);
        let (last_x, _) = plot.point(values.len() - 1, values[values.len() - 1]);
        let mut area = Path::new();
        area.move_to(first_x, first_y);
        for (i, &v) in values.iter().enumerate().skip(1) {
            let (x, y) = plot.point(i, v);
            area.line_to(x, y);
        }
        area.line_to(last_x, bottom).line_to(first_x, bottom).close();

        let canvas_w = p.size().0;
        let bounds = Rect::new(0.0, plot.y0, canvas_w, plot.h);
        let stops = [
            ColorStop::new(color.alpha(0.30), 0.0),
            ColorStop::new(color.alpha(0.0), 1.0),
        ];
        p.fill_path_gradient(
            &area,
            FillRule::NonZero,
            GradientShape::Linear(180.0),
            &stops,
            bounds,
        );
    }

    let style = StrokeStyle::new(width).cap(LineCap::Round).join(LineJoin::Round);
    p.stroke_path(&line, style, color);
}

/// Draws a moving-average style line over the visible slice, skipping leading `None` gaps.
fn draw_overlay(p: &mut Painter<'_>, plot: &Plot, values: &[Option<f64>], color: Color, width: f32) {
    let mut line = Path::new();
    let mut started = false;
    for (i, value) in values.iter().enumerate() {
        let Some(v) = value else {
            started = false;
            continue;
        };
        if !v.is_finite() {
            started = false;
            continue;
        }
        let (x, y) = plot.point(i, *v);
        if !started {
            line.move_to(x, y);
            started = true;
        } else {
            line.line_to(x, y);
        }
    }
    let style = StrokeStyle::new(width).cap(LineCap::Round).join(LineJoin::Round);
    p.stroke_path(&line, style, color);
}

fn draw_last_point(p: &mut Painter<'_>, plot: &Plot, values: &[f64], color: Color, radius: f32) {
    let Some(&last) = values.last() else {
        return;
    };
    let (x, y) = plot.point(values.len() - 1, last);
    let mut dot = Path::new();
    dot.arc((x, y), radius, 0.0, std::f32::consts::TAU).close();
    p.fill_path(&dot, FillRule::NonZero, color);

    let mut inner = Path::new();
    inner.arc((x, y), radius * 0.45, 0.0, std::f32::consts::TAU).close();
    p.fill_path(&inner, FillRule::NonZero, p.theme().surface);
}

fn draw_candles(p: &mut Painter<'_>, plot: &Plot, bars: &[OhlcBar], theme: &Theme) {
    let n = bars.len();
    if n == 0 {
        return;
    }
    let step = if n > 1 { plot.w / (n - 1) as f32 } else { plot.w };
    let body_w = (step * 0.66).clamp(1.5, 9.0);
    let corner = (body_w * 0.18).min(1.5);

    for (i, bar) in bars.iter().enumerate() {
        let values = [bar.open, bar.high, bar.low, bar.close];
        if values.iter().any(|v| !v.is_finite()) {
            continue;
        }
        let color = if bar.close >= bar.open { theme.success } else { theme.danger };
        let x = plot.x_of(i);
        let y_high = plot.y_of(bar.high);
        let y_low = plot.y_of(bar.low);
        let y_open = plot.y_of(bar.open);
        let y_close = plot.y_of(bar.close);

        let wick_top = y_high.min(y_open).min(y_close);
        let wick_bottom = y_low.max(y_open).max(y_close);
        p.line((x, wick_top), (x, wick_bottom), 1.0, color.alpha(0.85));

        let top = y_open.min(y_close);
        let height = (y_open - y_close).abs().max(1.0);
        p.rounded(Rect::new(x - body_w / 2.0, top, body_w, height), corner, color);
    }
}

/// A compact market trend line for pair cards.
pub fn sparkline(p: &mut Painter<'_>, bars: &[OhlcBar]) {
    let (w, h) = p.size();
    if w < 20.0 || h < 20.0 || bars.len() < 2 {
        return;
    }

    let values = closes(bars);
    let (min, max) = extent(&values);
    let plot = Plot {
        x0: 2.0,
        y0: 8.0,
        w: w - 4.0,
        h: h - 14.0,
        min,
        max,
        n: values.len(),
    };

    let border = p.theme().border;
    for frac in [0.25_f32, 0.5, 0.75] {
        let y = plot.y0 + plot.h * frac;
        p.line((0.0, y), (w, y), 1.0, border.alpha(0.35));
    }

    let color = trend_color(p, &values);
    draw_series(p, &plot, &values, color, 2.0);
    draw_last_point(p, &plot, &values, color, 3.2);
}

fn time_label(open_time: &str, intraday: bool) -> String {
    // "2027-01-01T04:00:00Z" -> "01-01 04:00" intraday, "01-01" for daily bars.
    if intraday {
        match (open_time.get(5..10), open_time.get(11..16)) {
            (Some(date), Some(time)) => format!("{date} {time}"),
            _ => open_time.to_string(),
        }
    } else {
        open_time.get(5..10).unwrap_or(open_time).to_string()
    }
}

/// A full price chart (area line or candlesticks) with a price axis on the right,
/// optional MA overlays, an optional RSI sub-panel and time labels below.
///
/// When `opts.crosshair` is set, a dashed crosshair marks that candle and price,
/// with a price pill, "+" button and time pill drawn over the chart.
pub fn price_chart(p: &mut Painter<'_>, bars: &[OhlcBar], opts: &ChartOptions) {
    let (w, h) = p.size();
    let Some(layout) = Layout::new(w, h, bars, opts) else {
        return;
    };
    let plot = &layout.plot;
    let plot_right = layout.plot_right;
    let view = layout.view;
    let visible = &bars[view.start..view.start + view.count];
    let values = closes(visible);
    let last_index = values.len() - 1;
    let decimals = opts.decimals;
    let intraday = opts.intraday;

    let theme = *p.theme();
    let muted = theme.muted_foreground;
    let border = theme.border;
    let label_font = Font::ui(10.0);

    // Horizontal grid lines with price labels on the right.
    let rows = 4;
    for i in 0..rows {
        let frac = i as f64 / (rows - 1) as f64;
        let price = plot.max - frac * (plot.max - plot.min);
        let y = plot.y_of(price);
        let line_alpha = if i == rows - 1 { 0.9 } else { 0.5 };
        p.line((plot.x0, y), (plot_right, y), 1.0, border.alpha(line_alpha));
        p.text(
            label_font,
            (plot_right + 5.0, y - 6.0),
            format_price(price, decimals),
            muted,
        );
    }

    // Moving averages render behind the price series.
    if opts.indicators.ma {
        let ma20 = sma(bars, 20);
        let ma50 = sma(bars, 50);
        let slice20: Vec<Option<f64>> =
            ma20[view.start..view.start + view.count].to_vec();
        let slice50: Vec<Option<f64>> =
            ma50[view.start..view.start + view.count].to_vec();
        draw_overlay(p, plot, &slice50, Color::hex(MA50_COLOR), 1.6);
        draw_overlay(p, plot, &slice20, Color::hex(MA20_COLOR), 1.6);
    }

    let color = trend_color(p, &values);
    match opts.style {
        ChartStyle::Area => {
            draw_series(p, plot, &values, color, 2.0);
        }
        ChartStyle::Candles => {
            draw_candles(p, plot, visible, &theme);
        }
    }

    // Dotted guide at the last close across the plot.
    let last_y = plot.y_of(values[last_index]);
    let dashes = [4.0_f32, 4.0];
    let guide_style = StrokeStyle::new(1.0).dash(&dashes, 0.0);
    let mut guide = Path::new();
    guide.move_to(plot.x0, last_y).line_to(plot_right, last_y);
    p.stroke_path(&guide, guide_style, color.alpha(0.45));

    if opts.style == ChartStyle::Area {
        draw_last_point(p, plot, &values, color, 4.0);
    }

    // RSI(14) sub-panel.
    if let Some((rsi_y0, rsi_h)) = layout.rsi {
        let rsi = rsi_series(bars, 14);
        p.rect(
            Rect::new(plot.x0, rsi_y0, plot.w, rsi_h),
            theme.muted.alpha(0.55),
        );
        let rsi_of = |v: f64| rsi_y0 + ((100.0 - v) / 100.0) as f32 * rsi_h;
        for level in [30.0_f64, 70.0] {
            let y = rsi_of(level);
            let mut line = Path::new();
            line.move_to(plot.x0, y).line_to(plot_right, y);
            p.stroke_path(&line, guide_style, muted.alpha(0.6));
            p.text(
                label_font,
                (plot_right + 5.0, y - 6.0),
                format!("{level:.0}"),
                muted,
            );
        }
        let mut line = Path::new();
        let mut started = false;
        let mut last_rsi: Option<f64> = None;
        for i in view.start..view.start + view.count {
            let Some(v) = rsi[i] else {
                started = false;
                continue;
            };
            let x = plot.x_of(i - view.start);
            let y = rsi_of(v);
            if !started {
                line.move_to(x, y);
                started = true;
            } else {
                line.line_to(x, y);
            }
            last_rsi = Some(v);
        }
        p.stroke_path(&line, StrokeStyle::new(1.6).cap(LineCap::Round), Color::hex(RSI_COLOR));
        let caption = match last_rsi {
            Some(v) => format!("RSI 14  {v:.1}"),
            None => "RSI 14".to_string(),
        };
        p.text(label_font, (plot.x0 + 5.0, rsi_y0 + 3.0), caption, muted);
    }

    // Time labels: first, middle and last visible bar.
    let labels = [0usize, last_index / 2, last_index];
    let label_y = h - CHART_BOTTOM + 7.0;
    for (n, &index) in labels.iter().enumerate() {
        let text = time_label(&visible[index].open_time, intraday);
        let width = p.measure(label_font, &text);
        let x = plot.x_of(index);
        let tx = match n {
            0 => x,
            2 => (x - width).clamp(plot.x0, plot_right - width),
            _ => (x - width / 2.0).clamp(plot.x0, plot_right - width),
        };
        p.text(label_font, (tx, label_y), text, muted);
    }

    // Crosshair, price pill, time pill and the alert "+" button.
    if let Some(mark) = opts.crosshair {
        let bar = mark.bar.clamp(view.start, view.start + view.count - 1) - view.start;
        let cx = plot.x_of(bar);
        let cy = layout.crosshair_y(mark.price);
        let accent = theme.accent;
        let on_accent = theme.accent_foreground;

        let cross_dashes = [3.0_f32, 3.0];
        let cross_style = StrokeStyle::new(1.0).dash(&cross_dashes, 0.0);
        let mut vertical = Path::new();
        vertical.move_to(cx, plot.y0).line_to(cx, plot.y0 + plot.h);
        p.stroke_path(&vertical, cross_style, muted.alpha(0.85));
        let mut horizontal = Path::new();
        horizontal.move_to(plot.x0, cy).line_to(plot_right, cy);
        p.stroke_path(&horizontal, cross_style, muted.alpha(0.85));

        // Highlight the close of the selected candle.
        let close_y = plot.y_of(values[bar]);
        let mut dot = Path::new();
        dot.arc((cx, close_y), 3.5, 0.0, std::f32::consts::TAU).close();
        p.fill_path(&dot, FillRule::NonZero, accent);

        let plus_cx = w - PLUS_RADIUS - 3.0;
        let price_text = format_price(mark.price, decimals);
        let price_w = p.measure(label_font, &price_text);
        let pill_x = plot_right + 4.0;
        let available = (plus_cx - PLUS_RADIUS - 4.0 - pill_x).max(20.0);
        let pill_w = (price_w + 10.0).clamp(20.0, available);
        p.rounded(Rect::new(pill_x, cy - 9.0, pill_w, 18.0), 5.0, accent);
        p.text(
            label_font,
            (pill_x + 5.0, cy - 6.0),
            price_text,
            on_accent,
        );

        let mut plus = Path::new();
        plus.arc((plus_cx, cy), PLUS_RADIUS, 0.0, std::f32::consts::TAU).close();
        p.fill_path(&plus, FillRule::NonZero, accent);
        p.line((plus_cx - 4.5, cy), (plus_cx + 4.5, cy), 1.8, on_accent);
        p.line((plus_cx, cy - 4.5), (plus_cx, cy + 4.5), 1.8, on_accent);

        let time_text = time_label(&visible[bar].open_time, intraday);
        let time_w = p.measure(label_font, &time_text);
        let time_pill_w = time_w + 10.0;
        let time_x = (cx - time_pill_w / 2.0).clamp(plot.x0, (plot_right - time_pill_w).max(plot.x0));
        p.rounded(
            Rect::new(time_x, h - CHART_BOTTOM + 3.0, time_pill_w, 17.0),
            5.0,
            accent,
        );
        p.text(
            label_font,
            (time_x + 5.0, h - CHART_BOTTOM + 6.0),
            time_text,
            on_accent,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoom_keeps_anchor_bar_in_place() {
        let total = 96;
        let view = View::full(total);
        let zoomed = zoom_view(view, total, 2.0, 0.5);
        assert_eq!(zoomed.count, 48);
        assert_eq!(zoomed.start, 24);
        let zoomed_again = zoom_view(zoomed, total, 2.0, 0.0);
        assert_eq!(zoomed_again.count, 24);
        assert_eq!(zoomed_again.start, 24);
        let out = zoom_view(zoomed_again, total, 0.25, 0.5);
        assert_eq!(out, View::full(total));
    }

    #[test]
    fn zoom_never_shrinks_below_minimum() {
        let total = 96;
        let view = zoom_view(View::full(total), total, 1000.0, 0.5);
        assert_eq!(view.count, MIN_VIEW_BARS);
        assert_eq!(view.start, 42);
        assert!(view.zoomed(total));
        let small = zoom_view(View::full(8), 8, 2.0, 0.5);
        assert_eq!(small, View::full(8));
    }

    #[test]
    fn pan_clamps_to_bounds() {
        let total = 96;
        let view = View { start: 24, count: 48 };
        assert_eq!(pan_view(view, total, 100), View { start: 48, count: 48 });
        assert_eq!(pan_view(view, total, -100), View { start: 0, count: 48 });
        assert_eq!(pan_view(View::full(total), total, 10), View { start: 0, count: total });
    }

    #[test]
    fn indicators_compute_wilder_rsi_and_sma() {
        let bars: Vec<OhlcBar> = (0..40)
            .map(|i| {
                let close = 100.0 + (i as f64 * 0.7).sin() * 5.0 + i as f64 * 0.2;
                OhlcBar {
                    open_time: format!("2027-01-01T{:02}:00:00Z", i % 24),
                    open: close - 0.5,
                    high: close + 1.0,
                    low: close - 1.0,
                    close,
                    volume: 0.0,
                    tick_volume: 0,
                    is_open: false,
                }
            })
            .collect();
        let avg = sma(&bars, 20);
        assert!(avg[18].is_none());
        let expected: f64 = bars[0..20].iter().map(|b| b.close).sum::<f64>() / 20.0;
        assert!((avg[19].unwrap() - expected).abs() < 1e-9);
        let rsi = rsi_series(&bars, 14);
        assert!(rsi[13].is_none());
        let first = rsi[14].expect("rsi starts at period");
        assert!((0.0..=100.0).contains(&first));
        let all_up = rsi_series(&bars[..20].iter().enumerate().map(|(i, _)| {
            let close = 100.0 + i as f64;
            OhlcBar {
                open_time: String::new(),
                open: close,
                high: close,
                low: close,
                close,
                volume: 0.0,
                tick_volume: 0,
                is_open: false,
            }
        }).collect::<Vec<_>>(), 14);
        assert_eq!(all_up[14], Some(100.0));
    }
}
