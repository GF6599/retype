//! The terminal interface, the only module that uses ratatui and crossterm.

pub mod app;
pub mod chart;
pub mod mark;
pub mod theme;
pub mod view;

use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crossterm::event::{self, Event};

use crate::challenge::{Challenge, cut};
use crate::history;
use crate::source::{Filter, collect};
use app::{App, Mode};

/// How long a wait for a key lasts before the loop draws again, so the clock moves.
const POLL: Duration = Duration::from_millis(50);

/// Runs the interface until the user quits. Gives the message of an error that ended it, such as
/// a folder with nothing to type.
/// `history_file` is where finished tests are recorded, and `utc_offset` dates them. Both come from
/// the caller, because the local offset can only be read safely before a second thread starts.
pub fn run(
    root: PathBuf,
    filter: Filter,
    mode: Option<Mode>,
    history_file: Option<PathBuf>,
    utc_offset: i32,
) -> io::Result<Option<String>> {
    let past = match &history_file {
        Some(file) => history::read(file)?,
        None => Vec::new(),
    };
    let (sender, receiver) = mpsc::channel();
    let folder = folder_name(&root);
    // The walk of a large folder takes a while, so it runs beside the first screen.
    thread::spawn(move || sender.send(load(&root, &filter)));

    let mut terminal = ratatui::try_init()?;
    let started = Instant::now();
    let mut app = App::new(folder, mode, fastrand::u64(..));
    let started_unix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs() as i64);
    app.set_history(past, started_unix, utc_offset);
    let mut save_error = None;
    let outcome = (|| -> io::Result<()> {
        while !app.should_quit() {
            if let Ok(result) = receiver.try_recv() {
                app.loaded(result);
            }
            app.tick(started.elapsed());
            for entry in app.take_unsaved() {
                if let Some(file) = &history_file
                    && let Err(error) = history::append(file, &entry)
                {
                    save_error.get_or_insert_with(|| {
                        format!("could not save the history to {}: {error}", file.display())
                    });
                }
            }
            terminal.draw(|frame| view::draw(frame, &app, started.elapsed()))?;
            if event::poll(POLL)?
                && let Event::Key(key) = event::read()?
            {
                app.key(key, started.elapsed());
            }
        }
        Ok(())
    })();
    ratatui::restore();
    outcome?;
    Ok(app.error().map(str::to_string).or(save_error))
}

/// A file that is not UTF-8 gives no challenge, so one such file does not stop the rest.
fn load(root: &Path, filter: &Filter) -> Result<Vec<Challenge>, String> {
    let files = collect(root, filter).map_err(|error| error.to_string())?;
    let mut challenges: Vec<Challenge> = files
        .iter()
        .filter_map(|file| {
            std::fs::read_to_string(&file.path)
                .ok()
                .map(|text| cut(&file.relative, &text))
        })
        .flatten()
        .collect();
    fastrand::shuffle(&mut challenges);
    Ok(challenges)
}

fn folder_name(root: &Path) -> String {
    root.canonicalize()
        .ok()
        .and_then(|path| {
            path.file_name()
                .map(|name| name.to_string_lossy().into_owned())
        })
        .unwrap_or_else(|| root.display().to_string())
}
