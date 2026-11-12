#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::path::Path;

use retype::highlight::{Class, classes};

fn class_of(file: &str, text: &str, word: &str) -> Class {
    let index = text.find(word).expect("the word is in the text");
    let char_index = text[..index].chars().count();
    classes(Path::new(file), text)[char_index]
}

const RUST: &str = "fn total(items: &[u32]) -> u32 {\n    // add them\n    let label = \"sum\";\n    items.iter().sum::<u32>() + 1\n}";

#[test]
fn rust_tokens_get_their_classes() {
    assert_eq!(class_of("a.rs", RUST, "fn"), Class::Keyword);
    assert_eq!(class_of("a.rs", RUST, "total"), Class::Function);
    assert_eq!(class_of("a.rs", RUST, "u32"), Class::Type);
    assert_eq!(class_of("a.rs", RUST, "// add"), Class::Comment);
    assert_eq!(class_of("a.rs", RUST, "\"sum\""), Class::String);
    assert_eq!(class_of("a.rs", RUST, "1\n"), Class::Number);
    assert_eq!(class_of("a.rs", RUST, "iter"), Class::Function);
    assert_eq!(class_of("a.rs", RUST, "{"), Class::Punctuation);
    assert_eq!(class_of("a.rs", RUST, "label"), Class::Plain);
}

#[test]
fn there_is_one_class_for_each_character() {
    let text = "fn é() -> &'static str { \"ü\" }";

    assert_eq!(classes(Path::new("a.rs"), text).len(), text.chars().count());
}

#[test]
fn a_file_with_no_grammar_is_plain() {
    let text = "plain notes";

    assert!(
        classes(Path::new("notes.md"), text)
            .iter()
            .all(|class| *class == Class::Plain)
    );
}

#[test]
fn python_and_typescript_get_keywords_and_strings() {
    let python = "def greet(name):\n    return f\"hi {name}\"";
    assert_eq!(class_of("a.py", python, "def"), Class::Keyword);
    assert_eq!(class_of("a.py", python, "greet"), Class::Function);
    assert_eq!(class_of("a.py", python, "f\"hi"), Class::String);

    let typescript = "export const size = (value: number): number => value * 2;";
    assert_eq!(class_of("a.ts", typescript, "export"), Class::Keyword);
    assert_eq!(class_of("a.ts", typescript, "number"), Class::Type);
    assert_eq!(class_of("a.ts", typescript, "2;"), Class::Number);
}

#[test]
fn a_plain_call_names_a_function() {
    let text = "fn start() {\n    launch(3);\n}";

    assert_eq!(class_of("a.rs", text, "launch"), Class::Function);
}
