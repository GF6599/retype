#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::path::Path;

use retype::challenge::{Challenge, MAX_CHARS, MAX_LINES, cut};
use retype::language::Language;

fn texts(file: &str, source: &str) -> Vec<String> {
    cut(Path::new(file), source)
        .into_iter()
        .map(|challenge| challenge.text)
        .collect()
}

#[test]
fn rust_gives_each_item_with_its_attributes() {
    let source = "\
use std::fmt;

#[derive(Debug, Clone)]
pub struct Point {
    x: i32,
    y: i32,
}

pub fn distance(a: &Point, b: &Point) -> f64 {
    let dx = f64::from(a.x - b.x);
    // Pythagoras.
    (dx * dx).sqrt()
}
";
    assert_eq!(
        texts("geometry.rs", source),
        [
            "#[derive(Debug, Clone)]\npub struct Point {\n    x: i32,\n    y: i32,\n}",
            "pub fn distance(a: &Point, b: &Point) -> f64 {\n    let dx = f64::from(a.x - b.x);\n    // Pythagoras.\n    (dx * dx).sqrt()\n}",
        ]
    );
}

#[test]
fn a_challenge_records_its_file_language_and_line_range() {
    let source =
        "// head\n\nfn first_function_here() -> u32 {\n    let total = 40;\n    total + 2\n}\n";

    let challenges: Vec<Challenge> = cut(Path::new("src/lib.rs"), source);

    assert_eq!(challenges.len(), 1);
    let challenge = &challenges[0];
    assert_eq!(challenge.file, Path::new("src/lib.rs"));
    assert_eq!(challenge.language, Some(Language::Rust));
    assert_eq!((challenge.first_line, challenge.last_line), (3, 6));
}

#[test]
fn a_small_impl_block_stays_whole() {
    let source = "\
impl Counter {
    fn add(&mut self) {
        self.count += 1;
    }
}
";
    assert_eq!(
        texts("counter.rs", source),
        ["impl Counter {\n    fn add(&mut self) {\n        self.count += 1;\n    }\n}"]
    );
}

#[test]
fn a_large_impl_block_gives_its_methods_without_their_shared_indentation() {
    let filler: String = (0..MAX_LINES)
        .map(|n| format!("        let value_{n} = {n};\n"))
        .collect();
    let source = format!(
        "impl Big {{\n    fn small_method(&self) -> u32 {{\n        self.inner + 1\n    }}\n\n    fn huge(&self) {{\n{filler}    }}\n}}\n"
    );

    assert_eq!(
        texts("big.rs", &source),
        ["fn small_method(&self) -> u32 {\n    self.inner + 1\n}"]
    );
}

#[test]
fn python_keeps_decorators_and_gives_classes_and_functions() {
    let source = "\
import functools

@functools.cache
def fibonacci(n):
    return n if n < 2 else fibonacci(n - 1) + fibonacci(n - 2)

class Greeter:
    def greet(self, name):
        return f\"hello {name}\"
";
    assert_eq!(
        texts("maths.py", source),
        [
            "@functools.cache\ndef fibonacci(n):\n    return n if n < 2 else fibonacci(n - 1) + fibonacci(n - 2)",
            "class Greeter:\n    def greet(self, name):\n        return f\"hello {name}\"",
        ]
    );
}

#[test]
fn go_gives_functions_methods_and_types() {
    let source = "\
package shapes

type Square struct {
\tSide float64
\tName string
}

func (s Square) Area() float64 {
\treturn s.Side * s.Side
}
";
    assert_eq!(
        texts("shapes.go", source),
        [
            "type Square struct {\n    Side float64\n    Name string\n}",
            "func (s Square) Area() float64 {\n    return s.Side * s.Side\n}",
        ]
    );
}

#[test]
fn javascript_keeps_export_and_takes_arrow_functions() {
    let source = "\
export function greeting(name) {
  return `hello ${name}, welcome`;
}

const double = (value) => {
  return value * 2 + 0;
};

let plain = 3;
";
    assert_eq!(
        texts("util.js", source),
        [
            "export function greeting(name) {\n  return `hello ${name}, welcome`;\n}",
            "const double = (value) => {\n  return value * 2 + 0;\n};",
        ]
    );
}

#[test]
fn typescript_gives_interfaces_type_aliases_and_enums() {
    let source = "\
export interface User {
  id: string;
  name: string;
}

type Handler = (event: Event, context: unknown) => void;

enum Colour {
  Red,
  Green,
  Blue,
  Yellow,
}
";
    assert_eq!(
        texts("types.ts", source),
        [
            "export interface User {\n  id: string;\n  name: string;\n}",
            "type Handler = (event: Event, context: unknown) => void;",
            "enum Colour {\n  Red,\n  Green,\n  Blue,\n  Yellow,\n}",
        ]
    );
}

#[test]
fn tsx_parses_jsx_in_a_component() {
    let source = "\
import { cn } from \"./cn\";

export function Badge({ label }: { label: string }) {
  return <span className=\"badge\">{label}</span>;
}
";
    assert_eq!(
        texts("Badge.tsx", source),
        [
            "export function Badge({ label }: { label: string }) {\n  return <span className=\"badge\">{label}</span>;\n}"
        ]
    );
}

#[test]
fn whitespace_is_normalised() {
    let source = "fn spaced() {\r\n\tlet a = 1;   \r\n\r\n\r\n\r\n\tlet b = a + 1;\r\n\tb\r\n}\r\n";

    assert_eq!(
        texts("spaced.rs", source),
        ["fn spaced() {\n    let a = 1;\n\n    let b = a + 1;\n    b\n}"]
    );
}

#[test]
fn a_chunk_under_the_minimum_is_skipped() {
    let source = "fn tiny() {}\n\nfn long_enough(input: u32) -> u32 {\n    input * 2\n}\n";

    assert_eq!(
        texts("tiny.rs", source),
        ["fn long_enough(input: u32) -> u32 {\n    input * 2\n}"]
    );
}

#[test]
fn a_chunk_with_a_parse_error_is_skipped() {
    let source = "fn broken_signature(a: u32 -> u32 {\n    let doubled = a +\n    doubled\n}\n\nfn whole(input: u32) -> u32 {\n    input * 2\n}\n";

    assert_eq!(
        texts("broken.rs", source),
        ["fn whole(input: u32) -> u32 {\n    input * 2\n}"]
    );
}

#[test]
fn a_file_with_no_grammar_gives_paragraph_windows() {
    let source = "\
# Notes about the project layout

The reader walks the folder and keeps the text files.

The cutter turns each file into challenges for the typing test.
";
    assert_eq!(
        texts("notes.md", source),
        [
            "# Notes about the project layout\n\nThe reader walks the folder and keeps the text files.\n\nThe cutter turns each file into challenges for the typing test."
        ]
    );
}

#[test]
fn windows_stay_within_the_size_limits() {
    let paragraph = "a line of plain prose for the window test\n".repeat(10);
    let source = vec![paragraph; 6].join("\n");

    let challenges = cut(Path::new("long.txt"), &source);

    assert!(challenges.len() > 1);
    for challenge in &challenges {
        assert!(
            challenge.text.lines().count() <= MAX_LINES,
            "{}",
            challenge.text
        );
        assert!(
            challenge.text.chars().count() <= MAX_CHARS,
            "{}",
            challenge.text
        );
        assert!(!challenge.text.starts_with('\n') && !challenge.text.ends_with('\n'));
    }
    let typed: usize = challenges
        .iter()
        .map(|c| c.text.matches("prose").count())
        .sum();
    assert_eq!(typed, 60, "every line of the file is in one window");
}

#[test]
fn a_grammar_file_with_no_chunk_falls_back_to_windows() {
    let source = "import sys\n\nprint(\"a script with no functions at all\")\nsys.exit(0)\n";

    assert_eq!(
        texts("script.py", source),
        ["import sys\n\nprint(\"a script with no functions at all\")\nsys.exit(0)"]
    );
}

#[test]
fn a_ts_file_takes_the_typescript_grammar_where_an_angle_bracket_cast_parses() {
    let source = "import { parse } from \"./parse\";\n\nfunction size(value: unknown): number {\n  return <number>value + 1;\n}\n";

    assert_eq!(
        texts("size.ts", source),
        ["function size(value: unknown): number {\n  return <number>value + 1;\n}"]
    );
}

#[test]
fn a_line_that_starts_with_other_whitespace_keeps_its_text() {
    let source = "    alpha line one is here\n  \u{3000}beta line two is here too\n";

    assert_eq!(
        texts("wide.txt", source),
        ["  alpha line one is here\n\u{3000}beta line two is here too"]
    );
}

#[test]
fn a_chunk_with_a_character_that_cannot_be_typed_is_skipped() {
    let typeable = "fn typeable() -> u32 {\n    let total = 40 + 2;\n    total\n}";
    let source = format!(
        "{typeable}\n\nfn bell() -> &'static str {{\n    \"ring the terminal bell \x07 here\"\n}}\n\n\
         fn hidden() -> &'static str {{\n    \"a zero width space \u{200B} hides here\"\n}}\n"
    );

    assert_eq!(texts("lib.rs", &source), [typeable]);
}

#[test]
fn a_window_with_an_escape_character_is_skipped() {
    let source = "This paragraph clears the screen \x1b[2J when it is shown on a terminal.\n";

    assert!(texts("notes.txt", source).is_empty());
}

#[test]
fn a_clean_paragraph_next_to_one_that_cannot_be_typed_stays_a_challenge() {
    let clean = "The reader walks the folder and keeps the text files.";
    let source = format!("A zero width space \u{200B} hides in this paragraph.\n\n{clean}\n");

    let challenges = cut(Path::new("notes.txt"), &source);

    assert_eq!(challenges.len(), 1);
    assert_eq!(challenges[0].text, clean);
    assert_eq!((challenges[0].first_line, challenges[0].last_line), (3, 3));
}

#[test]
fn a_paragraph_that_cannot_be_typed_splits_the_window_so_each_keeps_its_own_lines() {
    let before = "The reader walks the folder and keeps the text files.";
    let after = "The cutter turns each file into challenges for the test.";
    let source =
        format!("{before}\n\nA zero width space \u{200B} hides in this paragraph.\n\n{after}\n");

    let windows: Vec<(String, usize, usize)> = cut(Path::new("notes.txt"), &source)
        .into_iter()
        .map(|challenge| (challenge.text, challenge.first_line, challenge.last_line))
        .collect();

    assert_eq!(
        windows,
        [(before.to_string(), 1, 1), (after.to_string(), 5, 5)]
    );
}

#[test]
fn a_clean_method_of_an_item_that_cannot_be_typed_stays_a_challenge() {
    let source = "\
impl Bell {
    fn ring(&self) -> &'static str {
        \"ring the terminal bell \x07 here\"
    }

    fn count(&self) -> u32 {
        self.rings + 1
    }
}
";
    assert_eq!(
        texts("bell.rs", source),
        ["fn count(&self) -> u32 {\n    self.rings + 1\n}"]
    );
}

#[test]
fn a_byte_order_mark_at_the_start_of_a_file_is_dropped() {
    let text = "The reader walks the folder and keeps the text files.";

    assert_eq!(texts("notes.txt", &format!("\u{FEFF}{text}\n")), [text]);
}

#[test]
fn a_grammar_file_with_no_item_that_can_be_typed_gives_its_clean_paragraphs() {
    let source = "\
fn ring() -> &'static str {
    \"ring the terminal bell \x07 once\"
}

The bell rings once for a ring and twice for a chime, so a long run ends with a sound.

fn chime() -> &'static str {
    \"ring the terminal bell \x07\x07 twice\"
}
";
    let windows: Vec<_> = cut(Path::new("bell.rs"), source)
        .into_iter()
        .map(|challenge| (challenge.text, challenge.first_line, challenge.last_line))
        .collect();

    assert_eq!(
        windows,
        [(
            "The bell rings once for a ring and twice for a chime, so a long run ends with a sound."
                .to_string(),
            5,
            5
        )]
    );
}

#[test]
fn a_decomposed_accent_is_composed_so_its_paragraph_stays_a_challenge() {
    let source = "\n\nThe cafe\u{301} keeps the text files open all night.\n";

    let challenges = cut(Path::new("notes.txt"), source);

    assert_eq!(challenges.len(), 1);
    assert_eq!(
        challenges[0].text,
        "The caf\u{E9} keeps the text files open all night."
    );
    assert_eq!((challenges[0].first_line, challenges[0].last_line), (3, 3));
}

#[test]
fn a_mark_with_no_composed_form_still_drops_its_paragraph() {
    let source = "The letter q\u{301} has no composed form with this accent mark.\n";

    assert!(texts("notes.txt", source).is_empty());
}
