//! The words and quotes of the classic tests, built into the binary. `content/SOURCES.md` names
//! the source and the licence of each file.

const ENGLISH: &str = include_str!("../content/english.txt");
const QUOTES: &str = include_str!("../content/quotes.tsv");

/// The longest word count of a short quote, and of a medium one.
const SHORT_WORDS: usize = 24;
const MEDIUM_WORDS: usize = 40;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Quote {
    pub title: &'static str,
    pub author: &'static str,
    pub text: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuoteLength {
    Short,
    Medium,
    Long,
    Any,
}

impl QuoteLength {
    pub const ALL: [Self; 4] = [Self::Short, Self::Medium, Self::Long, Self::Any];

    pub fn name(self) -> &'static str {
        match self {
            Self::Short => "short",
            Self::Medium => "medium",
            Self::Long => "long",
            Self::Any => "any",
        }
    }

    fn admits(self, words: usize) -> bool {
        match self {
            Self::Short => words <= SHORT_WORDS,
            Self::Medium => words > SHORT_WORDS && words <= MEDIUM_WORDS,
            Self::Long => words > MEDIUM_WORDS,
            Self::Any => true,
        }
    }
}

pub fn english() -> Vec<&'static str> {
    ENGLISH.lines().filter(|word| !word.is_empty()).collect()
}

/// `count` words picked at random, with repeats, joined by single spaces.
pub fn words(count: usize, rng: &mut fastrand::Rng) -> String {
    let list = english();
    (0..count)
        .map(|_| list[rng.usize(..list.len())])
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn quotes() -> Vec<Quote> {
    QUOTES
        .lines()
        .skip(1)
        .filter_map(|line| {
            let mut fields = line.splitn(3, '\t');
            Some(Quote {
                title: fields.next()?,
                author: fields.next()?,
                text: fields.next()?,
            })
        })
        .collect()
}

/// A quote of `length` at random. The built in set has quotes of every length.
pub fn quote(length: QuoteLength, rng: &mut fastrand::Rng) -> Quote {
    let all = quotes();
    let fitting: Vec<Quote> = all
        .iter()
        .copied()
        .filter(|quote| length.admits(quote.text.split_whitespace().count()))
        .collect();
    let pool = if fitting.is_empty() { &all } else { &fitting };
    pool[rng.usize(..pool.len())]
}
