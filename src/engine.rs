//! A typing test as a pure state machine. The caller gives each key with its time, so a test
//! runs the same way in a unit test and in the terminal.

use std::time::Duration;

/// Five characters make one word, the common convention of typing tests.
const CHARS_PER_WORD: f64 = 5.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Char(char),
    Enter,
    Backspace,
}

/// What ends a test, beside the end of its text, which ends every test.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Limit {
    Text,
    Time(Duration),
    /// Only [`Test::finish`] ends the test.
    None,
}

/// The state of one target character.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    Pending,
    Correct,
    Wrong,
    /// Indentation at the start of a line, which the cursor skips.
    Skipped,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Second {
    /// Every character key pressed in this second.
    pub raw_wpm: f64,
    /// The correct character keys pressed in this second.
    pub net_wpm: f64,
    /// The net speed of the test from its start to the end of this second.
    pub average_wpm: f64,
    pub errors: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Score {
    pub duration: Duration,
    pub net_wpm: f64,
    pub raw_wpm: f64,
    pub accuracy: f64,
    pub consistency: f64,
    pub errors: usize,
    pub seconds: Vec<Second>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stroke {
    Correct,
    Wrong,
    Backspace,
}

#[derive(Debug)]
struct Event {
    /// The time from the start of the test.
    at: Duration,
    stroke: Stroke,
    correct_after: usize,
}

#[derive(Debug)]
pub struct Test {
    target: Vec<char>,
    marks: Vec<Mark>,
    cursor: usize,
    correct: usize,
    limit: Limit,
    started: Option<Duration>,
    events: Vec<Event>,
    score: Option<Score>,
    /// A free test has no target: each key adds to the text, and only [`Test::finish`] ends it.
    free: bool,
}

impl Test {
    pub fn new(text: &str, limit: Limit) -> Self {
        let target: Vec<char> = text.chars().collect();
        let mut test = Self {
            marks: vec![Mark::Pending; target.len()],
            target,
            cursor: 0,
            correct: 0,
            limit,
            started: None,
            events: Vec::new(),
            score: None,
            free: false,
        };
        test.skip_indentation();
        test
    }

    pub fn free() -> Self {
        Self {
            free: true,
            ..Self::new("", Limit::None)
        }
    }

    /// The target text, which in a free test is the text typed so far.
    pub fn text(&self) -> String {
        self.target.iter().collect()
    }

    /// `at` is the time on any clock the caller keeps, as long as it keeps the same one.
    pub fn press(&mut self, key: Key, at: Duration) {
        if self.is_over() {
            return;
        }
        let started = *self.started.get_or_insert(at);
        let elapsed = at.saturating_sub(started);
        if let Limit::Time(limit) = self.limit
            && elapsed > limit
        {
            self.end(limit);
            return;
        }
        if self.free {
            self.press_free(key, elapsed);
            return;
        }
        if self.cursor == self.target.len() {
            self.end(elapsed);
            return;
        }
        let stroke = match key {
            Key::Backspace => {
                if !self.back() {
                    return;
                }
                Stroke::Backspace
            }
            Key::Enter => self.type_char('\n'),
            Key::Char(typed) => self.type_char(typed),
        };
        self.events.push(Event {
            at: elapsed,
            stroke,
            correct_after: self.correct,
        });
        if self.cursor == self.target.len() {
            self.end(elapsed);
        }
    }

    /// Ends a timed test whose limit has passed, with no key needed.
    pub fn tick(&mut self, at: Duration) {
        let (Limit::Time(limit), Some(started), false) = (self.limit, self.started, self.is_over())
        else {
            return;
        };
        if at.saturating_sub(started) >= limit {
            self.end(limit);
        }
    }

    pub fn finish(&mut self, at: Duration) {
        if self.is_over() {
            return;
        }
        let elapsed = self
            .started
            .map_or(Duration::ZERO, |started| at.saturating_sub(started));
        self.end(elapsed);
    }

    pub fn is_over(&self) -> bool {
        self.score.is_some()
    }

    pub fn cursor(&self) -> usize {
        self.cursor
    }

    pub fn marks(&self) -> &[Mark] {
        &self.marks
    }

    pub fn score(&self) -> Option<&Score> {
        self.score.as_ref()
    }

    fn press_free(&mut self, key: Key, elapsed: Duration) {
        match key {
            Key::Backspace => {
                if self.target.pop().is_none() {
                    return;
                }
                self.marks.pop();
                self.cursor -= 1;
                self.correct -= 1;
            }
            Key::Enter => self.push_free('\n'),
            Key::Char(typed) => self.push_free(typed),
        }
        let stroke = if key == Key::Backspace {
            Stroke::Backspace
        } else {
            Stroke::Correct
        };
        self.events.push(Event {
            at: elapsed,
            stroke,
            correct_after: self.correct,
        });
    }

    fn push_free(&mut self, typed: char) {
        self.target.push(typed);
        self.marks.push(Mark::Correct);
        self.cursor += 1;
        self.correct += 1;
    }

    fn set_mark(&mut self, index: usize, mark: Mark) {
        if self.marks[index] == Mark::Correct {
            self.correct -= 1;
        }
        if mark == Mark::Correct {
            self.correct += 1;
        }
        self.marks[index] = mark;
    }

    fn type_char(&mut self, typed: char) -> Stroke {
        let (mark, stroke) = if self.target[self.cursor] == typed {
            (Mark::Correct, Stroke::Correct)
        } else {
            (Mark::Wrong, Stroke::Wrong)
        };
        self.set_mark(self.cursor, mark);
        self.cursor += 1;
        self.skip_indentation();
        stroke
    }

    /// Steps back to the last character that was typed, over any skipped indentation, and
    /// gives false when nothing before the cursor was typed.
    fn back(&mut self) -> bool {
        let Some(typed) = (0..self.cursor)
            .rev()
            .find(|&index| self.marks[index] != Mark::Skipped)
        else {
            return false;
        };
        for index in typed..self.cursor {
            self.set_mark(index, Mark::Pending);
        }
        self.cursor = typed;
        true
    }

    fn skip_indentation(&mut self) {
        while self.cursor < self.target.len()
            && self.target[self.cursor] == ' '
            && self.at_line_start_spaces(self.cursor)
        {
            self.set_mark(self.cursor, Mark::Skipped);
            self.cursor += 1;
        }
    }

    fn at_line_start_spaces(&self, index: usize) -> bool {
        self.target[..index]
            .iter()
            .rev()
            .take_while(|&&c| c != '\n')
            .all(|&c| c == ' ')
    }

    /// Scores the test as if it ended at `at`, and leaves it running. A test that is over gives
    /// its final score.
    pub fn snapshot(&self, at: Duration) -> Score {
        if let Some(score) = &self.score {
            return score.clone();
        }
        let elapsed = self
            .started
            .map_or(Duration::ZERO, |started| at.saturating_sub(started));
        match self.limit {
            Limit::Time(limit) => self.score_at(elapsed.min(limit)),
            Limit::Text | Limit::None => self.score_at(elapsed),
        }
    }

    fn end(&mut self, duration: Duration) {
        self.score = Some(self.score_at(duration));
    }

    fn score_at(&self, duration: Duration) -> Score {
        let presses = self.count(|stroke| stroke != Stroke::Backspace);
        let correct_presses = self.count(|stroke| stroke == Stroke::Correct);
        let seconds = self.seconds(duration);
        let raw_samples: Vec<f64> = seconds.iter().map(|second| second.raw_wpm).collect();
        Score {
            duration,
            net_wpm: wpm(self.correct, duration),
            raw_wpm: wpm(presses, duration),
            accuracy: if presses == 0 {
                100.0
            } else {
                correct_presses as f64 / presses as f64 * 100.0
            },
            consistency: consistency(&raw_samples),
            errors: self.count(|stroke| stroke == Stroke::Wrong),
            seconds,
        }
    }

    fn count(&self, keep: impl Fn(Stroke) -> bool) -> usize {
        self.events
            .iter()
            .filter(|event| keep(event.stroke))
            .count()
    }

    /// A key at the very end of the test belongs to the last second, not to a new one.
    fn seconds(&self, duration: Duration) -> Vec<Second> {
        let total = duration.as_secs_f64();
        let count = total.ceil() as usize;
        let mut seconds = Vec::with_capacity(count);
        for index in 0..count {
            let start = index as f64;
            let end = total.min(start + 1.0);
            let in_second = |event: &&Event| {
                let at = event.at.as_secs_f64();
                (at.floor() as usize).min(count - 1) == index
            };
            let events: Vec<&Event> = self.events.iter().filter(in_second).collect();
            let presses = events
                .iter()
                .filter(|event| event.stroke != Stroke::Backspace)
                .count();
            let correct_at_end = self
                .events
                .iter()
                .take_while(|event| event.at.as_secs_f64() <= end)
                .last()
                .map_or(0, |event| event.correct_after);
            seconds.push(Second {
                raw_wpm: wpm(presses, Duration::from_secs_f64(end - start)),
                net_wpm: wpm(
                    events
                        .iter()
                        .filter(|event| event.stroke == Stroke::Correct)
                        .count(),
                    Duration::from_secs_f64(end - start),
                ),
                average_wpm: wpm(correct_at_end, Duration::from_secs_f64(end)),
                errors: events
                    .iter()
                    .filter(|event| event.stroke == Stroke::Wrong)
                    .count(),
            });
        }
        seconds
    }
}

fn wpm(chars: usize, duration: Duration) -> f64 {
    let minutes = duration.as_secs_f64() / 60.0;
    if minutes > 0.0 {
        chars as f64 / CHARS_PER_WORD / minutes
    } else {
        0.0
    }
}

/// Maps the coefficient of variation of the speed samples to a score from 0 to 100, where
/// even typing gives 100. Population standard deviation, as in other typing tests.
pub fn consistency(samples: &[f64]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let count = samples.len() as f64;
    let mean = samples.iter().sum::<f64>() / count;
    if mean <= 0.0 {
        return 0.0;
    }
    let variance = samples
        .iter()
        .map(|sample| (sample - mean).powi(2))
        .sum::<f64>()
        / count;
    let c = variance.sqrt() / mean;
    100.0 * (1.0 - (c + c.powi(3) / 3.0 + c.powi(5) / 5.0).tanh())
}
