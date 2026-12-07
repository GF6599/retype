#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::path::PathBuf;
use std::time::Duration;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use retype::challenge::Challenge;
use retype::content::QuoteLength;
use retype::language::Language;
use retype::tui::app::{App, Mode, Screen};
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
    let mut app = App::new("mdlive".to_string(), Some(Mode::Code), 1);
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

/// Like `find`, but only in the rows under `above`, so a title cannot match first.
fn find_below(buffer: &Buffer, needle: &str, above: u16) -> Option<(u16, u16)> {
    (above + 1..buffer.area.height).find_map(|y| {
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
    let app = App::new("mdlive".to_string(), Some(Mode::Code), 1);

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
    let mut app = App::new("mdlive".to_string(), Some(Mode::Code), 1);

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
    let loading = App::new("mdlive".to_string(), Some(Mode::Code), 1);
    let menu = App::new("mdlive".to_string(), None, 1);
    let prose = App::new("mdlive".to_string(), Some(Mode::Words(50)), 1);

    for (cols, rows) in [(1, 1), (10, 3), (20, 5), (30, 4), (60, 8)] {
        for app in [&loading, &typing, &paused, &result, &menu, &prose] {
            render(app, cols, rows, 9.0);
        }
    }
}

fn started(mode: Option<Mode>) -> App {
    App::new("mdlive".to_string(), mode, 3)
}

fn press_char(app: &mut App, c: char, seconds: f64) {
    key(app, KeyCode::Char(c), seconds);
}

/// The rows of text inside the typing frame, without the frame.
fn frame_rows(buffer: &Buffer) -> Vec<String> {
    (2..buffer.area.height.saturating_sub(2))
        .map(|y| row(buffer, y))
        .filter(|line| line.starts_with('│'))
        .map(|line| line.trim_matches(|c| c == '│' || c == ' ').to_string())
        .collect()
}

#[test]
fn with_no_mode_the_menu_opens_with_the_marker_on_code() {
    let app = started(None);

    let buffer = render(&app, 80, 24, 0.0);

    assert_eq!(app.screen(), Screen::Menu);
    for needle in [
        "[code]",
        "time 30",
        "words 50",
        "quote any",
        "zen",
        "██████╗",
    ] {
        assert!(
            find(&buffer, needle).is_some(),
            "{needle}\n{}",
            screen_text(&buffer)
        );
    }
}

#[test]
fn the_menu_moves_the_marker_and_changes_the_option() {
    let mut app = started(None);

    press_char(&mut app, 'j', 0.0);
    press_char(&mut app, 'l', 0.0);
    assert!(find(&render(&app, 80, 24, 0.0), "[time 60]").is_some());
    press_char(&mut app, 'h', 0.0);
    assert!(find(&render(&app, 80, 24, 0.0), "[time 30]").is_some());
    press_char(&mut app, 'h', 0.0);
    assert!(find(&render(&app, 80, 24, 0.0), "[time 15]").is_some());

    key(&mut app, KeyCode::Enter, 0.0);
    assert_eq!(app.screen(), Screen::Typing);
    assert!(find(&render(&app, 80, 24, 0.0), "time · 15 s").is_some());
}

#[test]
fn a_time_test_ends_on_the_clock() {
    let mut app = started(Some(Mode::Time(30)));
    let first = app.test().text().chars().next().unwrap();
    press_char(&mut app, first, 0.0);

    app.tick(at(29.0));
    assert_eq!(app.screen(), Screen::Typing);
    app.tick(at(30.5));

    assert_eq!(app.screen(), Screen::Result);
    assert_eq!(app.test().score().unwrap().duration, at(30.0));
}

#[test]
fn a_words_test_has_that_many_words() {
    let app = started(Some(Mode::Words(10)));

    assert_eq!(app.test().text().split(' ').count(), 10);
}

#[test]
fn a_quote_names_its_book_and_has_no_line_numbers() {
    let app = started(Some(Mode::Quote(QuoteLength::Short)));
    let text = app.test().text();
    let first_word = text.split(' ').next().unwrap().to_string();

    let buffer = render(&app, 140, 36, 0.0);

    let (_, title_row) = find(&buffer, " · ").unwrap();
    assert_eq!(title_row, 1, "{}", screen_text(&buffer));
    let (x, _) = find_below(&buffer, &format!("{first_word} "), title_row).unwrap();
    assert_eq!(x, 2, "{}", screen_text(&buffer));
}

#[test]
fn prose_wraps_between_words() {
    let app = started(Some(Mode::Words(100)));

    let rows = frame_rows(&render(&app, 80, 24, 0.0));

    let shown: Vec<&str> = rows.iter().flat_map(|row| row.split_whitespace()).collect();
    let text = app.test().text();
    let expected: Vec<&str> = text.split(' ').take(shown.len()).collect();
    assert!(rows.len() > 3);
    assert_eq!(shown, expected);
}

#[test]
fn zen_takes_free_typing_and_tab_ends_it() {
    let mut app = started(Some(Mode::Zen));
    for (n, c) in "hello".chars().enumerate() {
        press_char(&mut app, c, n as f64);
    }

    key(&mut app, KeyCode::Tab, 5.0);

    assert_eq!(app.screen(), Screen::Result);
    assert_eq!(app.test().text(), "hello");
}

#[test]
fn m_on_the_result_goes_back_to_the_menu() {
    let mut app = started(Some(Mode::Words(3)));
    let text = app.test().text();
    for (n, c) in text.chars().enumerate() {
        press_char(&mut app, c, n as f64);
    }
    assert_eq!(app.screen(), Screen::Result);

    press_char(&mut app, 'm', 9.0);

    assert_eq!(app.screen(), Screen::Menu);
}

#[test]
fn code_from_the_menu_waits_for_the_folder_then_starts() {
    let mut app = started(None);

    key(&mut app, KeyCode::Enter, 0.0);
    assert_eq!(app.screen(), Screen::Loading);
    app.loaded(Ok(vec![challenge(MAIN, 10)]));

    assert_eq!(app.screen(), Screen::Typing);
}

#[test]
fn a_folder_error_waits_until_code_is_chosen() {
    let mut app = started(None);
    app.loaded(Err("nothing to type in mdlive".to_string()));
    assert!(!app.should_quit());

    key(&mut app, KeyCode::Enter, 0.0);

    assert!(app.should_quit());
    assert_eq!(app.error(), Some("nothing to type in mdlive"));
}

#[test]
fn the_next_words_test_has_new_words() {
    let mut app = started(Some(Mode::Words(5)));
    let first = app.test().text();
    for (n, c) in first.chars().enumerate() {
        press_char(&mut app, c, n as f64);
    }

    key(&mut app, KeyCode::Tab, 99.0);

    assert_eq!(app.screen(), Screen::Typing);
    assert_ne!(app.test().text(), first);
}

#[test]
fn the_result_shows_the_chart_frame_with_its_legend() {
    let mut app = loaded(vec![challenge(MAIN, 10)]);
    type_text(&mut app, MAIN, 0.0);

    for (cols, rows) in [(140, 36), (80, 24)] {
        let buffer = render(&app, cols, rows, 9.0);
        for needle in ["wpm per second", "net", "█"] {
            assert!(
                find(&buffer, needle).is_some(),
                "{cols}: {needle}\n{}",
                screen_text(&buffer)
            );
        }
    }
}

fn recorded(mode: &str, wpm: f64, at: i64) -> retype::history::Entry {
    retype::history::Entry {
        at,
        mode: mode.to_string(),
        wpm,
        raw: wpm + 3.0,
        accuracy: 97.0,
        consistency: 80.0,
        errors: 0,
        seconds: 30.0,
        source: None,
        language: None,
    }
}

#[test]
fn a_finished_test_is_recorded_once_with_its_mode_and_source() {
    let mut app = loaded(vec![challenge(MAIN, 10)]);
    app.set_history(Vec::new(), 1_000_000, 0);

    let end = type_text(&mut app, MAIN, 0.0);

    let saved = app.take_unsaved();
    assert_eq!(saved.len(), 1);
    let entry = &saved[0];
    assert_eq!(entry.mode, "code");
    assert_eq!(entry.source.as_deref(), Some("mdlive"));
    assert_eq!(entry.language.as_deref(), Some("rust"));
    assert_eq!(entry.at, 1_000_000 + (end - 0.2).floor() as i64);
    assert!(entry.wpm > 0.0);
    assert!(app.take_unsaved().is_empty());
    assert_eq!(app.history().len(), 1);
}

#[test]
fn a_prose_test_is_recorded_with_its_option_and_no_source() {
    let mut app = started(Some(Mode::Words(3)));
    let text = app.test().text();
    for (n, c) in text.chars().enumerate() {
        press_char(&mut app, c, n as f64);
    }

    let saved = app.take_unsaved();

    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].mode, "words 3");
    assert_eq!(saved[0].source, None);
}

#[test]
fn s_opens_the_history_and_esc_goes_back() {
    let mut app = started(None);
    app.set_history(
        vec![
            recorded("code", 74.0, 1_762_950_000),
            recorded("time 30", 70.0, 1_762_960_000),
        ],
        0,
        0,
    );

    press_char(&mut app, 's', 0.0);
    assert_eq!(app.screen(), Screen::History);
    for (cols, rows) in [(140, 36), (80, 24)] {
        let buffer = render(&app, cols, rows, 0.0);
        for needle in ["wpm by test", "personal bests", "recent", "time 30", "74"] {
            assert!(
                find(&buffer, needle).is_some(),
                "{cols}: {needle}\n{}",
                screen_text(&buffer)
            );
        }
    }

    key(&mut app, KeyCode::Esc, 0.0);
    assert_eq!(app.screen(), Screen::Menu);
}

#[test]
fn the_menu_counts_the_tests_and_names_the_best() {
    let mut app = started(None);
    app.set_history(
        vec![recorded("code", 74.0, 1), recorded("zen", 58.0, 2)],
        0,
        0,
    );

    let buffer = render(&app, 140, 36, 0.0);

    assert!(
        find(&buffer, "2 tests · best 74 wpm").is_some(),
        "{}",
        screen_text(&buffer)
    );
}

#[test]
fn an_empty_history_says_so() {
    let mut app = started(None);
    press_char(&mut app, 's', 0.0);

    let buffer = render(&app, 80, 24, 0.0);

    assert!(
        find(&buffer, "no tests yet").is_some(),
        "{}",
        screen_text(&buffer)
    );
}

#[test]
fn j_scrolls_the_recent_tests() {
    let mut app = started(None);
    let entries: Vec<_> = (0..40)
        .map(|n| recorded(&format!("words {n}"), 50.0, i64::from(n) * 86_400))
        .collect();
    app.set_history(entries, 0, 0);
    press_char(&mut app, 's', 0.0);
    assert!(find(&render(&app, 80, 24, 0.0), "words 39").is_some());

    press_char(&mut app, 'j', 0.0);

    let buffer = render(&app, 80, 24, 0.0);
    assert!(
        find(&buffer, "words 39").is_none(),
        "{}",
        screen_text(&buffer)
    );
    assert!(find(&buffer, "words 38").is_some());
}

#[test]
fn a_date_shows_in_the_local_offset() {
    let mut app = started(None);
    app.set_history(vec![recorded("zen", 50.0, 1_762_905_600)], 0, -5 * 3600);
    press_char(&mut app, 's', 0.0);

    let buffer = render(&app, 80, 24, 0.0);

    assert!(
        find(&buffer, "Nov 11").is_some(),
        "{}",
        screen_text(&buffer)
    );
}

#[test]
fn a_test_under_a_second_is_not_recorded() {
    let mut app = started(Some(Mode::Zen));
    for (n, c) in "hello".chars().enumerate() {
        press_char(&mut app, c, n as f64 * 0.002);
    }

    key(&mut app, KeyCode::Tab, 0.02);

    assert_eq!(app.screen(), Screen::Result);
    assert!(app.take_unsaved().is_empty());
    assert!(app.history().is_empty());
}

/// `名` takes two cells, so `b` sits three cells to the right of `a`.
const WIDE: &str = "a名bc";

fn wide_start(buffer: &Buffer) -> (u16, u16) {
    find(buffer, "a名").unwrap_or_else(|| panic!("{}", screen_text(buffer)))
}

#[test]
fn the_text_after_a_wide_character_starts_two_cells_to_its_right() {
    let app = loaded(vec![challenge(WIDE, 1)]);

    let buffer = render(&app, 140, 36, 0.0);
    let (x, y) = wide_start(&buffer);

    assert_eq!(buffer[(x + 1, y)].symbol(), "名");
    assert_eq!(buffer[(x + 3, y)].symbol(), "b", "{}", screen_text(&buffer));
    assert_eq!(buffer[(x + 4, y)].symbol(), "c", "{}", screen_text(&buffer));
}

#[test]
fn the_cursor_on_a_wide_character_marks_its_cell_only() {
    let mut app = loaded(vec![challenge(WIDE, 1)]);
    key(&mut app, KeyCode::Char('a'), 0.0);

    let buffer = render(&app, 140, 36, 0.2);
    let (x, y) = wide_start(&buffer);

    assert_eq!(buffer[(x + 1, y)].symbol(), "名");
    assert_eq!(buffer[(x + 1, y)].bg, theme::CURSOR);
    assert_eq!(buffer[(x + 3, y)].symbol(), "b", "{}", screen_text(&buffer));
    assert_eq!(buffer[(x + 3, y)].fg, theme::PENDING);
    assert_ne!(buffer[(x + 3, y)].bg, theme::CURSOR);
}

#[test]
fn typing_past_a_wide_character_marks_it_and_moves_the_cursor_two_cells() {
    let mut app = loaded(vec![challenge(WIDE, 1)]);
    type_text(&mut app, "a名b", 0.0);

    let buffer = render(&app, 140, 36, 1.0);
    let (x, y) = wide_start(&buffer);

    assert_eq!(buffer[(x + 1, y)].symbol(), "名");
    assert_eq!(buffer[(x + 1, y)].fg, theme::TEXT);
    assert_eq!(buffer[(x + 3, y)].symbol(), "b", "{}", screen_text(&buffer));
    assert_eq!(buffer[(x + 3, y)].fg, theme::TEXT);
    assert_eq!(buffer[(x + 4, y)].symbol(), "c", "{}", screen_text(&buffer));
    assert_eq!(buffer[(x + 4, y)].bg, theme::CURSOR);
}

#[test]
fn a_mistyped_wide_character_is_marked_wrong_and_the_cursor_moves_past_it() {
    let mut app = loaded(vec![challenge(WIDE, 1)]);
    type_text(&mut app, "ax", 0.0);

    let buffer = render(&app, 140, 36, 1.0);
    let (x, y) = wide_start(&buffer);

    assert_eq!(buffer[(x + 1, y)].symbol(), "名");
    assert_eq!(buffer[(x + 1, y)].fg, theme::WRONG);
    assert_eq!(buffer[(x + 1, y)].bg, theme::WRONG_BG);
    assert_eq!(buffer[(x + 3, y)].symbol(), "b", "{}", screen_text(&buffer));
    assert_eq!(buffer[(x + 3, y)].bg, theme::CURSOR);
}

#[test]
fn a_line_with_a_wide_character_wraps_by_its_cells() {
    // At 80 columns the code row holds 73 cells after the frame, the padding and a gutter of
    // three. The line has 75 characters in 76 cells, so it must wrap before `END`.
    let text = format!("名{}END", "y".repeat(71));
    let app = loaded(vec![challenge(&text, 1)]);

    let buffer = render(&app, 80, 24, 0.0);

    assert!(find(&buffer, "END").is_some(), "{}", screen_text(&buffer));
}
