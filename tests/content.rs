#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use retype::content::{QuoteLength, english, quote, quotes, words};

#[test]
fn words_gives_that_many_words_from_the_list() {
    let list = english();
    let mut rng = fastrand::Rng::with_seed(7);

    let text = words(25, &mut rng);

    let picked: Vec<&str> = text.split(' ').collect();
    assert_eq!(picked.len(), 25);
    assert!(picked.iter().all(|word| list.contains(word)), "{text}");
}

#[test]
fn the_word_list_is_plain_lowercase_words() {
    let list = english();

    assert!(list.len() > 3000);
    assert!(
        list.iter()
            .all(|word| !word.is_empty() && word.chars().all(|c| c.is_ascii_lowercase()))
    );
}

#[test]
fn every_quote_has_a_title_an_author_and_plain_text() {
    let all = quotes();

    assert!(all.len() >= 100);
    for quote in &all {
        assert!(
            !quote.title.is_empty() && !quote.author.is_empty(),
            "{quote:?}"
        );
        assert!(
            quote.text.is_ascii() && !quote.text.contains('\t'),
            "{quote:?}"
        );
    }
}

#[test]
fn a_quote_of_a_length_has_a_word_count_in_its_range() {
    let mut rng = fastrand::Rng::with_seed(11);
    for (length, range) in [
        (QuoteLength::Short, 0..25),
        (QuoteLength::Medium, 25..41),
        (QuoteLength::Long, 41..usize::MAX),
    ] {
        for _ in 0..20 {
            let count = quote(length, &mut rng).text.split_whitespace().count();
            assert!(range.contains(&count), "{length:?} gave {count} words");
        }
    }
}
