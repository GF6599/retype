#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::ffi::OsString;
use std::fs;
use std::path::PathBuf;

use retype::history::{self, Entry, bests, languages};
use tempfile::TempDir;

fn entry(mode: &str, wpm: f64, language: Option<&str>) -> Entry {
    Entry {
        at: 1_762_950_000,
        mode: mode.to_string(),
        wpm,
        raw: wpm + 2.0,
        accuracy: 97.5,
        consistency: 80.0,
        errors: 1,
        seconds: 31.0,
        source: language.map(|_| "mdlive".to_string()),
        language: language.map(str::to_string),
    }
}

#[test]
fn the_file_lives_in_the_data_folder() {
    assert_eq!(
        history::path(
            Some(OsString::from("/data")),
            Some(OsString::from("/home/me"))
        ),
        Some(PathBuf::from("/data/retype/history.jsonl"))
    );
    assert_eq!(
        history::path(None, Some(OsString::from("/home/me"))),
        Some(PathBuf::from("/home/me/.local/share/retype/history.jsonl"))
    );
    assert_eq!(history::path(None, None), None);
}

#[test]
fn appended_entries_read_back_in_order() {
    let folder = TempDir::new().unwrap();
    let file = folder.path().join("retype/history.jsonl");

    history::append(&file, &entry("code", 61.0, Some("rust"))).unwrap();
    history::append(&file, &entry("time 30", 70.0, None)).unwrap();

    assert_eq!(
        history::read(&file).unwrap(),
        [
            entry("code", 61.0, Some("rust")),
            entry("time 30", 70.0, None)
        ]
    );
}

#[test]
fn a_missing_file_is_an_empty_history() {
    let folder = TempDir::new().unwrap();

    assert_eq!(
        history::read(&folder.path().join("none.jsonl")).unwrap(),
        []
    );
}

#[test]
fn a_damaged_line_is_skipped() {
    let folder = TempDir::new().unwrap();
    let file = folder.path().join("history.jsonl");
    history::append(&file, &entry("zen", 50.0, None)).unwrap();
    let mut text = fs::read_to_string(&file).unwrap();
    text.push_str("{\"at\":17629");
    fs::write(&file, text).unwrap();

    assert_eq!(history::read(&file).unwrap(), [entry("zen", 50.0, None)]);
}

#[test]
fn the_best_of_each_mode_is_its_fastest_test() {
    let all = [
        entry("code", 61.0, Some("rust")),
        entry("time 30", 70.0, None),
        entry("code", 74.0, Some("rust")),
        entry("time 30", 65.0, None),
    ];

    let best: Vec<(String, f64)> = bests(&all)
        .into_iter()
        .map(|e| (e.mode.clone(), e.wpm))
        .collect();

    assert_eq!(
        best,
        [("code".to_string(), 74.0), ("time 30".to_string(), 70.0)]
    );
}

#[test]
fn languages_give_the_mean_speed_of_their_code_tests() {
    let all = [
        entry("code", 60.0, Some("rust")),
        entry("code", 70.0, Some("rust")),
        entry("code", 50.0, Some("typescript")),
        entry("words 50", 90.0, None),
    ];

    assert_eq!(
        languages(&all),
        [
            ("rust".to_string(), 65.0, 2),
            ("typescript".to_string(), 50.0, 1)
        ]
    );
}
