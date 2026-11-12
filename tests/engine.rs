#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::time::Duration;

use retype::engine::{Key, Limit, Mark, Score, Test, consistency};

fn at(seconds: f64) -> Duration {
    Duration::from_secs_f64(seconds)
}

fn close(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() < 0.01,
        "expected {expected}, got {actual}"
    );
}

/// Types `keys` at the given times, where `\x08` stands for Backspace and `\n` for Enter.
fn typed(text: &str, limit: Limit, keys: &[(char, f64)]) -> Test {
    let mut test = Test::new(text, limit);
    for &(key, seconds) in keys {
        let key = match key {
            '\x08' => Key::Backspace,
            '\n' => Key::Enter,
            other => Key::Char(other),
        };
        test.press(key, at(seconds));
    }
    test
}

fn score(test: &Test) -> &Score {
    test.score().expect("the test is over")
}

#[test]
fn a_clean_run_scores_full_accuracy() {
    let keys: Vec<(char, f64)> = "abcdef"
        .chars()
        .zip(0..)
        .map(|(c, s)| (c, s.into()))
        .collect();
    let test = typed("abcdef", Limit::Text, &keys);

    let score = score(&test);
    assert_eq!(score.duration, at(5.0));
    close(score.net_wpm, 14.4);
    close(score.raw_wpm, 14.4);
    close(score.accuracy, 100.0);
    assert_eq!(score.errors, 0);
}

#[test]
fn a_corrected_error_lowers_accuracy_but_not_the_net_count() {
    let test = typed(
        "abc",
        Limit::Text,
        &[
            ('a', 0.0),
            ('x', 1.0),
            ('\x08', 2.0),
            ('b', 3.0),
            ('c', 4.0),
        ],
    );

    let score = score(&test);
    assert_eq!(test.marks(), [Mark::Correct, Mark::Correct, Mark::Correct]);
    close(score.net_wpm, 9.0);
    close(score.raw_wpm, 12.0);
    close(score.accuracy, 75.0);
    assert_eq!(score.errors, 1);
}

#[test]
fn an_uncorrected_error_stays_wrong_and_lowers_the_net_speed() {
    let test = typed("abc", Limit::Text, &[('a', 0.0), ('x', 1.0), ('c', 2.0)]);

    let score = score(&test);
    assert_eq!(test.marks(), [Mark::Correct, Mark::Wrong, Mark::Correct]);
    close(score.net_wpm, 12.0);
    close(score.raw_wpm, 18.0);
    close(score.accuracy, 66.67);
    assert_eq!(score.errors, 1);
}

#[test]
fn a_timed_test_stops_at_its_limit_and_ignores_later_keys() {
    let test = typed(
        "abcdefgh",
        Limit::Time(at(3.0)),
        &[('a', 0.0), ('b', 1.0), ('c', 2.0), ('d', 4.0)],
    );

    let score = score(&test);
    assert_eq!(score.duration, at(3.0));
    assert_eq!(
        &test.marks()[..4],
        [Mark::Correct, Mark::Correct, Mark::Correct, Mark::Pending]
    );
    close(score.net_wpm, 12.0);
}

#[test]
fn a_tick_past_the_limit_ends_a_timed_test_with_no_key() {
    let mut test = typed("abcdefgh", Limit::Time(at(3.0)), &[('a', 0.0), ('b', 1.0)]);
    assert!(!test.is_over());

    test.tick(at(2.5));
    assert!(!test.is_over());
    test.tick(at(3.5));

    assert!(test.is_over());
    assert_eq!(score(&test).duration, at(3.0));
}

#[test]
fn a_timed_test_also_ends_at_the_end_of_its_text() {
    let test = typed("ab", Limit::Time(at(60.0)), &[('a', 0.0), ('b', 1.0)]);

    assert!(test.is_over());
    assert_eq!(score(&test).duration, at(1.0));
}

#[test]
fn a_test_with_no_limit_ends_only_when_finished() {
    let mut test = typed("ab", Limit::None, &[('a', 0.0)]);
    assert!(!test.is_over());

    test.finish(at(2.0));

    assert!(test.is_over());
    assert_eq!(score(&test).duration, at(2.0));
}

#[test]
fn enter_skips_the_indentation_of_the_next_line() {
    let text = "if x {\n    y\n}";
    let keys: Vec<(char, f64)> = "if x {\ny\n}"
        .chars()
        .zip(0..)
        .map(|(c, s)| (c, s.into()))
        .collect();
    let test = typed(text, Limit::Text, &keys);

    assert!(test.is_over());
    let skipped: Vec<usize> = test
        .marks()
        .iter()
        .enumerate()
        .filter(|(_, mark)| **mark == Mark::Skipped)
        .map(|(index, _)| index)
        .collect();
    assert_eq!(skipped, [7, 8, 9, 10]);
    assert_eq!(score(&test).errors, 0);
    close(score(&test).accuracy, 100.0);
}

#[test]
fn backspace_after_a_line_end_goes_back_over_the_skipped_indentation() {
    let mut test = typed("{\n    y\n}", Limit::Text, &[('{', 0.0), ('\n', 1.0)]);
    assert_eq!(test.cursor(), 6);

    test.press(Key::Backspace, at(2.0));

    assert_eq!(test.cursor(), 1);
    assert!(test.marks()[1..].iter().all(|mark| *mark == Mark::Pending));
}

#[test]
fn a_wrong_key_on_a_line_end_is_wrong_and_still_skips_the_indentation() {
    let test = typed("{\n  y}", Limit::Text, &[('{', 0.0), ('x', 1.0)]);

    assert_eq!(test.marks()[1], Mark::Wrong);
    assert_eq!(test.cursor(), 4);
}

#[test]
fn backspace_at_the_start_does_nothing() {
    let test = typed("ab", Limit::Text, &[('\x08', 0.0), ('a', 1.0)]);

    assert_eq!(test.cursor(), 1);
    assert_eq!(test.marks(), [Mark::Correct, Mark::Pending]);
}

#[test]
fn each_started_second_gives_a_sample() {
    let test = typed("abc", Limit::Text, &[('a', 0.0), ('x', 0.5), ('c', 1.5)]);

    let seconds = &score(&test).seconds;
    assert_eq!(seconds.len(), 2);
    close(seconds[0].raw_wpm, 24.0);
    close(seconds[1].raw_wpm, 24.0);
    assert_eq!((seconds[0].errors, seconds[1].errors), (1, 0));
    close(seconds[0].average_wpm, 12.0);
    close(seconds[1].average_wpm, 16.0);
    close(seconds[0].net_wpm, 12.0);
    close(seconds[1].net_wpm, 24.0);
}

#[test]
fn even_typing_is_more_consistent_than_uneven_typing() {
    let text = "abcdefgh";
    let even: Vec<(char, f64)> = text
        .chars()
        .zip(0..)
        .map(|(c, s)| (c, f64::from(s) * 0.5))
        .collect();
    let uneven: Vec<(char, f64)> = text
        .chars()
        .zip([0.0, 0.1, 0.2, 0.3, 1.5, 2.8, 3.0, 3.5])
        .collect();

    let even = score(&typed(text, Limit::Text, &even)).consistency;
    let uneven = score(&typed(text, Limit::Text, &uneven)).consistency;

    assert!(even > uneven, "even {even}, uneven {uneven}");
}

#[test]
fn consistency_follows_the_formula() {
    close(consistency(&[60.0, 60.0, 60.0]), 100.0);
    close(consistency(&[30.0, 90.0]), 50.10);
    close(consistency(&[]), 0.0);
    close(consistency(&[0.0, 0.0]), 0.0);
}

#[test]
fn a_test_of_one_key_has_no_duration_and_no_speed() {
    let test = typed("a", Limit::Text, &[('a', 0.0)]);

    let score = score(&test);
    assert_eq!(score.duration, Duration::ZERO);
    close(score.net_wpm, 0.0);
    close(score.raw_wpm, 0.0);
}

#[test]
fn a_test_finished_with_no_key_has_full_accuracy_and_no_speed() {
    let mut test = Test::new("abc", Limit::None);
    test.finish(at(5.0));

    let score = score(&test);
    close(score.accuracy, 100.0);
    close(score.net_wpm, 0.0);
    assert_eq!(score.errors, 0);
}

#[test]
fn keys_after_the_end_change_nothing() {
    let mut test = typed("ab", Limit::Text, &[('a', 0.0), ('b', 1.0)]);
    let before = score(&test).clone();

    test.press(Key::Backspace, at(2.0));
    test.press(Key::Char('z'), at(3.0));

    assert_eq!(score(&test), &before);
    assert_eq!(test.marks(), [Mark::Correct, Mark::Correct]);
}

#[test]
fn a_key_at_the_very_end_counts_in_the_last_second() {
    let keys: Vec<(char, f64)> = "abcdef"
        .chars()
        .zip(0..)
        .map(|(c, s)| (c, s.into()))
        .collect();
    let test = typed("abcdef", Limit::Text, &keys);

    let raw: Vec<f64> = score(&test)
        .seconds
        .iter()
        .map(|second| second.raw_wpm)
        .collect();
    assert_eq!(raw.len(), 5);
    for (actual, expected) in raw.iter().zip([12.0, 12.0, 12.0, 12.0, 24.0]) {
        close(*actual, expected);
    }
}

#[test]
fn a_key_on_a_text_with_nothing_to_type_ends_the_test() {
    for text in ["", "    "] {
        let mut test = Test::new(text, Limit::Text);

        test.press(Key::Char('a'), at(0.0));

        assert!(test.is_over(), "{text:?}");
        assert_eq!(score(&test).errors, 0);
    }
}

#[test]
fn a_snapshot_scores_a_running_test_without_ending_it() {
    let test = typed("abcdef", Limit::Text, &[('a', 0.0), ('x', 1.0), ('c', 2.0)]);

    let live = test.snapshot(at(4.0));

    assert!(!test.is_over());
    assert_eq!(live.duration, at(4.0));
    close(live.net_wpm, 6.0);
    assert_eq!(live.errors, 1);
}

#[test]
fn a_snapshot_before_the_first_key_is_empty() {
    let test = Test::new("abc", Limit::Text);

    let live = test.snapshot(at(9.0));

    assert_eq!(live.duration, Duration::ZERO);
    close(live.net_wpm, 0.0);
}

#[test]
fn a_free_test_takes_every_key_as_typed_text() {
    let mut test = Test::free();
    for (key, seconds) in [
        (Key::Char('h'), 0.0),
        (Key::Char('x'), 1.0),
        (Key::Backspace, 2.0),
        (Key::Char('i'), 3.0),
        (Key::Enter, 4.0),
    ] {
        test.press(key, at(seconds));
    }
    assert!(!test.is_over());
    assert_eq!(test.text(), "hi\n");
    assert!(test.marks().iter().all(|mark| *mark == Mark::Correct));

    test.finish(at(5.0));

    let score = score(&test);
    close(score.net_wpm, 3.0 / 5.0 / (5.0 / 60.0));
    close(score.accuracy, 100.0);
    assert_eq!(score.errors, 0);
}
