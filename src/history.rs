//! The record of finished tests: one JSON line for each test in a file in the data folder.

use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    /// The end of the test, in seconds since the Unix epoch.
    pub at: i64,
    /// The mode with its option, such as `time 30`.
    pub mode: String,
    pub wpm: f64,
    pub raw: f64,
    pub accuracy: f64,
    pub consistency: f64,
    pub errors: usize,
    /// The length of the test in seconds.
    pub seconds: f64,
    /// The folder of a code test.
    pub source: Option<String>,
    pub language: Option<String>,
}

/// `$XDG_DATA_HOME/retype/history.jsonl`, or the same under `~/.local/share`. None without a home.
pub fn path(xdg_data_home: Option<OsString>, home: Option<OsString>) -> Option<PathBuf> {
    let data = xdg_data_home
        .filter(|folder| !folder.is_empty())
        .map(PathBuf::from)
        .or_else(|| home.map(|home| PathBuf::from(home).join(".local/share")))?;
    Some(data.join("retype").join("history.jsonl"))
}

/// Adds one line in append mode, so two windows that finish tests at once do not mix lines.
pub fn append(file: &Path, entry: &Entry) -> io::Result<()> {
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    let mut line = serde_json::to_string(entry).map_err(io::Error::other)?;
    line.push('\n');
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(file)?
        .write_all(line.as_bytes())
}

/// A missing file is an empty history. A line that does not parse, such as the last line of a
/// write cut short, is skipped, so one damaged test does not hide the others.
pub fn read(file: &Path) -> io::Result<Vec<Entry>> {
    let text = match fs::read_to_string(file) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    Ok(text
        .lines()
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect())
}

/// The fastest test of each mode, in the order the modes first appear.
pub fn bests(entries: &[Entry]) -> Vec<&Entry> {
    let mut best: Vec<&Entry> = Vec::new();
    for entry in entries {
        match best.iter_mut().find(|known| known.mode == entry.mode) {
            Some(known) if known.wpm < entry.wpm => *known = entry,
            Some(_) => {}
            None => best.push(entry),
        }
    }
    best
}

/// Each language of the code tests, with its mean speed and its test count, in the order the
/// languages first appear.
pub fn languages(entries: &[Entry]) -> Vec<(String, f64, usize)> {
    let mut totals: Vec<(String, f64, usize)> = Vec::new();
    for entry in entries {
        let Some(language) = &entry.language else {
            continue;
        };
        match totals.iter_mut().find(|(known, _, _)| known == language) {
            Some((_, sum, count)) => {
                *sum += entry.wpm;
                *count += 1;
            }
            None => totals.push((language.clone(), entry.wpm, 1)),
        }
    }
    totals
        .into_iter()
        .map(|(language, sum, count)| (language, sum / count as f64, count))
        .collect()
}
