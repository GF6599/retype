//! The state of the interface. Every change goes through [`App::loaded`] or [`App::key`], and the
//! view only reads it.

use std::time::Duration;

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

use crate::challenge::Challenge;
use crate::engine::{Key, Limit, Score, Test};
use crate::highlight::{self, Class};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Loading,
    Typing,
    Paused,
    Result,
}

#[derive(Debug)]
pub struct App {
    folder: String,
    challenges: Vec<Challenge>,
    index: usize,
    classes: Vec<Class>,
    test: Test,
    screen: Screen,
    paused_since: Duration,
    paused_total: Duration,
    quit: bool,
    error: Option<String>,
}

impl App {
    pub fn new(folder: String) -> Self {
        Self {
            folder,
            challenges: Vec::new(),
            index: 0,
            classes: Vec::new(),
            test: Test::new("", Limit::Text),
            screen: Screen::Loading,
            paused_since: Duration::ZERO,
            paused_total: Duration::ZERO,
            quit: false,
            error: None,
        }
    }

    pub fn loaded(&mut self, result: Result<Vec<Challenge>, String>) {
        match result {
            Ok(challenges) if !challenges.is_empty() => {
                self.challenges = challenges;
                self.start(0);
            }
            Ok(_) => self.fail(format!(
                "nothing to type in {}: no file gave a challenge",
                self.folder
            )),
            Err(message) => self.fail(message),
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
            (Screen::Loading, KeyCode::Char('q') | KeyCode::Esc) => self.quit = true,
            (Screen::Typing, KeyCode::Tab) => self.next(),
            (Screen::Typing, KeyCode::Esc) => {
                self.screen = Screen::Paused;
                self.paused_since = now;
            }
            (Screen::Typing, KeyCode::Char('r')) if control => self.start(self.index),
            (Screen::Typing, KeyCode::Char(c)) if !control && !alt => self.press(Key::Char(c), now),
            (Screen::Typing, KeyCode::Enter) => self.press(Key::Enter, now),
            (Screen::Typing, KeyCode::Backspace) => self.press(Key::Backspace, now),
            (Screen::Paused, KeyCode::Esc) => {
                self.paused_total += now.saturating_sub(self.paused_since);
                self.screen = Screen::Typing;
            }
            (Screen::Paused, KeyCode::Char('q')) => self.quit = true,
            (Screen::Result, KeyCode::Tab | KeyCode::Enter) => self.next(),
            (Screen::Result, KeyCode::Char('r')) => self.start(self.index),
            (Screen::Result, KeyCode::Char('q') | KeyCode::Esc) => self.quit = true,
            _ => {}
        }
    }

    pub fn screen(&self) -> Screen {
        self.screen
    }

    pub fn should_quit(&self) -> bool {
        self.quit
    }

    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    pub fn folder(&self) -> &str {
        &self.folder
    }

    pub fn test(&self) -> &Test {
        &self.test
    }

    pub fn challenge(&self) -> Option<&Challenge> {
        self.challenges.get(self.index)
    }

    pub fn classes(&self) -> &[Class] {
        &self.classes
    }

    /// The number of the current challenge, counted from 1, and the number of challenges.
    pub fn position(&self) -> (usize, usize) {
        (self.index + 1, self.challenges.len())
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

    fn fail(&mut self, message: String) {
        self.error = Some(message);
        self.quit = true;
    }

    fn clock(&self, now: Duration) -> Duration {
        now.saturating_sub(self.paused_total)
    }

    fn press(&mut self, key: Key, now: Duration) {
        self.test.press(key, self.clock(now));
        if self.test.is_over() {
            self.screen = Screen::Result;
        }
    }

    fn start(&mut self, index: usize) {
        let challenge = &self.challenges[index];
        self.index = index;
        self.classes = highlight::classes(&challenge.file, &challenge.text);
        self.test = Test::new(&challenge.text, Limit::Text);
        self.screen = Screen::Typing;
        self.paused_total = Duration::ZERO;
    }

    fn next(&mut self) {
        self.start((self.index + 1) % self.challenges.len());
    }
}
