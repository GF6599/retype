//! Draws the screens of direction B: a framed editor view with line numbers for code, and a
//! live panel where the terminal is wide enough.

use std::time::Duration;

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Clear, Paragraph};

use super::app::{App, Mode, Screen};
use super::chart::{self, BLOCKS};
use super::{mark, theme};
use time::{OffsetDateTime, UtcOffset};
use unicode_width::UnicodeWidthChar;

use crate::engine::{Mark, Score, Second};
use crate::highlight::Class;
use crate::history::Entry;

/// From this width the live panel and the score frame sit beside the code and the chart.
const WIDE: u16 = 110;
const PANEL_WIDTH: u16 = 26;
const SCORE_WIDTH: u16 = 30;
/// The height of the score grid on a narrow screen.
const SCORE_ROWS: u16 = 9;
const MODE_WIDTH: u16 = 40;
/// A half block, because a powerline chevron is private use and shows as a box without a
/// Nerd Font.
const SEPARATOR: &str = "▐";
/// Rows kept below the cursor line, so the next lines stay in view.
const LOOKAHEAD: usize = 3;
const SPARK_SECONDS: usize = 10;
const SPARK_MIDDLE: usize = 4;

pub fn draw(frame: &mut Frame, app: &App, now: Duration) {
    let area = frame.area();
    frame.render_widget(Block::new().style(Style::new().bg(theme::BASE)), area);
    let [prompt_area, body, hints_area] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Fill(1),
        Constraint::Length(1),
    ])
    .areas(area);
    match app.screen() {
        Screen::Menu => {
            prompt(
                frame,
                prompt_area,
                "menu",
                concat!("v", env!("CARGO_PKG_VERSION")),
            );
            menu(frame, app, body);
            hints(
                frame,
                hints_area,
                &[
                    ("j/k", "move"),
                    ("h/l", "change"),
                    ("enter", "start"),
                    ("s", "history"),
                    ("q", "quit"),
                ],
            );
        }
        Screen::Loading => {
            prompt(frame, prompt_area, "loading", "");
            loading(frame, app, body, now);
            hints(frame, hints_area, &[("q", "quit")]);
        }
        Screen::Typing | Screen::Paused => {
            let folder = if app.mode() == Mode::Code {
                app.folder_name()
            } else {
                ""
            };
            prompt(frame, prompt_area, app.mode().name(), folder);
            typing(frame, app, body, now);
            if app.screen() == Screen::Paused {
                paused(frame, body);
                hints(
                    frame,
                    hints_area,
                    &[("esc", "resume"), ("m", "menu"), ("q", "quit")],
                );
            } else if app.mode() == Mode::Zen {
                hints(
                    frame,
                    hints_area,
                    &[("tab", "done"), ("esc", "pause"), ("ctrl+c", "quit")],
                );
            } else {
                hints(
                    frame,
                    hints_area,
                    &[
                        ("tab", "next"),
                        ("esc", "pause"),
                        ("ctrl+r", "retry"),
                        ("ctrl+c", "quit"),
                    ],
                );
            }
        }
        Screen::History => {
            let count = format!("{} tests", app.history().len());
            prompt(frame, prompt_area, "history", &count);
            history(frame, app, body);
            hints(
                frame,
                hints_area,
                &[("j/k", "scroll"), ("esc", "menu"), ("q", "quit")],
            );
        }
        Screen::Result => {
            prompt(frame, prompt_area, "result", app.title());
            result(frame, app, body);
            hints(
                frame,
                hints_area,
                &[
                    ("tab", "next"),
                    ("r", "retry"),
                    ("m", "menu"),
                    ("q", "quit"),
                ],
            );
        }
    }
}

/// The separator takes the colour it leaves as its background and the colour it enters as its
/// foreground, so the half block reads as a step from one segment to the next.
fn prompt(frame: &mut Frame, area: Rect, mode: &str, right: &str) {
    let line = Line::from(vec![
        Span::styled(" retype ", Style::new().fg(theme::BASE).bg(theme::IRIS)),
        Span::styled(SEPARATOR, Style::new().fg(theme::OVERLAY).bg(theme::IRIS)),
        Span::styled(
            format!(" {mode} "),
            Style::new().fg(theme::TEXT).bg(theme::OVERLAY),
        ),
        Span::styled(SEPARATOR, Style::new().fg(theme::BASE).bg(theme::OVERLAY)),
    ]);
    frame.render_widget(Paragraph::new(line), area);
    let right = Line::from(Span::styled(
        format!("{right} "),
        Style::new().fg(theme::LABEL),
    ));
    frame.render_widget(Paragraph::new(right).right_aligned(), area);
}

fn hints(frame: &mut Frame, area: Rect, pairs: &[(&str, &str)]) {
    let mut spans = vec![Span::raw(" ")];
    for (key, label) in pairs {
        spans.push(Span::styled(*key, Style::new().fg(theme::KEY)));
        spans.push(Span::styled(
            format!(" {label}   "),
            Style::new().fg(theme::LABEL),
        ));
    }
    frame.render_widget(Paragraph::new(Line::from(spans)), area);
}

fn framed(title: &str) -> Block<'static> {
    let border = Style::new().fg(theme::BORDER);
    Block::bordered()
        .border_style(border)
        .style(Style::new().bg(theme::SURFACE))
        .title(Line::from(vec![
            Span::styled("─ ", border),
            Span::styled(title.to_string(), Style::new().fg(theme::TITLE)),
            Span::styled(" ", border),
        ]))
}

fn menu(frame: &mut Frame, app: &App, body: Rect) {
    let art = mark::lines(body.width.saturating_sub(4) as usize);
    let mark_height = (art.len() as u16 + 4).min(body.height);
    let [mark_area, rest] =
        Layout::vertical([Constraint::Length(mark_height), Constraint::Fill(1)]).areas(body);
    let block = Block::bordered()
        .border_style(Style::new().fg(theme::BORDER))
        .style(Style::new().bg(theme::SURFACE));
    let inner = block.inner(mark_area);
    frame.render_widget(block, mark_area);
    let art_area = Rect {
        y: inner.y + 1,
        height: inner.height.saturating_sub(1),
        ..inner
    };
    frame.render_widget(Paragraph::new(art).centered(), art_area);

    let wide = body.width >= WIDE;
    let mode_area = if wide {
        Rect {
            width: MODE_WIDTH,
            ..rest
        }
    } else {
        rest
    };
    let block = framed("mode");
    let modes_inner = block.inner(mode_area);
    frame.render_widget(block, mode_area);
    let (modes, selected) = app.menu();
    let mut lines = vec![Line::raw("")];
    for (row, mode) in modes.iter().enumerate() {
        lines.push(marked(&mode.label(), row == selected));
    }
    frame.render_widget(Paragraph::new(lines), modes_inner);

    let source = source_lines(app);
    if wide {
        let area = Rect {
            x: rest.x + MODE_WIDTH + 1,
            width: rest.width.saturating_sub(MODE_WIDTH + 1),
            ..rest
        };
        let block = framed("source");
        let inner = block.inner(area);
        frame.render_widget(block, area);
        frame.render_widget(Paragraph::new(source), inner);
    } else {
        let half = modes_inner.width / 2;
        let area = Rect {
            x: modes_inner.x + half,
            width: modes_inner.width - half,
            ..modes_inner
        };
        frame.render_widget(Paragraph::new(source), area);
    }
}

/// The bracket marker: gold brackets around the item you are on, in iris. Every other row keeps
/// the space, so the labels do not shift as the marker moves.
fn marked(label: &str, active: bool) -> Line<'static> {
    let (left, right, colour) = if active {
        ("[", "]", theme::IRIS)
    } else {
        (" ", " ", theme::SUBTLE)
    };
    Line::from(vec![
        Span::raw(" "),
        Span::styled(left, Style::new().fg(theme::GOLD)),
        Span::styled(label.to_string(), Style::new().fg(colour)),
        Span::styled(right, Style::new().fg(theme::GOLD)),
    ])
}

fn source_lines(app: &App) -> Vec<Line<'static>> {
    let challenges = match app.folder_status() {
        Ok(Some(count)) => (count.to_string(), theme::TEXT),
        Ok(None) => ("reading".to_string(), theme::LABEL),
        Err(message) => (message.to_string(), theme::LOVE),
    };
    let row = |label: &str, value: String, colour: Color| {
        Line::from(vec![
            Span::styled(format!(" {label:<12}"), Style::new().fg(theme::LABEL)),
            Span::styled(value, Style::new().fg(colour)),
        ])
    };
    vec![
        Line::raw(""),
        row("folder", app.folder_name().to_string(), theme::TEXT),
        row("challenges", challenges.0, challenges.1),
        row("history", history_summary(app.history()), theme::TEXT),
    ]
}

fn loading(frame: &mut Frame, app: &App, body: Rect, now: Duration) {
    let text = Line::from(vec![
        Span::styled(
            format!("reading {}", app.folder_name()),
            Style::new().fg(theme::TEXT),
        ),
        Span::styled(
            format!("  {}s", now.as_secs()),
            Style::new().fg(theme::LABEL),
        ),
    ]);
    let middle = Rect {
        y: body.y + body.height / 2,
        height: 1,
        ..body
    };
    frame.render_widget(Paragraph::new(text).centered(), middle);
}

fn typing(frame: &mut Frame, app: &App, body: Rect, now: Duration) {
    let live = app.live(now);
    let wide = body.width >= WIDE;
    let (text_frame, panel_area) = if wide {
        let [text, _, panel] = Layout::horizontal([
            Constraint::Fill(1),
            Constraint::Length(1),
            Constraint::Length(PANEL_WIDTH),
        ])
        .areas(body);
        (text, Some(panel))
    } else {
        (body, None)
    };
    let mut block = framed(app.title());
    if !wide {
        block = block.title_bottom(rule_stats(&live));
    }
    let inner = block.inner(text_frame);
    frame.render_widget(block, text_frame);
    let text_area = Rect {
        x: inner.x + 1,
        y: inner.y + 1,
        width: inner.width.saturating_sub(2),
        height: inner.height.saturating_sub(1),
    };
    let (rows, cursor_row) = text_rows(app, text_area.width as usize);
    let visible = text_area.height as usize;
    let offset = (cursor_row + LOOKAHEAD).saturating_sub(visible);
    let shown: Vec<Line> = rows.into_iter().skip(offset).take(visible).collect();
    frame.render_widget(Paragraph::new(shown), text_area);
    if let Some(panel) = panel_area {
        live_panel(frame, app, panel, &live);
    }
}

/// One screen row of the text: the characters from `start` to `end`, and the line it starts
/// when it is the first row of a line.
struct Row {
    start: usize,
    end: usize,
    line: Option<usize>,
}

/// Cuts the text into rows of `width`. Code wraps at the width, and prose wraps after the last
/// space that fits, so a word is never split.
fn layout(chars: &[char], width: usize, prose: bool) -> Vec<Row> {
    let mut rows = Vec::new();
    let mut start = 0;
    let mut line = 0;
    let mut first = true;
    loop {
        let line_end = chars[start..]
            .iter()
            .position(|c| *c == '\n')
            .map_or(chars.len(), |offset| start + offset);
        let number = first.then_some(line);
        let fits = fit(chars, start, line_end, width);
        if fits < line_end {
            let mut cut = fits;
            if prose && let Some(space) = chars[start..cut].iter().rposition(|c| *c == ' ') {
                cut = start + space + 1;
            }
            rows.push(Row {
                start,
                end: cut,
                line: number,
            });
            start = cut;
            first = false;
            continue;
        }
        rows.push(Row {
            start,
            end: line_end,
            line: number,
        });
        if line_end == chars.len() {
            return rows;
        }
        start = line_end + 1;
        line += 1;
        first = true;
    }
}

/// Gives the end of the characters from `start` that fit in `width` cells, where a wide
/// character takes two. A row keeps at least one character, so a character wider than the row
/// cannot stop the layout.
fn fit(chars: &[char], start: usize, end: usize, width: usize) -> usize {
    let mut cells = 0;
    for (offset, c) in chars[start..end].iter().enumerate() {
        cells += c.width().unwrap_or(0);
        if cells > width {
            return start + offset.max(1);
        }
    }
    end
}

/// Lays the text out as rows, with a line number on the first row of each line of code. Gives
/// the rows and the row that holds the cursor.
fn text_rows(app: &App, width: usize) -> (Vec<Line<'static>>, usize) {
    let test = app.test();
    let chars: Vec<char> = test.text().chars().collect();
    let cursor = (!test.is_over()).then(|| test.cursor());
    let cursor_line = chars[..test.cursor().min(chars.len())]
        .iter()
        .filter(|c| **c == '\n')
        .count();
    let gutter = app.first_line().map(|first| {
        let lines = chars.iter().filter(|c| **c == '\n').count();
        (first, (first + lines).to_string().len())
    });
    let gutter_width = gutter.map_or(0, |(_, digits)| digits + 2);
    let rows = layout(
        &chars,
        width.saturating_sub(gutter_width).max(1),
        gutter.is_none(),
    );
    let mut cursor_row = 0;
    let mut lines = Vec::with_capacity(rows.len());
    for (index, row) in rows.iter().enumerate() {
        let mut spans = Vec::new();
        if let Some((first, digits)) = gutter {
            let text = row.line.map_or_else(
                || " ".repeat(digits + 2),
                |line| format!("{:>digits$}  ", first + line),
            );
            let colour = if row.line == Some(cursor_line) {
                theme::GOLD
            } else {
                theme::LABEL
            };
            spans.push(Span::styled(text, Style::new().fg(colour)));
        }
        for (at, &c) in chars.iter().enumerate().take(row.end).skip(row.start) {
            let shown = if test.marks()[at] == Mark::Wrong && c == ' ' {
                '·'
            } else {
                c
            };
            spans.push(Span::styled(shown.to_string(), cell_style(app, at, cursor)));
        }
        let ends_line = row.end == chars.len() || chars[row.end] == '\n';
        if ends_line {
            let marked_end = row.end < chars.len() && test.marks()[row.end] == Mark::Wrong;
            if cursor == Some(row.end) || marked_end {
                spans.push(Span::styled(" ", cell_style(app, row.end, cursor)));
            }
        }
        if let Some(at) = cursor
            && row.start <= at
            && (at < row.end || (at == row.end && ends_line))
        {
            cursor_row = index;
        }
        lines.push(Line::from(spans));
    }
    (lines, cursor_row)
}

fn cell_style(app: &App, index: usize, cursor: Option<usize>) -> Style {
    if Some(index) == cursor {
        return Style::new().fg(theme::BASE).bg(theme::CURSOR);
    }
    match app.test().marks()[index] {
        Mark::Correct => {
            let class = app.classes().get(index).copied().unwrap_or(Class::Plain);
            Style::new().fg(theme::class_colour(class))
        }
        Mark::Wrong => Style::new().fg(theme::WRONG).bg(theme::WRONG_BG),
        Mark::Pending | Mark::Skipped => Style::new().fg(theme::PENDING),
    }
}

fn rule_stats(live: &Score) -> Line<'static> {
    let border = Style::new().fg(theme::BORDER);
    Line::from(vec![
        Span::styled("─ ", border),
        Span::styled(
            format!("{:.0} wpm", live.net_wpm),
            Style::new().fg(theme::GOLD),
        ),
        Span::styled(" ─ ", border),
        Span::styled(
            format!("{:.1}%", live.accuracy),
            Style::new().fg(theme::TEXT),
        ),
        Span::styled(" ─ ", border),
        Span::styled(clock(live.duration), Style::new().fg(theme::SUBTLE)),
        Span::styled(" ─ ", border),
        Span::styled(errors_label(live.errors), Style::new().fg(theme::LOVE)),
        Span::styled(" ", border),
    ])
}

fn live_panel(frame: &mut Frame, app: &App, area: Rect, live: &Score) {
    let block = framed("live");
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let rows = [
        ("wpm", format!("{:.0}", live.net_wpm), theme::GOLD),
        ("raw", format!("{:.0}", live.raw_wpm), theme::TEXT),
        ("accuracy", format!("{:.1}%", live.accuracy), theme::TEXT),
        ("errors", live.errors.to_string(), theme::LOVE),
        ("time", clock(live.duration), theme::SUBTLE),
    ];
    let mut lines = vec![Line::raw("")];
    for (label, value, colour) in rows {
        lines.push(label_value(
            label,
            &value,
            colour,
            inner.width.saturating_sub(2) as usize,
        ));
        lines.push(Line::raw(""));
    }
    lines.push(Line::raw(""));
    lines.push(Line::styled(" last 10 s", Style::new().fg(theme::LABEL)));
    lines.push(Line::styled(
        format!(" {}", sparkline(live)),
        Style::new().fg(theme::FOAM),
    ));
    lines.push(Line::raw(""));
    let footer = if app.mode() == Mode::Code {
        let (number, count) = app.position();
        format!(" challenge {number} of {count}")
    } else {
        format!(" {}", app.mode().label())
    };
    lines.push(Line::styled(footer, Style::new().fg(theme::LABEL)));
    frame.render_widget(Paragraph::new(lines), inner);
}

fn label_value(label: &str, value: &str, colour: Color, width: usize) -> Line<'static> {
    let gap = width.saturating_sub(label.len() + value.chars().count());
    Line::from(vec![
        Span::styled(format!(" {label}"), Style::new().fg(theme::LABEL)),
        Span::raw(" ".repeat(gap)),
        Span::styled(value.to_string(), Style::new().fg(colour)),
    ])
}

fn errors_label(count: usize) -> String {
    if count == 1 {
        "1 error".to_string()
    } else {
        format!("{count} errors")
    }
}

/// Scales between the slowest and the fastest of the shown seconds, so a change in speed shows at
/// any speed. Even typing sits at the middle level.
fn sparkline(live: &Score) -> String {
    let samples: Vec<f64> = live
        .seconds
        .iter()
        .rev()
        .take(SPARK_SECONDS)
        .rev()
        .map(|second| second.raw_wpm)
        .collect();
    let top = samples.iter().copied().fold(0.0, f64::max);
    let bottom = samples.iter().copied().fold(top, f64::min);
    samples
        .iter()
        .map(|sample| {
            if top <= 0.0 {
                BLOCKS[0]
            } else if top - bottom <= top * 1e-9 {
                BLOCKS[SPARK_MIDDLE]
            } else {
                let share = (sample - bottom) / (top - bottom);
                BLOCKS[1 + (share * 7.0).round().clamp(0.0, 7.0) as usize]
            }
        })
        .collect()
}

fn paused(frame: &mut Frame, body: Rect) {
    let width = 28.min(body.width);
    let area = Rect {
        x: body.x + (body.width - width) / 2,
        y: body.y + (body.height / 2).saturating_sub(2),
        width,
        height: 4.min(body.height),
    };
    frame.render_widget(Clear, area);
    let block = framed("paused");
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let text = Line::from(vec![
        Span::styled("esc", Style::new().fg(theme::KEY)),
        Span::styled(" resume  ", Style::new().fg(theme::LABEL)),
        Span::styled("q", Style::new().fg(theme::KEY)),
        Span::styled(" quit", Style::new().fg(theme::LABEL)),
    ]);
    frame.render_widget(Paragraph::new(vec![Line::raw(""), text]).centered(), inner);
}

fn result(frame: &mut Frame, app: &App, body: Rect) {
    let Some(score) = app.test().score() else {
        return;
    };
    let rows = [
        ("wpm", format!("{:.0}", score.net_wpm), theme::GOLD),
        ("raw", format!("{:.0}", score.raw_wpm), theme::TEXT),
        ("accuracy", format!("{:.1}%", score.accuracy), theme::TEXT),
        (
            "consistency",
            format!("{:.0}%", score.consistency),
            theme::TEXT,
        ),
        ("errors", score.errors.to_string(), theme::LOVE),
        ("time", clock(score.duration), theme::SUBTLE),
    ];
    let block = framed("score");
    if body.width >= WIDE {
        let area = Rect {
            width: SCORE_WIDTH.min(body.width),
            ..body
        };
        let inner = block.inner(area);
        frame.render_widget(block, area);
        let mut lines = vec![Line::raw("")];
        for (label, value, colour) in &rows {
            lines.push(label_value(
                label,
                value,
                *colour,
                inner.width.saturating_sub(2) as usize,
            ));
            lines.push(Line::raw(""));
        }
        frame.render_widget(Paragraph::new(lines), inner);
    } else {
        let area = Rect {
            height: SCORE_ROWS.min(body.height),
            ..body
        };
        let inner = block.inner(area);
        frame.render_widget(block, area);
        let column_width = inner.width / 3;
        for (index, (label, value, colour)) in rows.iter().enumerate() {
            let cell = Rect {
                x: inner.x + 2 + column_width * (index % 3) as u16,
                y: inner.y + 1 + 3 * (index / 3) as u16,
                width: column_width.saturating_sub(2),
                height: 2,
            };
            let lines = vec![
                Line::styled(value.clone(), Style::new().fg(*colour)),
                Line::styled(label.to_string(), Style::new().fg(theme::LABEL)),
            ];
            frame.render_widget(Paragraph::new(lines), cell);
        }
    }
    let wide = body.width >= WIDE;
    let chart_area = if wide {
        Rect {
            x: body.x + SCORE_WIDTH + 1,
            width: body.width.saturating_sub(SCORE_WIDTH + 1),
            ..body
        }
    } else {
        Rect {
            y: body.y + SCORE_ROWS.min(body.height),
            height: body.height.saturating_sub(SCORE_ROWS),
            ..body
        }
    };
    speed_chart(frame, chart_area, &score.seconds);
}

fn speed_chart(frame: &mut Frame, area: Rect, seconds: &[Second]) {
    let border = Style::new().fg(theme::BORDER);
    let legend = vec![
        Span::styled("─ ", border),
        Span::styled("net", Style::new().fg(theme::NET)),
        Span::styled(" ─ ", border),
        Span::styled("raw", Style::new().fg(theme::RAW)),
        Span::styled(" ─ ", border),
        Span::styled("x error", Style::new().fg(theme::LOVE)),
        Span::styled(" ", border),
    ];
    let block = framed("wpm per second").title_bottom(Line::from(legend));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let plot = Rect {
        x: inner.x + 1,
        y: inner.y + 1,
        width: inner.width.saturating_sub(2),
        height: inner.height.saturating_sub(1),
    };
    let lines = chart::lines(seconds, plot.width as usize, plot.height as usize);
    frame.render_widget(Paragraph::new(lines), plot);
}

fn clock(duration: Duration) -> String {
    let seconds = duration.as_secs();
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// The right column of the wide history screen.
const HISTORY_SIDE: u16 = 34;
const HISTORY_CHART_ROWS: (u16, u16) = (9, 14);
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

fn history_summary(entries: &[Entry]) -> String {
    let best = entries.iter().map(|entry| entry.wpm).fold(0.0, f64::max);
    match entries.len() {
        0 => "no tests yet".to_string(),
        1 => format!("1 test · best {best:.0} wpm"),
        count => format!("{count} tests · best {best:.0} wpm"),
    }
}

/// The month and day of `at` in the local offset, as `Nov 11`.
fn date(at: i64, utc_offset: i32) -> String {
    let offset = UtcOffset::from_whole_seconds(utc_offset).unwrap_or(UtcOffset::UTC);
    OffsetDateTime::from_unix_timestamp(at).map_or_else(
        |_| "-".to_string(),
        |moment| {
            let local = moment.to_offset(offset);
            format!(
                "{} {:>2}",
                MONTHS[usize::from(u8::from(local.month())) - 1],
                local.day()
            )
        },
    )
}

fn history(frame: &mut Frame, app: &App, body: Rect) {
    let entries = app.history();
    let wide = body.width >= WIDE;
    let side = if wide { HISTORY_SIDE } else { 0 };
    let main = Rect {
        width: body.width.saturating_sub(side + u16::from(wide)),
        ..body
    };
    let chart_rows = if wide {
        HISTORY_CHART_ROWS.1
    } else {
        HISTORY_CHART_ROWS.0
    };
    let [chart_area, rest] = Layout::vertical([
        Constraint::Length(chart_rows.min(main.height)),
        Constraint::Fill(1),
    ])
    .areas(main);
    trend(frame, entries, chart_area);
    let bests = crate::history::bests(entries);
    let recent_area = if wide {
        let column = Rect {
            x: body.x + main.width + 1,
            width: side.min(body.width),
            ..body
        };
        let [bests_area, languages_area] = Layout::vertical([
            Constraint::Length(chart_rows.min(column.height)),
            Constraint::Fill(1),
        ])
        .areas(column);
        let block = framed("personal bests");
        let inner = block.inner(bests_area);
        frame.render_widget(block, bests_area);
        let width = inner.width.saturating_sub(2) as usize;
        let mut lines = vec![Line::raw("")];
        for best in &bests {
            lines.push(label_value(
                &best.mode,
                &format!("{:.0}", best.wpm),
                theme::GOLD,
                width,
            ));
        }
        frame.render_widget(Paragraph::new(lines), inner);
        by_language(frame, entries, languages_area);
        rest
    } else {
        let [bests_area, recent] =
            Layout::vertical([Constraint::Length(3.min(rest.height)), Constraint::Fill(1)])
                .areas(rest);
        let block = framed("personal bests");
        let inner = block.inner(bests_area);
        frame.render_widget(block, bests_area);
        let line: Vec<String> = bests
            .iter()
            .map(|best| format!("{} {:.0}", best.mode, best.wpm))
            .collect();
        let text = Line::styled(
            format!(" {}", line.join("   ")),
            Style::new().fg(theme::GOLD),
        );
        frame.render_widget(Paragraph::new(text), inner);
        recent
    };
    recent_tests(frame, app, recent_area, wide);
}

/// One bar for each test, the latest at the right, drawn by the same chart as the result screen.
fn trend(frame: &mut Frame, entries: &[Entry], area: Rect) {
    let border = Style::new().fg(theme::BORDER);
    let block = framed("wpm by test");
    let inner = block.inner(area);
    let plot = Rect {
        x: inner.x + 1,
        y: inner.y + 1,
        width: inner.width.saturating_sub(2),
        height: inner.height.saturating_sub(1),
    };
    let room = (plot.width as usize).saturating_sub(5).max(1);
    let shown: Vec<Second> = entries[entries.len().saturating_sub(room)..]
        .iter()
        .map(|entry| Second {
            raw_wpm: entry.raw,
            net_wpm: entry.wpm,
            average_wpm: entry.wpm,
            errors: 0,
        })
        .collect();
    let footer = Line::from(vec![
        Span::styled("─ ", border),
        Span::styled(
            format!("last {}", shown.len()),
            Style::new().fg(theme::LABEL),
        ),
        Span::styled(" ", border),
    ]);
    frame.render_widget(block.title_bottom(footer), area);
    if shown.is_empty() {
        let note = Line::styled("no tests yet", Style::new().fg(theme::LABEL));
        frame.render_widget(Paragraph::new(note), plot);
        return;
    }
    let lines = chart::lines(&shown, plot.width as usize, plot.height as usize);
    frame.render_widget(Paragraph::new(lines), plot);
}

fn by_language(frame: &mut Frame, entries: &[Entry], area: Rect) {
    let block = framed("by language");
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let languages = crate::history::languages(entries);
    let fastest = languages.iter().map(|(_, wpm, _)| *wpm).fold(0.0, f64::max);
    let bar_room = inner.width.saturating_sub(18) as f64;
    let mut lines = vec![Line::raw("")];
    for (language, wpm, _) in languages {
        let bar = if fastest > 0.0 {
            (wpm / fastest * bar_room).round() as usize
        } else {
            0
        };
        lines.push(Line::from(vec![
            Span::styled(format!(" {language:<12}"), Style::new().fg(theme::LABEL)),
            Span::styled("█".repeat(bar), Style::new().fg(theme::NET)),
            Span::styled(format!(" {wpm:.0}"), Style::new().fg(theme::TEXT)),
        ]));
        lines.push(Line::raw(""));
    }
    frame.render_widget(Paragraph::new(lines), inner);
}

/// The tests, newest first, from the scroll position down.
fn recent_tests(frame: &mut Frame, app: &App, area: Rect, wide: bool) {
    let block = framed("recent");
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let columns: &[(&str, usize)] = if wide {
        &[
            ("date", 8),
            ("mode", 12),
            ("wpm", 6),
            ("acc", 8),
            ("time", 6),
            ("source", 12),
            ("language", 12),
        ]
    } else {
        &[
            ("date", 8),
            ("mode", 12),
            ("wpm", 6),
            ("acc", 8),
            ("source", 12),
        ]
    };
    let cell = |text: String, width: usize, colour: Color| {
        let text: String = text.chars().take(width.saturating_sub(1)).collect();
        Span::styled(format!("{text:<width$}"), Style::new().fg(colour))
    };
    let mut header = vec![Span::raw(" ")];
    header.extend(
        columns
            .iter()
            .map(|(name, width)| cell(name.to_string(), *width, theme::LABEL)),
    );
    let mut lines = vec![Line::from(header)];
    let visible = (inner.height as usize).saturating_sub(1);
    for entry in app
        .history()
        .iter()
        .rev()
        .skip(app.history_scroll())
        .take(visible)
    {
        let values = [
            (date(entry.at, app.utc_offset()), theme::SUBTLE),
            (entry.mode.clone(), theme::TEXT),
            (format!("{:.0}", entry.wpm), theme::GOLD),
            (format!("{:.1}", entry.accuracy), theme::TEXT),
            (
                clock(Duration::from_secs_f64(entry.seconds.max(0.0))),
                theme::SUBTLE,
            ),
            (
                entry.source.clone().unwrap_or_else(|| "-".to_string()),
                theme::TEXT,
            ),
            (
                entry.language.clone().unwrap_or_else(|| "-".to_string()),
                theme::SUBTLE,
            ),
        ];
        let mut spans = vec![Span::raw(" ")];
        let picked: Vec<usize> = if wide {
            vec![0, 1, 2, 3, 4, 5, 6]
        } else {
            vec![0, 1, 2, 3, 5]
        };
        for (column, index) in picked.into_iter().enumerate() {
            let (text, colour) = values[index].clone();
            spans.push(cell(text, columns[column].1, colour));
        }
        lines.push(Line::from(spans));
    }
    frame.render_widget(Paragraph::new(lines), inner);
}
