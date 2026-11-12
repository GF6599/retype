//! The state of the interface. Every change goes through [`App::loaded`], [`App::key`] or
//! [`App::tick`], and the view only reads it.

use std::time::Duration;

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

use crate::challenge::Challenge;
use crate::content::{self, QuoteLength};
use crate::engine::{Key, Limit, Score, Test};
use crate::highlight::{self, Class};
use crate::history::Entry;

/// The test lengths the menu offers.
pub const TIMES: [u64; 4] = [15, 30, 60, 120];
pub const WORD_COUNTS: [usize; 4] = [10, 25, 50, 100];
/// Enough words for the longest timed test at a fast pace.
const TIME_WORDS: usize = 400;
/// A shorter test is not recorded: a burst such as a paste lasts a few milliseconds and would
/// stand as a personal best of thousands of words per minute.
const MIN_RECORDED: Duration = Duration::from_secs(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Code,
    /// A test of this many seconds over common words.
    Time(u64),
    Words(usize),
    Quote(QuoteLength),
    Zen,
}

impl Mode {
    pub fn name(self) -> &'static str {
        match self {
            Self::Code => "code",
            Self::Time(_) => "time",
            Self::Words(_) => "words",
            Self::Quote(_) => "quote",
            Self::Zen => "zen",
        }
    }

    /// The name with its option, as the menu shows it.
    pub fn label(self) -> String {
        match self {
            Self::Time(seconds) => format!("time {seconds}"),
            Self::Words(count) => format!("words {count}"),
            Self::Quote(length) => format!("quote {}", length.name()),
            Self::Code | Self::Zen => self.name().to_string(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Menu,
    Loading,
    Typing,
    Paused,
    Result,
    History,
}

/// What the background walk of the folder has given so far.
#[derive(Debug)]
enum Folder {
    Reading,
    Ready(Vec<Challenge>),
    Failed(String),
}

/// The text of the current test and how it is shown.
#[derive(Debug)]
struct Round {
    title: String,
    text: String,
    limit: Limit,
    /// The line number of the first line of code, or none for prose.
    first_line: Option<usize>,
    classes: Vec<Class>,
    /// The language of a code challenge, for the history.
    language: Option<String>,
}

#[derive(Debug)]
pub struct App {
    folder_name: String,
    folder: Folder,
    index: usize,
    mode: Mode,
    menu_row: usize,
    menu_modes: [Mode; 5],
    rng: fastrand::Rng,
    round: Round,
    test: Test,
    screen: Screen,
    paused_since: Duration,
    paused_total: Duration,
    quit: bool,
    error: Option<String>,
    history: Vec<Entry>,
    /// Entries recorded since the run loop last wrote them to the file.
    unsaved: Vec<Entry>,
    /// The wall clock at the start, in seconds since the Unix epoch, which dates each entry.
    started_unix: i64,
    utc_offset: i32,
    history_scroll: usize,
}

impl App {
    /// With no mode the menu opens. `seed` drives the random words and quotes.
    pub fn new(folder_name: String, mode: Option<Mode>, seed: u64) -> Self {
        let mut app = Self {
            folder_name,
            folder: Folder::Reading,
            index: 0,
            mode: mode.unwrap_or(Mode::Code),
            menu_row: 0,
            menu_modes: [
                Mode::Code,
                Mode::Time(TIMES[1]),
                Mode::Words(WORD_COUNTS[2]),
                Mode::Quote(QuoteLength::Any),
                Mode::Zen,
            ],
            rng: fastrand::Rng::with_seed(seed),
            round: Round {
                title: String::new(),
                text: String::new(),
                limit: Limit::Text,
                first_line: None,
                classes: Vec::new(),
                language: None,
            },
            test: Test::new("", Limit::Text),
            screen: Screen::Menu,
            paused_since: Duration::ZERO,
            paused_total: Duration::ZERO,
            quit: false,
            error: None,
            history: Vec::new(),
            unsaved: Vec::new(),
            started_unix: 0,
            utc_offset: 0,
            history_scroll: 0,
        };
        if let Some(mode) = mode {
            app.begin(mode);
        }
        app
    }

    pub fn loaded(&mut self, result: Result<Vec<Challenge>, String>) {
        self.folder = match result {
            Ok(challenges) if !challenges.is_empty() => Folder::Ready(challenges),
            Ok(_) => Folder::Failed(format!(
                "nothing to type in {}: no file gave a challenge",
                self.folder_name
            )),
            Err(message) => Folder::Failed(message),
        };
        if self.screen == Screen::Loading {
            self.begin(Mode::Code);
        }
    }

    /// `now` is the time since the interface started.
    pub fn key(&mut self, event: KeyEvent, now: Duration) {
        if event.kind != KeyEventKind::Press {
            return;
        }
        let control = event.modifiers.contains(KeyModifiers::CONTROL);
        let alt = event.modifiers.contains(KeyModifiers::ALT);
        if control && event.code == KeyCode::Char('c') {
            self.quit = true;
            return;
        }
        match (self.screen, event.code) {
            (Screen::Menu, KeyCode::Char('j') | KeyCode::Down) => {
                self.menu_row = (self.menu_row + 1).min(self.menu_modes.len() - 1);
            }
            (Screen::Menu, KeyCode::Char('k') | KeyCode::Up) => {
                self.menu_row = self.menu_row.saturating_sub(1);
            }
            (Screen::Menu, KeyCode::Char('l') | KeyCode::Right) => self.change_option(true),
            (Screen::Menu, KeyCode::Char('h') | KeyCode::Left) => self.change_option(false),
            (Screen::Menu, KeyCode::Enter) => self.begin(self.menu_modes[self.menu_row]),
            (Screen::Menu, KeyCode::Char('s')) => {
                self.screen = Screen::History;
                self.history_scroll = 0;
            }
            (Screen::History, KeyCode::Char('j') | KeyCode::Down) => {
                self.history_scroll =
                    (self.history_scroll + 1).min(self.history.len().saturating_sub(1));
            }
            (Screen::History, KeyCode::Char('k') | KeyCode::Up) => {
                self.history_scroll = self.history_scroll.saturating_sub(1);
            }
            (Screen::History, KeyCode::Esc) => self.screen = Screen::Menu,
            (Screen::History, KeyCode::Char('q')) => self.quit = true,
            (Screen::Menu | Screen::Loading, KeyCode::Char('q') | KeyCode::Esc) => self.quit = true,
            (Screen::Typing, KeyCode::Tab) if self.mode == Mode::Zen => {
                self.test.finish(self.clock(now));
                self.finish_round(now);
            }
            (Screen::Typing, KeyCode::Tab) => self.next(),
            (Screen::Typing, KeyCode::Esc) => {
                self.screen = Screen::Paused;
                self.paused_since = now;
            }
            (Screen::Typing, KeyCode::Char('r')) if control => self.restart(),
            (Screen::Typing, KeyCode::Char(c)) if !control && !alt => self.press(Key::Char(c), now),
            (Screen::Typing, KeyCode::Enter) => self.press(Key::Enter, now),
            (Screen::Typing, KeyCode::Backspace) => self.press(Key::Backspace, now),
            (Screen::Paused, KeyCode::Esc) => {
                self.paused_total += now.saturating_sub(self.paused_since);
                self.screen = Screen::Typing;
            }
            (Screen::Paused | Screen::Result, KeyCode::Char('m')) => self.screen = Screen::Menu,
            (Screen::Paused, KeyCode::Char('q')) => self.quit = true,
            (Screen::Result, KeyCode::Tab | KeyCode::Enter) => self.next(),
            (Screen::Result, KeyCode::Char('r')) => self.restart(),
            (Screen::Result, KeyCode::Char('q') | KeyCode::Esc) => self.quit = true,
            _ => {}
        }
    }

    /// Ends a timed test whose time is up.
    pub fn tick(&mut self, now: Duration) {
        if self.screen != Screen::Typing {
            return;
        }
        self.test.tick(self.clock(now));
        if self.test.is_over() {
            self.finish_round(now);
        }
    }

    /// The tests recorded before this run, the wall clock at its start, and the local offset from
    /// UTC in seconds, which dates the entries.
    pub fn set_history(&mut self, entries: Vec<Entry>, started_unix: i64, utc_offset: i32) {
        self.history = entries;
        self.started_unix = started_unix;
        self.utc_offset = utc_offset;
    }

    /// The entries recorded since the last call, for the run loop to write to the file.
    pub fn take_unsaved(&mut self) -> Vec<Entry> {
        std::mem::take(&mut self.unsaved)
    }

    pub fn history(&self) -> &[Entry] {
        &self.history
    }

    pub fn history_scroll(&self) -> usize {
        self.history_scroll
    }

    pub fn utc_offset(&self) -> i32 {
        self.utc_offset
    }

    pub fn screen(&self) -> Screen {
        self.screen
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    pub fn should_quit(&self) -> bool {
        self.quit
    }

    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    pub fn folder_name(&self) -> &str {
        &self.folder_name
    }

    pub fn test(&self) -> &Test {
        &self.test
    }

    pub fn title(&self) -> &str {
        &self.round.title
    }

    pub fn first_line(&self) -> Option<usize> {
        self.round.first_line
    }

    pub fn classes(&self) -> &[Class] {
        &self.round.classes
    }

    pub fn menu(&self) -> (&[Mode], usize) {
        (&self.menu_modes, self.menu_row)
    }

    /// The challenge count of the folder, or the reason it has none, or none while it is read.
    pub fn folder_status(&self) -> Result<Option<usize>, &str> {
        match &self.folder {
            Folder::Reading => Ok(None),
            Folder::Ready(challenges) => Ok(Some(challenges.len())),
            Folder::Failed(message) => Err(message),
        }
    }

    /// The number of the current challenge, counted from 1, and the number of challenges.
    pub fn position(&self) -> (usize, usize) {
        match &self.folder {
            Folder::Ready(challenges) => (self.index + 1, challenges.len()),
            Folder::Reading | Folder::Failed(_) => (0, 0),
        }
    }

    /// The score so far, with the clock held still during a pause.
    pub fn live(&self, now: Duration) -> Score {
        let now = if self.screen == Screen::Paused {
            self.paused_since
        } else {
            now
        };
        self.test.snapshot(self.clock(now))
    }

    fn change_option(&mut self, forward: bool) {
        let step = |index: usize, len: usize| {
            if forward {
                (index + 1) % len
            } else {
                (index + len - 1) % len
            }
        };
        let mode = &mut self.menu_modes[self.menu_row];
        *mode = match *mode {
            Mode::Time(seconds) => {
                let index = TIMES.iter().position(|t| *t == seconds).unwrap_or(0);
                Mode::Time(TIMES[step(index, TIMES.len())])
            }
            Mode::Words(count) => {
                let index = WORD_COUNTS.iter().position(|c| *c == count).unwrap_or(0);
                Mode::Words(WORD_COUNTS[step(index, WORD_COUNTS.len())])
            }
            Mode::Quote(length) => {
                let all = QuoteLength::ALL;
                let index = all.iter().position(|l| *l == length).unwrap_or(0);
                Mode::Quote(all[step(index, all.len())])
            }
            other @ (Mode::Code | Mode::Zen) => other,
        };
    }

    /// Starts the first round of `mode`. Code waits on the loading screen until the folder is
    /// read, and quits with the reason when the folder gave nothing.
    fn begin(&mut self, mode: Mode) {
        self.mode = mode;
        if mode != Mode::Code {
            self.round = self.new_round();
            return self.restart();
        }
        match &self.folder {
            Folder::Reading => self.screen = Screen::Loading,
            Folder::Failed(message) => {
                self.error = Some(message.clone());
                self.quit = true;
            }
            Folder::Ready(_) => {
                self.index = 0;
                self.round = self.new_round();
                self.restart();
            }
        }
    }

    fn new_round(&mut self) -> Round {
        let prose = |title: String, text: String, limit: Limit| Round {
            title,
            text,
            limit,
            first_line: None,
            classes: Vec::new(),
            language: None,
        };
        match self.mode {
            Mode::Code => {
                let Folder::Ready(challenges) = &self.folder else {
                    return prose(String::new(), String::new(), Limit::Text);
                };
                let challenge = &challenges[self.index];
                let language = challenge
                    .language
                    .map_or("text", |language| language.name());
                Round {
                    title: format!(
                        "{}:{}-{} · {language}",
                        challenge.file.display(),
                        challenge.first_line,
                        challenge.last_line
                    ),
                    classes: highlight::classes(&challenge.file, &challenge.text),
                    text: challenge.text.clone(),
                    limit: Limit::Text,
                    first_line: Some(challenge.first_line),
                    language: challenge
                        .language
                        .map(|language| language.name().to_string()),
                }
            }
            Mode::Time(seconds) => prose(
                format!("time · {seconds} s"),
                content::words(TIME_WORDS, &mut self.rng),
                Limit::Time(Duration::from_secs(seconds)),
            ),
            Mode::Words(count) => prose(
                format!("words · {count}"),
                content::words(count, &mut self.rng),
                Limit::Text,
            ),
            Mode::Quote(length) => {
                let quote = content::quote(length, &mut self.rng);
                prose(
                    format!("{} · {}", quote.title, quote.author),
                    quote.text.to_string(),
                    Limit::Text,
                )
            }
            Mode::Zen => prose("zen".to_string(), String::new(), Limit::None),
        }
    }

    /// Starts the current round again from its first character.
    fn restart(&mut self) {
        self.test = if self.mode == Mode::Zen {
            Test::free()
        } else {
            Test::new(&self.round.text, self.round.limit)
        };
        self.screen = Screen::Typing;
        self.paused_total = Duration::ZERO;
    }

    fn next(&mut self) {
        if let (Mode::Code, Folder::Ready(challenges)) = (self.mode, &self.folder) {
            self.index = (self.index + 1) % challenges.len();
        }
        self.round = self.new_round();
        self.restart();
    }

    /// Shows the score and records the test for the history.
    fn finish_round(&mut self, now: Duration) {
        self.screen = Screen::Result;
        let Some(score) = self
            .test
            .score()
            .filter(|score| score.duration >= MIN_RECORDED)
        else {
            return;
        };
        let entry = Entry {
            at: self.started_unix + now.as_secs() as i64,
            mode: self.mode.label(),
            wpm: score.net_wpm,
            raw: score.raw_wpm,
            accuracy: score.accuracy,
            consistency: score.consistency,
            errors: score.errors,
            seconds: score.duration.as_secs_f64(),
            source: (self.mode == Mode::Code).then(|| self.folder_name.clone()),
            language: self.round.language.clone(),
        };
        self.history.push(entry.clone());
        self.unsaved.push(entry);
    }

    fn clock(&self, now: Duration) -> Duration {
        now.saturating_sub(self.paused_total)
    }

    fn press(&mut self, key: Key, now: Duration) {
        self.test.press(key, self.clock(now));
        if self.test.is_over() {
            self.finish_round(now);
        }
    }
}
