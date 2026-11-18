#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use retype::language::Language;
use retype::source::{Filter, SourceError, collect};
use tempfile::TempDir;

fn write(root: &Path, relative: &str, contents: &[u8]) {
    let file = root.join(relative);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, contents).unwrap();
}

fn listed(root: &Path, filter: &Filter) -> Vec<PathBuf> {
    collect(root, filter)
        .expect("the folder has text to type")
        .into_iter()
        .map(|file| file.relative)
        .collect()
}

fn all() -> Filter {
    Filter::default()
}

#[test]
fn a_plain_folder_with_no_git_repository_gives_its_text_files() {
    let root = TempDir::new().unwrap();
    write(root.path(), "src/main.rs", b"fn main() {}\n");
    write(root.path(), "notes.txt", b"plain text\n");

    assert_eq!(
        listed(root.path(), &all()),
        [PathBuf::from("notes.txt"), PathBuf::from("src/main.rs")]
    );
}

#[test]
fn gitignore_rules_apply_in_a_folder_with_no_git_repository() {
    let root = TempDir::new().unwrap();
    write(root.path(), ".gitignore", b"build/\n");
    write(root.path(), "build/out.rs", b"fn generated() {}\n");
    write(root.path(), "lib.rs", b"fn kept() {}\n");

    assert_eq!(listed(root.path(), &all()), [PathBuf::from("lib.rs")]);
}

#[test]
fn a_git_repository_with_no_remote_gives_its_files_and_not_the_git_folder() {
    let root = TempDir::new().unwrap();
    let init = Command::new("git")
        .args(["init", "--quiet"])
        .current_dir(root.path())
        .status()
        .expect("git runs");
    assert!(init.success());
    write(root.path(), ".gitignore", b"*.log\n");
    write(root.path(), "app.py", b"def run():\n    pass\n");
    write(root.path(), "debug.log", b"noise\n");

    assert!(root.path().join(".git/HEAD").is_file());
    assert_eq!(listed(root.path(), &all()), [PathBuf::from("app.py")]);
}

#[test]
fn the_retype_ignore_file_excludes_vendored_code() {
    let root = TempDir::new().unwrap();
    write(root.path(), ".retypeignore", b"/vendor/\n");
    write(root.path(), "vendor/dep.go", b"package dep\n");
    write(root.path(), "main.go", b"package main\n");

    assert_eq!(listed(root.path(), &all()), [PathBuf::from("main.go")]);
}

#[test]
fn binary_lock_minified_and_oversized_files_are_skipped() {
    let root = TempDir::new().unwrap();
    write(root.path(), "logo.png", b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR");
    write(
        root.path(),
        "utf8-with-nul.dat",
        b"valid text\0with a NUL byte\n",
    );
    write(root.path(), "Cargo.lock", b"version = 4\n");
    write(root.path(), "pnpm-lock.yaml", b"lockfileVersion: '9.0'\n");
    write(root.path(), "vendor.min.js", b"var a=1;\n");
    let oversized = "x".repeat(retype::source::MAX_FILE_BYTES as usize + 1);
    write(root.path(), "huge.rs", oversized.as_bytes());
    write(root.path(), "small.rs", b"fn small() {}\n");

    assert_eq!(listed(root.path(), &all()), [PathBuf::from("small.rs")]);
}

#[test]
fn one_file_gives_that_file() {
    let root = TempDir::new().unwrap();
    write(root.path(), "one.ts", b"export const one = 1;\n");
    write(root.path(), "two.ts", b"export const two = 2;\n");

    let files = collect(&root.path().join("one.ts"), &all()).unwrap();

    assert_eq!(files.len(), 1);
    assert_eq!(files[0].relative, PathBuf::from("one.ts"));
    assert_eq!(files[0].language, Some(Language::TypeScript));
}

#[test]
fn the_language_filter_keeps_only_the_named_languages() {
    let root = TempDir::new().unwrap();
    write(root.path(), "a.rs", b"fn a() {}\n");
    write(root.path(), "b.py", b"def b(): pass\n");
    write(root.path(), "c.md", b"# c\n");
    let filter = Filter {
        languages: vec![Language::Python],
    };

    assert_eq!(listed(root.path(), &filter), [PathBuf::from("b.py")]);
}

#[test]
fn a_folder_with_nothing_to_type_is_an_error_that_names_it() {
    let root = TempDir::new().unwrap();
    write(root.path(), "Cargo.lock", b"version = 4\n");

    let error = collect(root.path(), &all()).unwrap_err();

    assert!(matches!(error, SourceError::NothingToType(_)), "{error:?}");
    assert!(
        error
            .to_string()
            .contains(&root.path().display().to_string())
    );
}

#[test]
fn a_missing_path_is_an_error() {
    let root = TempDir::new().unwrap();

    let error = collect(&root.path().join("absent"), &all()).unwrap_err();

    assert!(matches!(error, SourceError::NotFound(_)), "{error:?}");
}

#[test]
fn hidden_files_and_folders_are_skipped_so_secrets_stay_off_the_screen() {
    let root = TempDir::new().unwrap();
    write(root.path(), ".env", b"TOKEN=secret\n");
    write(root.path(), ".config/settings.toml", b"key = 1\n");
    write(root.path(), "app.rs", b"fn app() {}\n");

    assert_eq!(listed(root.path(), &all()), [PathBuf::from("app.rs")]);
}

#[test]
fn a_path_with_a_control_character_is_skipped_so_its_name_cannot_drive_the_terminal() {
    let root = TempDir::new().unwrap();
    write(root.path(), "main.rs", b"fn main() {}\n");
    write(root.path(), "a\x1b]0;title\x07.rs", b"fn a() {}\n");
    write(root.path(), "b\x1b[2J/lib.rs", b"fn b() {}\n");

    assert_eq!(listed(root.path(), &all()), [PathBuf::from("main.rs")]);
}

#[cfg(unix)]
#[test]
fn a_symlink_is_skipped_so_the_walk_stays_inside_the_folder() {
    let outside = TempDir::new().unwrap();
    write(outside.path(), "key.rs", b"fn secret() {}\n");
    let root = TempDir::new().unwrap();
    write(root.path(), "main.rs", b"fn main() {}\n");
    std::os::unix::fs::symlink(outside.path().join("key.rs"), root.path().join("link.rs")).unwrap();
    std::os::unix::fs::symlink(outside.path(), root.path().join("linked")).unwrap();

    assert_eq!(listed(root.path(), &all()), [PathBuf::from("main.rs")]);
}

#[cfg(unix)]
#[test]
fn a_fifo_is_skipped_without_waiting_for_a_writer() {
    let root = TempDir::new().unwrap();
    write(root.path(), "main.rs", b"fn main() {}\n");
    let made = Command::new("mkfifo")
        .arg(root.path().join("pipe.rs"))
        .status()
        .unwrap();
    assert!(made.success());

    let folder = root.path().to_path_buf();
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || sender.send(listed(&folder, &all())));
    let files = receiver
        .recv_timeout(std::time::Duration::from_secs(10))
        .expect("the walk does not open the fifo");

    assert_eq!(files, [PathBuf::from("main.rs")]);
}
