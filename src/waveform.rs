//! Ringtone trim waveform: Instagram-style clip selection drawn on a CPUI canvas.
//!
//! The trim model is a `[start, end]` window in milliseconds inside the attached
//! track. `end == 0` means "until the end of the track", which is also what old
//! configs with only `start_sec` migrate to. Handles can be dragged, and the
//! selected window itself can be slid while keeping its length.

use cpui::{Painter, Rect};

/// Shortest clip the trim handles allow (unless the whole track is shorter).
pub const MIN_CLIP_MS: u64 = 1000;
/// Horizontal inset that keeps both handles inside the canvas.
const EDGE: f32 = 14.0;
/// How close (logical px) the pointer must be to grab a handle directly.
const GRAB_RADIUS: f32 = 22.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrimPart {
    Start,
    End,
    Window,
}

fn inner(w: f32) -> (f32, f32) {
    let x0 = EDGE.min(w * 0.12);
    (x0, (w - x0 * 2.0).max(1.0))
}

/// The concrete trim window for a track, clamped to its duration and minimum length.
pub fn effective_range(duration_ms: u64, trim_start_ms: u64, trim_end_ms: u64) -> (u64, u64) {
    if duration_ms == 0 {
        return (0, 0);
    }
    let min_clip = MIN_CLIP_MS.min(duration_ms);
    let mut start = trim_start_ms.min(duration_ms.saturating_sub(min_clip));
    let mut end = if trim_end_ms == 0 {
        duration_ms
    } else {
        trim_end_ms.min(duration_ms)
    };
    if end < start.saturating_add(min_clip) {
        end = start.saturating_add(min_clip).min(duration_ms);
    }
    if end <= start {
        start = end.saturating_sub(min_clip);
    }
    (start, end)
}

pub fn time_to_x(w: f32, duration_ms: u64, ms: u64) -> f32 {
    let (x0, span) = inner(w);
    if duration_ms == 0 {
        return x0;
    }
    let frac = (ms.min(duration_ms) as f64 / duration_ms as f64) as f32;
    x0 + span * frac
}

pub fn x_to_ms(w: f32, duration_ms: u64, x: f32) -> u64 {
    if duration_ms == 0 {
        return 0;
    }
    let (x0, span) = inner(w);
    let frac = ((x - x0) / span).clamp(0.0, 1.0) as f64;
    (frac * duration_ms as f64).round() as u64
}

/// What a press at `x` grabs: a handle, the window body, or the nearest handle
/// jumped straight to the pointer (`direct == true`).
pub fn grab_at(
    w: f32,
    duration_ms: u64,
    start_ms: u64,
    end_ms: u64,
    x: f32,
) -> (TrimPart, bool) {
    let sx = time_to_x(w, duration_ms, start_ms);
    let ex = time_to_x(w, duration_ms, end_ms);
    let ds = (x - sx).abs();
    let de = (x - ex).abs();
    if ds <= GRAB_RADIUS && ds <= de {
        (TrimPart::Start, false)
    } else if de <= GRAB_RADIUS {
        (TrimPart::End, false)
    } else if x > sx && x < ex {
        (TrimPart::Window, false)
    } else if x < sx {
        (TrimPart::Start, true)
    } else {
        (TrimPart::End, true)
    }
}

/// Applies a drag to the trim window. `pointer_ms` is the raw pointer time on the
/// track; `grab_offset_ms` is pointer-minus-anchor captured at press time so a
/// handle does not jump when grabbed off-center.
pub fn drag_range(
    duration_ms: u64,
    start_ms: u64,
    end_ms: u64,
    part: TrimPart,
    pointer_ms: u64,
    grab_offset_ms: i64,
) -> (u64, u64) {
    let dur = duration_ms;
    if dur == 0 {
        return (0, 0);
    }
    let min_clip = MIN_CLIP_MS.min(dur);
    let (mut start, mut end) = effective_range(dur, start_ms, end_ms);
    let target = (pointer_ms as i64 - grab_offset_ms).clamp(0, dur as i64) as u64;
    match part {
        TrimPart::Start => {
            start = target.min(end.saturating_sub(min_clip));
        }
        TrimPart::End => {
            end = target.max(start.saturating_add(min_clip)).min(dur);
        }
        TrimPart::Window => {
            let len = end.saturating_sub(start);
            let max_start = dur.saturating_sub(len);
            start = target.min(max_start);
            end = start.saturating_add(len);
        }
    }
    (start, end)
}

/// Paints the waveform with the selected trim region highlighted and both handles shown.
pub fn draw(
    p: &mut Painter<'_>,
    duration_ms: u64,
    peaks: &[u8],
    start_ms: u64,
    end_ms: u64,
    active: Option<TrimPart>,
) {
    let (w, h) = p.size();
    if w < 24.0 || h < 24.0 {
        return;
    }
    let theme = *p.theme();
    let accent = theme.accent;
    let on_accent = theme.accent_foreground;
    let mid = h / 2.0;
    let (x0, span) = inner(w);

    p.rounded(Rect::new(0.0, 0.0, w, h), 10.0, theme.muted);
    if duration_ms == 0 {
        return;
    }

    let (start_ms, end_ms) = effective_range(duration_ms, start_ms, end_ms);
    let sx = time_to_x(w, duration_ms, start_ms);
    let ex = time_to_x(w, duration_ms, end_ms);

    // Selected region backdrop.
    p.rounded(
        Rect::new(sx, 4.0, (ex - sx).max(2.0), h - 8.0),
        8.0,
        accent.alpha(0.14),
    );

    let max_h = (h - 24.0).max(16.0);
    if peaks.is_empty() {
        // No decoded peaks yet (or unsupported codec): a quiet baseline still
        // shows the trim window while the waveform is being prepared.
        p.rounded(
            Rect::new(x0, mid - 1.0, span, 2.0),
            1.0,
            theme.muted_foreground.alpha(0.35),
        );
    } else {
        let n = peaks.len();
        let slot = span / n as f32;
        let bar_w = (slot * 0.68).clamp(1.0, 4.0);
        let muted = theme.muted_foreground.alpha(0.34);
        for (i, &amp) in peaks.iter().enumerate() {
            let cx = x0 + slot * (i as f32 + 0.5);
            let ms = ((i as f64 + 0.5) / n as f64 * duration_ms as f64) as u64;
            let selected = ms >= start_ms && ms <= end_ms;
            let level = (amp.min(100) as f32 / 100.0).clamp(0.0, 1.0);
            let bar_h = (level * max_h).max(2.0);
            p.rect(
                Rect::new(cx - bar_w / 2.0, mid - bar_h / 2.0, bar_w, bar_h),
                if selected { accent } else { muted },
            );
        }
    }

    // Handles: tall pills at both clip edges with a grip mark.
    for (hx, part) in [(sx, TrimPart::Start), (ex, TrimPart::End)] {
        let hot = active == Some(part) || active == Some(TrimPart::Window);
        if hot {
            p.rounded(
                Rect::new(hx - 6.0, 3.0, 12.0, h - 6.0),
                6.0,
                accent.alpha(0.24),
            );
        }
        p.rounded(Rect::new(hx - 2.5, 5.0, 5.0, h - 10.0), 2.5, accent);
        p.rounded(
            Rect::new(hx - 0.75, mid - 9.0, 1.5, 18.0),
            0.75,
            on_accent,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effective_range_handles_legacy_full_tail_and_minimum() {
        assert_eq!(effective_range(15_000, 0, 0), (0, 15_000));
        assert_eq!(effective_range(15_000, 5_000, 0), (5_000, 15_000));
        assert_eq!(effective_range(15_000, 4_000, 9_000), (4_000, 9_000));
        // Start past the end clamps back to leave the minimum clip.
        assert_eq!(effective_range(15_000, 30_000, 0), (14_000, 15_000));
        // End within the minimum extends to the minimum or track end.
        assert_eq!(effective_range(15_000, 5_000, 5_100), (5_000, 6_000));
        assert_eq!(effective_range(8_000, 0, 8_000), (0, 8_000));
        assert_eq!(effective_range(500, 300, 400), (0, 500));
        assert_eq!(effective_range(0, 100, 200), (0, 0));
    }

    #[test]
    fn drag_keeps_clip_length_when_sliding_window() {
        let (s, e) = drag_range(30_000, 4_000, 10_000, TrimPart::Window, 8_000, 2_000);
        assert_eq!((s, e), (6_000, 12_000));
        let (s, e) = drag_range(30_000, 20_000, 26_000, TrimPart::Window, 28_000, 2_000);
        assert_eq!((s, e), (24_000, 30_000));
    }

    #[test]
    fn drag_clamps_handles_to_minimum_clip() {
        let (s, e) = drag_range(20_000, 5_000, 10_000, TrimPart::Start, 12_000, 0);
        assert_eq!((s, e), (9_000, 10_000));
        let (s, e) = drag_range(20_000, 5_000, 10_000, TrimPart::End, 2_000, 0);
        assert_eq!((s, e), (5_000, 6_000));
        let (s, e) = drag_range(20_000, 5_000, 10_000, TrimPart::End, 19_000, 0);
        assert_eq!((s, e), (5_000, 19_000));
    }

    #[test]
    fn x_and_time_round_trip_across_usable_span() {
        let w = 340.0;
        let total = 15_000;
        let x = time_to_x(w, total, 6_000);
        let ms = x_to_ms(w, total, x);
        assert!((ms as i64 - 6_000).abs() <= 10, "got {ms}");
        assert_eq!(x_to_ms(w, total, 0.0), 0);
        assert_eq!(x_to_ms(w, total, w), total);
    }
}
