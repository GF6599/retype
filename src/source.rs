use std::fmt;
use std::fs::{File, Metadata};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use ignore::WalkBuilder;

use crate::language::Language;

/// A larger file is almost always generated or data, and not code that a person wrote.
pub const MAX_FILE_BYTES: u64 = 256 * 1024;

/// Holds gitignore patterns for files that are in the repository but are not worth typing,
/// such as vendored code.
pub const IGNORE_FILE: &str = ".retypeignore";

/// Enough of the start of a file to tell text from binary, as git does.
const SNIFF_BYTES: usize = 8 * 1024;

const LOCK_FILES: &[&str] = &[
    "Cargo.lock",
    "package-lock.json",
    "pnpm-lock.yaml",
    "yarn.lock",
    "bun.lock",
    "bun.lockb",
    "go.sum",
    "poetry.lock",
    "uv.lock",
    "Gemfile.lock",
    "composer.lock",
    "flake.lock",
];

const MINIFIED_SUFFIXES: &[&str] = &[".min.js", ".min.css"];

/// An empty language list keeps every file.
#[derive(Debug, Default)]
pub struct Filter {
    pub languages: Vec<Language>,
}

impl Filter {
    fn admits(&self, language: Option<Language>) -> bool {
        self.languages.is_empty() || language.is_some_and(|l| self.languages.contains(&l))
    }
}

#[derive(Debug)]
pub struct SourceFile {
    pub path: PathBuf,
    /// The path under the folder the user gave, or the file name when the user gave a file.
    pub relative: PathBuf,
    pub language: Option<Language>,
}

#[derive(Debug)]
pub enum SourceError {
    NotFound(PathBuf),
    Unreadable(PathBuf, io::Error),
    NothingToType(PathBuf),
}

impl fmt::Display for SourceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound(path) => write!(f, "{}: no such file or folder", path.display()),
            Self::Unreadable(path, error) => write!(f, "{}: {error}", path.display()),
            Self::NothingToType(path) => write!(
                f,
                "nothing to type in {}: each file is ignored, binary, generated, too large or \
                 outside the language filter",
                path.display()
            ),
        }
    }
}

impl std::error::Error for SourceError {}

/// Gives the files under `root` that can supply typing challenges, sorted by path. `root` can be
/// a folder or one file. gitignore rules apply with or without a git repository.
pub fn collect(root: &Path, filter: &Filter) -> Result<Vec<SourceFile>, SourceError> {
    let metadata = root.metadata().map_err(|error| match error.kind() {
        io::ErrorKind::NotFound => SourceError::NotFound(root.to_path_buf()),
        _ => SourceError::Unreadable(root.to_path_buf(), error),
    })?;
    let mut files = if metadata.is_file() {
        one_file(root, &metadata)
    } else {
        walk(root)
    };
    files.retain(|file| filter.admits(file.language));
    if files.is_empty() {
        return Err(SourceError::NothingToType(root.to_path_buf()));
    }
    files.sort_by(|a, b| a.relative.cmp(&b.relative));
    Ok(files)
}

fn one_file(path: &Path, metadata: &Metadata) -> Vec<SourceFile> {
    let relative = path
        .file_name()
        .map_or_else(|| path.to_path_buf(), PathBuf::from);
    typeable(path, metadata)
        .then(|| source_file(path, relative))
        .flatten()
        .into_iter()
        .collect()
}

/// An entry the walk cannot read is skipped, so one locked file does not stop a test of the rest.
/// Hidden files and folders are skipped, as the walker does by default, because a `.env` file
/// often holds a secret, and a typing test would show it on the screen.
fn walk(root: &Path) -> Vec<SourceFile> {
    WalkBuilder::new(root)
        .require_git(false)
        .add_custom_ignore_filename(IGNORE_FILE)
        .build()
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let metadata = entry.metadata().ok()?;
            let path = entry.path();
            if !typeable(path, &metadata) {
                return None;
            }
            let relative = path.strip_prefix(root).ok()?.to_path_buf();
            source_file(path, relative)
        })
        .collect()
}

/// Skips a path with a control character, because `--list` prints the path as it is, and a
/// name from a cloned repository could then send an escape sequence to the terminal.
fn source_file(path: &Path, relative: PathBuf) -> Option<SourceFile> {
    if relative.to_string_lossy().chars().any(char::is_control) {
        return None;
    }
    Some(SourceFile {
        path: path.to_path_buf(),
        language: Language::of(path),
        relative,
    })
}

fn typeable(path: &Path, metadata: &Metadata) -> bool {
    let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
        return false;
    };
    metadata.is_file()
        && metadata.len() <= MAX_FILE_BYTES
        && !LOCK_FILES.contains(&name)
        && !MINIFIED_SUFFIXES
            .iter()
            .any(|suffix| name.ends_with(suffix))
        && starts_as_text(path)
}

/// Text here is UTF-8 with no NUL byte. The sniff can end inside a character, so an
/// incomplete last character still counts as text.
fn starts_as_text(path: &Path) -> bool {
    let mut start = Vec::with_capacity(SNIFF_BYTES);
    let read =
        File::open(path).and_then(|file| file.take(SNIFF_BYTES as u64).read_to_end(&mut start));
    if read.is_err() || start.contains(&0) {
        return false;
    }
    match std::str::from_utf8(&start) {
        Ok(_) => true,
        Err(error) => error.error_len().is_none(),
    }
}
