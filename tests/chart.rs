#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use ratatui::style::Color;
use ratatui::text::Line;
use retype::engine::Second;
use retype::tui::{chart, theme};

fn second(net: f64, raw: f64, errors: usize) -> Second {
    Second {
        raw_wpm: raw,
        net_wpm: net,
        average_wpm: net,
        errors,
    }
}

fn text(line: &Line) -> String {
    line.spans
        .iter()
        .map(|span| span.content.as_ref())
        .collect()
}

/// The colour of the character at `column` of `line`.
fn colour_at(line: &Line, column: usize) -> Option<Color> {
    let mut start = 0;
    for span in &line.spans {
        let width = span.content.chars().count();
        if column < start + width {
            return span.style.fg;
        }
        start += width;
    }
    None
}

#[test]
fn the_fastest_second_reaches_the_top_row_and_the_axis_names_the_scale() {
    let seconds = [second(20.0, 20.0, 0), second(40.0, 40.0, 0)];

    let lines = chart::lines(&seconds, 24, 6);

    assert_eq!(lines.len(), 6);
    assert!(text(&lines[0]).starts_with("  40"), "{:?}", text(&lines[0]));
    assert!(text(&lines[0]).contains('█'), "{:?}", text(&lines[0]));
    assert!(text(&lines[5]).starts_with("   0"), "{:?}", text(&lines[5]));
}

#[test]
fn a_second_with_an_error_is_marked_on_the_base_row() {
    let seconds = [
        second(30.0, 30.0, 0),
        second(30.0, 32.0, 2),
        second(30.0, 30.0, 0),
    ];

    let lines = chart::lines(&seconds, 34, 6);
    let base = text(lines.last().unwrap());

    assert_eq!(base.matches('x').count(), 1, "{base:?}");
    let column = base.chars().position(|c| c == 'x').unwrap();
    assert_eq!(colour_at(lines.last().unwrap(), column), Some(theme::LOVE));
}

#[test]
fn raw_speed_shows_above_the_net_bar_at_any_width() {
    let seconds = [second(20.0, 40.0, 0), second(20.0, 40.0, 0)];

    for width in [9, 24] {
        let lines = chart::lines(&seconds, width, 6);
        let top = &lines[0];
        let raw = top
            .spans
            .iter()
            .any(|span| span.style.fg == Some(theme::RAW) || span.style.bg == Some(theme::RAW));
        assert!(raw, "{width}: {:?}", text(top));
        let base_row = &lines[4];
        let net = base_row
            .spans
            .iter()
            .any(|span| span.style.fg == Some(theme::NET) && span.content == "█");
        assert!(net, "{width}: {:?}", text(base_row));
    }
}

#[test]
fn a_short_test_spreads_its_seconds_over_the_whole_width() {
    let seconds: Vec<Second> = (0..7).map(|_| second(50.0, 50.0, 0)).collect();

    let lines = chart::lines(&seconds, 65, 6);
    let base = text(lines.last().unwrap());

    assert_eq!(base.chars().count(), 65);
    assert!(
        text(&lines[1]).trim_end().chars().count() > 60,
        "{:?}",
        text(&lines[1])
    );
}

#[test]
fn a_test_longer_than_the_chart_groups_seconds_into_columns() {
    let seconds: Vec<Second> = (0..120)
        .map(|n| second(f64::from(n % 50), 50.0, usize::from(n == 119)))
        .collect();

    let lines = chart::lines(&seconds, 44, 6);

    assert!(lines.iter().all(|line| text(line).chars().count() <= 44));
    assert_eq!(text(lines.last().unwrap()).matches('x').count(), 1);
}

#[test]
fn a_test_with_no_seconds_says_so() {
    let lines = chart::lines(&[], 40, 6);

    assert!(
        lines
            .iter()
            .any(|line| text(line).contains("too short to chart"))
    );
}

#[test]
fn every_line_fits_the_width() {
    let seconds: Vec<Second> = (0..7)
        .map(|n| second(f64::from(n) * 10.0, 70.0, 0))
        .collect();

    for width in [1, 4, 5, 9, 20, 80] {
        for line in chart::lines(&seconds, width, 5) {
            assert!(
                text(&line).chars().count() <= width,
                "{width}: {:?}",
                text(&line)
            );
        }
    }
}

#[test]
fn a_test_longer_than_the_chart_fills_every_column() {
    let seconds: Vec<Second> = (0..79).map(|_| second(60.0, 62.0, 0)).collect();

    let lines = chart::lines(&seconds, 74, 6);

    assert_eq!(text(lines.last().unwrap()).chars().count(), 74);
}
