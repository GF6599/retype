//! Draws the screens of direction B: a framed editor view with line numbers, and a live panel
//! where the terminal is wide enough.

use std::time::Duration;

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Clear, Paragraph};

use super::app::{App, Screen};
use super::theme;
use crate::engine::{Mark, Score};

/// From this width the live panel and the score frame sit beside the code and the chart.
const WIDE: u16 = 110;
const PANEL_WIDTH: u16 = 26;
const SCORE_WIDTH: u16 = 30;
/// A half block, because a powerline chevron is private use and shows as a box without a
/// Nerd Font.
const SEPARATOR: &str = "▐";
/// Rows kept below the cursor line, so the next lines stay in view.
const LOOKAHEAD: usize = 3;
const SPARK: [char; 9] = [' ', '▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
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
        Screen::Loading => {
            prompt(frame, prompt_area, "loading", "");
            loading(frame, app, body, now);
            hints(frame, hints_area, &[("q", "quit")]);
        }
        Screen::Typing | Screen::Paused => {
            prompt(frame, prompt_area, "code", app.folder());
            typing(frame, app, body, now);
            if app.screen() == Screen::Paused {
                paused(frame, body);
                hints(frame, hints_area, &[("esc", "resume"), ("q", "quit")]);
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
        Screen::Result => {
            prompt(frame, prompt_area, "result", &location(app));
            result(frame, app, body);
            hints(
                frame,
                hints_area,
                &[("tab", "next"), ("r", "retry"), ("q", "quit")],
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

fn location(app: &App) -> String {
    app.challenge().map_or_else(String::new, |challenge| {
        format!(
            "{}:{}-{}",
            challenge.file.display(),
            challenge.first_line,
            challenge.last_line
        )
    })
}

fn loading(frame: &mut Frame, app: &App, body: Rect, now: Duration) {
    let text = Line::from(vec![
        Span::styled(
            format!("reading {}", app.folder()),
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
    let Some(challenge) = app.challenge() else {
        return;
    };
    let live = app.live(now);
    let wide = body.width >= WIDE;
    let (code_area, panel_area) = if wide {
        let [code, _, panel] = Layout::horizontal([
            Constraint::Fill(1),
            Constraint::Length(1),
            Constraint::Length(PANEL_WIDTH),
        ])
        .areas(body);
        (code, Some(panel))
    } else {
        (body, None)
    };
    let language = challenge
        .language
        .map_or("text", |language| language.name());
    let mut block = framed(&format!("{} · {language}", location(app)));
    if !wide {
        block = block.title_bottom(rule_stats(&live));
    }
    let inner = block.inner(code_area);
    frame.render_widget(block, code_area);
    let text_area = Rect {
        x: inner.x + 1,
        y: inner.y + 1,
        width: inner.width.saturating_sub(2),
        height: inner.height.saturating_sub(1),
    };
    let (rows, cursor_row) = code_rows(app, text_area.width as usize);
    let visible = text_area.height as usize;
    let offset = (cursor_row + LOOKAHEAD).saturating_sub(visible);
    let shown: Vec<Line> = rows.into_iter().skip(offset).take(visible).collect();
    frame.render_widget(Paragraph::new(shown), text_area);
    if let Some(panel) = panel_area {
        live_panel(frame, app, panel, &live);
    }
}

/// Lays the challenge out as rows, with a line number on the first row of each line and long
/// lines wrapped. Gives the rows and the row that holds the cursor.
fn code_rows(app: &App, width: usize) -> (Vec<Line<'static>>, usize) {
    let Some(challenge) = app.challenge() else {
        return (Vec::new(), 0);
    };
    let test = app.test();
    let marks = test.marks();
    let cursor = (!test.is_over()).then(|| test.cursor());
    let chars: Vec<char> = challenge.text.chars().collect();
    let number_width = challenge.last_line.to_string().len();
    let code_width = width.saturating_sub(number_width + 2).max(1);
    let cursor_line = chars[..test.cursor().min(chars.len())]
        .iter()
        .filter(|c| **c == '\n')
        .count();

    let number = |line: usize| {
        let colour = if line == cursor_line {
            theme::GOLD
        } else {
            theme::LABEL
        };
        Span::styled(
            format!("{:>number_width$}  ", challenge.first_line + line),
            Style::new().fg(colour),
        )
    };
    let mut rows = Vec::new();
    let mut spans = vec![number(0)];
    let mut line = 0;
    let mut column = 0;
    let mut cursor_row = 0;
    for (index, &c) in chars.iter().enumerate() {
        if Some(index) == cursor {
            cursor_row = rows.len();
        }
        if c == '\n' {
            if Some(index) == cursor || marks[index] == Mark::Wrong {
                spans.push(Span::styled(" ", cell_style(app, index, cursor)));
            }
            rows.push(Line::from(std::mem::take(&mut spans)));
            line += 1;
            column = 0;
            spans.push(number(line));
            continue;
        }
        if column == code_width {
            rows.push(Line::from(std::mem::take(&mut spans)));
            spans.push(Span::raw(" ".repeat(number_width + 2)));
            column = 0;
            if Some(index) == cursor {
                cursor_row = rows.len();
            }
        }
        let shown = if marks[index] == Mark::Wrong && c == ' ' {
            '·'
        } else {
            c
        };
        spans.push(Span::styled(
            shown.to_string(),
            cell_style(app, index, cursor),
        ));
        column += 1;
    }
    rows.push(Line::from(spans));
    (rows, cursor_row)
}

fn cell_style(app: &App, index: usize, cursor: Option<usize>) -> Style {
    if Some(index) == cursor {
        return Style::new().fg(theme::BASE).bg(theme::CURSOR);
    }
    match app.test().marks()[index] {
        Mark::Correct => {
            let class = app
                .classes()
                .get(index)
                .copied()
                .unwrap_or(crate::highlight::Class::Plain);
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
    let (number, count) = app.position();
    lines.push(Line::styled(
        format!(" challenge {number} of {count}"),
        Style::new().fg(theme::LABEL),
    ));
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
                SPARK[0]
            } else if top - bottom <= top * 1e-9 {
                SPARK[SPARK_MIDDLE]
            } else {
                let share = (sample - bottom) / (top - bottom);
                SPARK[1 + (share * 7.0).round().clamp(0.0, 7.0) as usize]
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
            height: 9.min(body.height),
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
}

fn clock(duration: Duration) -> String {
    let seconds = duration.as_secs();
    format!("{}:{:02}", seconds / 60, seconds % 60)
}
