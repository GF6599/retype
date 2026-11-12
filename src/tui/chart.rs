//! The speed chart of the result screen: a bar for each second, with the net speed in front of the
//! raw speed, and an `x` under each second with an error.

use ratatui::style::Style;
use ratatui::text::{Line, Span};

use super::theme;
use crate::engine::Second;

/// Eighths of a cell, from empty to full, for bars that rise in steps finer than a row.
pub const BLOCKS: [char; 9] = [' ', '▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
/// The axis label and the space after it.
const LABEL_WIDTH: usize = 5;
/// The scale rounds up to a multiple of this, so the axis shows round numbers.
const SCALE_STEP: f64 = 10.0;

/// The chart in `width` columns and `height` rows, the last of which marks the errors. The seconds
/// share the width between them, and a test longer than the chart is wide shows the mean of
/// several seconds in each column.
pub fn lines(seconds: &[Second], width: usize, height: usize) -> Vec<Line<'static>> {
    let label = Style::new().fg(theme::LABEL);
    if width < LABEL_WIDTH + 1 || height < 2 {
        return Vec::new();
    }
    if seconds.is_empty() {
        let note: String = "too short to chart".chars().take(width).collect();
        return vec![Line::styled(note, label)];
    }
    let plot_width = width - LABEL_WIDTH;
    let columns = group(seconds, plot_width);
    let spans: Vec<(usize, usize)> = (0..columns.len())
        .map(|index| {
            let start = index * plot_width / columns.len();
            let end = (index + 1) * plot_width / columns.len();
            (start, end - start)
        })
        .collect();
    let peak = columns
        .iter()
        .map(|second| second.raw_wpm.max(second.net_wpm))
        .fold(0.0, f64::max);
    let top = ((peak / SCALE_STEP).ceil() * SCALE_STEP).max(SCALE_STEP);
    let rows = height - 1;

    let mut lines = Vec::with_capacity(height);
    for row in 0..rows {
        let value = if row == 0 {
            Some(top)
        } else if rows >= 3 && row == rows / 2 {
            Some(top / 2.0)
        } else {
            None
        };
        let text = value.map_or_else(|| " ".repeat(LABEL_WIDTH), |v| format!("{:>4} ", v.round()));
        let mut cells = vec![Span::styled(text, label)];
        let from_bottom = rows - 1 - row;
        for (second, &(_, span)) in columns.iter().zip(&spans) {
            let bar = if span >= 2 { span - 1 } else { span };
            let cell = bar_cell(second, top, rows, from_bottom);
            cells.extend(std::iter::repeat_n(cell, bar));
            cells.extend(std::iter::repeat_n(Span::raw(" "), span - bar));
        }
        lines.push(Line::from(cells));
    }
    let mut base = vec![Span::styled(format!("{:>4} ", 0), label)];
    for (second, &(_, span)) in columns.iter().zip(&spans) {
        for cell in 0..span {
            let (text, colour) = if cell == 0 && second.errors > 0 {
                ("x", theme::LOVE)
            } else {
                ("─", theme::HL_MED)
            };
            base.push(Span::styled(text, Style::new().fg(colour)));
        }
    }
    lines.push(Line::from(base));
    lines
}

/// One cell of a bar. The net speed is never above the raw speed, so the raw bar shows as the
/// part above the net bar: as the background where raw fills the cell, or as its own block where
/// raw ends inside the cell and net does not reach it.
fn bar_cell(second: &Second, top: f64, rows: usize, from_bottom: usize) -> Span<'static> {
    let net = block_level(second.net_wpm, top, rows, from_bottom);
    let raw = block_level(second.raw_wpm, top, rows, from_bottom);
    let net_style = Style::new().fg(theme::NET);
    if net == BLOCKS.len() - 1 || (net > 0 && raw < BLOCKS.len() - 1) {
        Span::styled(BLOCKS[net].to_string(), net_style)
    } else if raw == BLOCKS.len() - 1 {
        Span::styled(BLOCKS[net].to_string(), net_style.bg(theme::RAW))
    } else {
        Span::styled(BLOCKS[raw].to_string(), Style::new().fg(theme::RAW))
    }
}

/// How much of the cell `from_bottom` rows above the base a bar of `value` fills, in eighths.
fn block_level(value: f64, top: f64, rows: usize, from_bottom: usize) -> usize {
    let eighths = (value / top * rows as f64 * 8.0).round() as i64;
    (eighths - from_bottom as i64 * 8).clamp(0, 8) as usize
}

/// One column for each second. With more seconds than columns, each column takes its share of
/// the seconds, so the chart fills its width. A column shows the mean speed of its seconds, and
/// their errors add up.
fn group(seconds: &[Second], columns: usize) -> Vec<Second> {
    if seconds.len() <= columns {
        return seconds.to_vec();
    }
    let count = seconds.len();
    (0..columns)
        .map(|column| &seconds[column * count / columns..(column + 1) * count / columns])
        .map(|run| {
            let size = run.len() as f64;
            Second {
                net_wpm: run.iter().map(|s| s.net_wpm).sum::<f64>() / size,
                raw_wpm: run.iter().map(|s| s.raw_wpm).sum::<f64>() / size,
                average_wpm: run.iter().map(|s| s.average_wpm).sum::<f64>() / size,
                errors: run.iter().map(|s| s.errors).sum(),
            }
        })
        .collect()
}
