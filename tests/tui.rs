#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::path::PathBuf;
use std::time::Duration;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use retype::challenge::Challenge;
use retype::language::Language;
use retype::tui::app::{App, Screen};
use retype::tui::{theme, view};

const MAIN: &str = "fn main_function() {\n    run();\n}";

fn at(seconds: f64) -> Duration {
    Duration::from_secs_f64(seconds)
}

fn challenge(text: &str, first_line: usize) -> Challenge {
    Challenge {
        file: PathBuf::from("src/lib.rs"),
        first_line,
        last_line: first_line + text.lines().count() - 1,
        language: Some(Language::Rust),
        text: text.to_string(),
    }
}

fn loaded(challenges: Vec<Challenge>) -> App {
    let mut app = App::new("mdlive".to_string());
    app.loaded(Ok(challenges));
    app
}

fn key(app: &mut App, code: KeyCode, seconds: f64) {
    app.key(KeyEvent::new(code, KeyModifiers::NONE), at(seconds));
}

fn ctrl(app: &mut App, c: char, seconds: f64) {
    app.key(
        KeyEvent::new(KeyCode::Char(c), KeyModifiers::CONTROL),
        at(seconds),
    );
}

/// Types `text` one key each 0.2 s from `start`, with Enter for a line end and no indentation.
fn type_text(app: &mut App, text: &str, start: f64) -> f64 {
    let mut seconds = start;
    let mut at_line_start = true;
    for c in text.chars() {
        if at_line_start && c == ' ' {
            continue;
        }
        at_line_start = c == '\n';
        let code = if c == '\n' {
            KeyCode::Enter
        } else {
            KeyCode::Char(c)
        };
        key(app, code, seconds);
        seconds += 0.2;
    }
    seconds
}

fn render(app: &App, cols: u16, rows: u16, seconds: f64) -> Buffer {
    let mut terminal = Terminal::new(TestBackend::new(cols, rows)).unwrap();
    terminal
        .draw(|frame| view::draw(frame, app, at(seconds)))
        .unwrap();
    terminal.backend().buffer().clone()
}

fn row(buffer: &Buffer, y: u16) -> String {
    (0..buffer.area.width)
        .map(|x| buffer[(x, y)].symbol())
        .collect()
}

fn find(buffer: &Buffer, needle: &str) -> Option<(u16, u16)> {
    (0..buffer.area.height).find_map(|y| {
        let line = row(buffer, y);
        line.find(needle)
            .map(|byte| (line[..byte].chars().count() as u16, y))
    })
}

fn screen_text(buffer: &Buffer) -> String {
    (0..buffer.area.height)
        .map(|y| row(buffer, y))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn the_loading_screen_names_the_folder_until_the_challenges_arrive() {
    let app = App::new("mdlive".to_string());

    let buffer = render(&app, 80, 24, 2.0);

    assert_eq!(app.screen(), Screen::Loading);
    assert!(
        find(&buffer, "reading mdlive").is_some(),
        "{}",
        screen_text(&buffer)
    );
}

#[test]
fn a_load_error_quits_with_its_message() {
    let mut app = App::new("mdlive".to_string());

    app.loaded(Err("nothing to type in mdlive".to_string()));

    assert!(app.should_quit());
    assert_eq!(app.error(), Some("nothing to type in mdlive"));
}

#[test]
fn a_wide_typing_screen_shows_the_title_line_numbers_and_live_panel() {
    let app = loaded(vec![challenge(MAIN, 10)]);

    let buffer = render(&app, 140, 36, 0.0);

    assert!(
        find(&buffer, "src/lib.rs:10-12 · rust").is_some(),
        "{}",
        screen_text(&buffer)
    );
    for needle in [
        "10  fn main_function",
        "11",
        "live",
        "accuracy",
        "challenge 1 of 1",
    ] {
        assert!(
            find(&buffer, needle).is_some(),
            "{needle}\n{}",
            screen_text(&buffer)
        );
    }
}

#[test]
fn a_narrow_typing_screen_puts_the_numbers_in_the_bottom_rule() {
    let app = loaded(vec![challenge(MAIN, 10)]);

    let buffer = render(&app, 80, 24, 0.0);

    assert!(find(&buffer, "─ live").is_none());
    let (_, y) = find(&buffer, "wpm").expect("the speed is on screen");
    assert!(row(&buffer, y).starts_with('└'), "{}", screen_text(&buffer));
}

#[test]
fn typed_wrong_pending_and_cursor_characters_have_their_colours() {
    let mut app = loaded(vec![challenge(MAIN, 10)]);
    key(&mut app, KeyCode::Char('f'), 0.0);
    key(&mut app, KeyCode::Char('x'), 0.2);

    let buffer = render(&app, 140, 36, 0.4);
    let (x, y) = find(&buffer, "fn main_function").unwrap();

    assert_eq!(buffer[(x, y)].fg, theme::KEYWORD);
    assert_eq!(buffer[(x + 1, y)].fg, theme::WRONG);
    assert_eq!(buffer[(x + 1, y)].bg, theme::WRONG_BG);
    assert_eq!(buffer[(x + 2, y)].bg, theme::CURSOR);
    assert_eq!(buffer[(x + 3, y)].fg, theme::PENDING);
}

#[test]
fn finishing_a_challenge_shows_the_score() {
    let mut app = loaded(vec![challenge(MAIN, 10)]);

    type_text(&mut app, MAIN, 0.0);
    let buffer = render(&app, 80, 24, 9.0);

    assert_eq!(app.screen(), Screen::Result);
    for needle in ["score", "accuracy", "100.0%", "consistency"] {
        assert!(
            find(&buffer, needle).is_some(),
            "{needle}\n{}",
            screen_text(&buffer)
        );
    }
}

#[test]
fn tab_goes_to_the_next_challenge_from_the_result_and_while_typing() {
    let second = "fn second_function() {\n    go();\n}";
    let third = "fn third_function() {\n    stop();\n}";
    let mut app = loaded(vec![
        challenge(MAIN, 10),
        challenge(second, 20),
        challenge(third, 30),
    ]);

    let end = type_text(&mut app, MAIN, 0.0);
    key(&mut app, KeyCode::Tab, end);
    assert_eq!(app.screen(), Screen::Typing);
    assert!(find(&render(&app, 140, 36, end), "src/lib.rs:20-22").is_some());

    key(&mut app, KeyCode::Char('f'), end + 1.0);
    key(&mut app, KeyCode::Tab, end + 2.0);
    let buffer = render(&app, 140, 36, end + 2.0);
    assert!(
        find(&buffer, "src/lib.rs:30-32").is_some(),
        "{}",
        screen_text(&buffer)
    );
}

#[test]
fn the_last_challenge_wraps_around_to_the_first() {
    let mut app = loaded(vec![challenge(MAIN, 10)]);

    key(&mut app, KeyCode::Tab, 0.0);

    assert_eq!(app.screen(), Screen::Typing);
    assert_eq!(app.test().cursor(), 0);
}

#[test]
fn ctrl_r_restarts_the_same_challenge() {
    let mut app = loaded(vec![
        challenge(MAIN, 10),
        challenge("fn other_function() {}", 20),
    ]);
    key(&mut app, KeyCode::Char('f'), 0.0);

    ctrl(&mut app, 'r', 1.0);

    assert_eq!(app.test().cursor(), 0);
    assert!(find(&render(&app, 140, 36, 1.0), "src/lib.rs:10-12").is_some());
}

#[test]
fn a_pause_is_left_out_of_the_test_time_and_ignores_keys() {
    let mut app = loaded(vec![challenge("ab", 1)]);
    key(&mut app, KeyCode::Char('a'), 0.0);
    key(&mut app, KeyCode::Esc, 1.0);
    key(&mut app, KeyCode::Char('b'), 5.0);
    assert_eq!(app.screen(), Screen::Paused);
    assert_eq!(app.test().cursor(), 1);
    assert!(find(&render(&app, 80, 24, 6.0), "paused").is_some());

    key(&mut app, KeyCode::Esc, 11.0);
    key(&mut app, KeyCode::Char('b'), 12.0);

    assert_eq!(app.screen(), Screen::Result);
    assert_eq!(app.test().score().unwrap().duration, at(2.0));
}

#[test]
fn ctrl_c_quits_while_typing_and_q_quits_from_the_result() {
    let mut typing = loaded(vec![challenge(MAIN, 10)]);
    ctrl(&mut typing, 'c', 0.0);
    assert!(typing.should_quit());

    let mut result = loaded(vec![challenge(MAIN, 10)]);
    let end = type_text(&mut result, MAIN, 0.0);
    assert!(!result.should_quit());
    key(&mut result, KeyCode::Char('q'), end);
    assert!(result.should_quit());
}

#[test]
fn a_long_line_wraps_inside_the_frame() {
    let text = format!("fn long() {{\n    let x = \"{}END\";\n}}", "y".repeat(90));
    let app = loaded(vec![challenge(&text, 1)]);

    let buffer = render(&app, 80, 24, 0.0);

    assert!(find(&buffer, "END").is_some(), "{}", screen_text(&buffer));
}

#[test]
fn the_cursor_line_stays_on_screen_in_a_tall_challenge() {
    let text: String = (0..30)
        .map(|n| format!("line{n:02}"))
        .collect::<Vec<_>>()
        .join("\n");
    let mut app = loaded(vec![challenge(&text, 1)]);
    let typed: String = (0..28).map(|n| format!("line{n:02}\n")).collect();

    type_text(&mut app, &typed, 0.0);
    let buffer = render(&app, 80, 24, 9.0);

    assert!(
        find(&buffer, "line28").is_some(),
        "{}",
        screen_text(&buffer)
    );
    assert!(find(&buffer, "line00").is_none());
}

#[test]
fn one_error_is_counted_in_the_singular() {
    let mut app = loaded(vec![challenge(MAIN, 10)]);
    key(&mut app, KeyCode::Char('x'), 0.0);

    let buffer = render(&app, 80, 24, 1.0);

    assert!(
        find(&buffer, "1 error ").is_some(),
        "{}",
        screen_text(&buffer)
    );
    assert!(find(&buffer, "1 errors").is_none());
}

#[test]
fn even_typing_draws_a_level_sparkline_in_the_middle() {
    let text = "a".repeat(40);
    let mut app = loaded(vec![challenge(&text, 1)]);
    for n in 0..20 {
        key(&mut app, KeyCode::Char('a'), f64::from(n) * 0.25);
    }

    let buffer = render(&app, 140, 36, 5.0);
    let (_, y) = find(&buffer, "last 10 s").unwrap();
    let spark = row(&buffer, y + 1);

    assert!(spark.contains('▄'), "{spark}");
    assert!(!spark.contains('█'), "{spark}");
}

#[test]
fn every_screen_draws_in_a_tiny_terminal() {
    let mut typing = loaded(vec![challenge(MAIN, 10)]);
    key(&mut typing, KeyCode::Char('f'), 0.0);
    let mut paused = loaded(vec![challenge(MAIN, 10)]);
    key(&mut paused, KeyCode::Esc, 0.0);
    let mut result = loaded(vec![challenge(MAIN, 10)]);
    type_text(&mut result, MAIN, 0.0);
    let loading = App::new("mdlive".to_string());

    for (cols, rows) in [(1, 1), (10, 3), (20, 5), (30, 4)] {
        for app in [&loading, &typing, &paused, &result] {
            render(app, cols, rows, 9.0);
        }
    }
}
