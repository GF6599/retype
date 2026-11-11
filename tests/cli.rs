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
