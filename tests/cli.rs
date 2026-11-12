#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::process::{Command, Output};

fn retype(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_retype"))
        .args(args)
        .output()
        .expect("the retype binary runs")
}

#[test]
fn version_names_the_tool_and_its_version() {
    let output = retype(&["--version"]);

    assert!(output.status.success());
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        format!("retype {}", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn help_names_the_folder_argument() {
    let output = retype(&["--help"]);

    assert!(output.status.success());
    let help = String::from_utf8_lossy(&output.stdout);
    assert!(help.contains("[PATH]"), "{help}");
}

#[test]
fn an_unknown_flag_is_a_usage_error() {
    let output = retype(&["--no-such-flag"]);

    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn list_prints_the_files_that_give_challenges() {
    let root = tempfile::TempDir::new().unwrap();
    std::fs::write(root.path().join("b.rs"), "fn b() {}\n").unwrap();
    std::fs::write(root.path().join("a.py"), "def a(): pass\n").unwrap();

    let output = retype(&["--list", root.path().to_str().unwrap()]);

    assert!(output.status.success());
    assert_eq!(String::from_utf8_lossy(&output.stdout), "a.py\nb.rs\n");
}

#[test]
fn a_folder_with_nothing_to_type_fails_with_a_message() {
    let root = tempfile::TempDir::new().unwrap();

    let output = retype(&["--list", root.path().to_str().unwrap()]);

    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.starts_with("retype: "), "{stderr}");
    assert!(stderr.contains("nothing to type"), "{stderr}");
}

#[test]
fn an_unknown_language_is_a_usage_error() {
    let output = retype(&["--langs", "cobol", "."]);

    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("invalid value 'cobol'"), "{stderr}");
}

#[test]
fn two_mode_flags_are_a_usage_error() {
    let output = retype(&["--time", "30", "--zen"]);

    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn a_time_of_zero_is_a_usage_error() {
    let output = retype(&["--time", "0"]);

    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn export_prints_the_history_file() {
    let data = tempfile::TempDir::new().unwrap();
    let file = data.path().join("retype/history.jsonl");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, "{\"line\":1}\n{\"line\":2}\n").unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_retype"))
        .arg("--export")
        .env("XDG_DATA_HOME", data.path())
        .output()
        .unwrap();

    assert!(output.status.success());
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "{\"line\":1}\n{\"line\":2}\n"
    );
}
