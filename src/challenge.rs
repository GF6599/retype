use std::path::{Path, PathBuf};

use tree_sitter::{Node, Parser};
use unicode_normalization::UnicodeNormalization;
use unicode_width::UnicodeWidthChar;

use crate::language::Language;

/// A shorter chunk, such as `fn tiny() {}`, is over before a speed means anything.
pub const MIN_CHARS: usize = 40;
pub const MAX_LINES: usize = 25;
pub const MAX_CHARS: usize = 1200;

const TAB: &str = "    ";

/// One piece of text to type, and where it comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Challenge {
    pub file: PathBuf,
    /// The first and last line in the file, counted from 1.
    pub first_line: usize,
    pub last_line: usize,
    pub language: Option<Language>,
    pub text: String,
}

/// Cuts the text of `file` into challenges: syntax chunks where a grammar exists, and
/// paragraph windows for any other file, or for a grammar file with no chunk.
pub fn cut(file: &Path, source: &str) -> Vec<Challenge> {
    let language = Language::of(file);
    let source = normalise_file(source);
    let pieces = language
        .and_then(|language| syntax_pieces(language, file, &source))
        .filter(|pieces| !pieces.is_empty())
        .unwrap_or_else(|| window_pieces(&source));
    pieces
        .into_iter()
        .map(|piece| Challenge {
            file: file.to_path_buf(),
            first_line: piece.first_line,
            last_line: piece.last_line,
            language,
            text: piece.text,
        })
        .collect()
}

struct Piece {
    first_line: usize,
    last_line: usize,
    text: String,
}

/// Checks that each character other than a line break has a width on the screen, because a
/// control character or a zero-width character shows as nothing and hides the key to press.
fn can_be_typed(text: &str) -> bool {
    text.chars()
        .all(|character| character == '\n' || character.width().is_some_and(|width| width > 0))
}

/// Keeps the line count, so a line number in the result is a line number in the file. Composes
/// the text to NFC, because a key press gives a composed letter, and a decomposed letter carries
/// a zero-width mark that cannot be typed.
fn normalise_file(source: &str) -> String {
    source
        .strip_prefix('\u{FEFF}')
        .unwrap_or(source)
        .nfc()
        .collect::<String>()
        .replace("\r\n", "\n")
        .replace('\t', TAB)
        .lines()
        .map(str::trim_end)
        .collect::<Vec<_>>()
        .join("\n")
}

/// Removes the indentation that all lines share, the blank lines at each end, and each run
/// of blank lines after the first. The indentation counts spaces only, because tabs are already
/// spaces here, and a cut inside another whitespace character would lose the line.
fn normalise_chunk(text: &str) -> String {
    let indent = text
        .lines()
        .filter(|line| !line.is_empty())
        .map(|line| line.len() - line.trim_start_matches(' ').len())
        .min()
        .unwrap_or(0);
    let mut lines: Vec<&str> = Vec::new();
    for line in text.lines() {
        let line = line.get(indent..).unwrap_or("");
        if line.is_empty() && lines.last().is_none_or(|last| last.is_empty()) {
            continue;
        }
        lines.push(line);
    }
    while lines.last().is_some_and(|last| last.is_empty()) {
        lines.pop();
    }
    lines.join("\n")
}

fn fits(text: &str) -> Fit {
    let chars = text.chars().count();
    if chars < MIN_CHARS {
        Fit::TooSmall
    } else if chars > MAX_CHARS || text.lines().count() > MAX_LINES {
        Fit::TooLarge
    } else {
        Fit::Fits
    }
}

enum Fit {
    Fits,
    TooSmall,
    TooLarge,
}

pub(crate) fn grammar(language: Language, file: &Path) -> tree_sitter::Language {
    match language {
        Language::Rust => tree_sitter_rust::LANGUAGE.into(),
        Language::TypeScript if file.extension().is_some_and(|extension| extension == "tsx") => {
            tree_sitter_typescript::LANGUAGE_TSX.into()
        }
        Language::TypeScript => tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
        Language::JavaScript => tree_sitter_javascript::LANGUAGE.into(),
        Language::Python => tree_sitter_python::LANGUAGE.into(),
        Language::Go => tree_sitter_go::LANGUAGE.into(),
    }
}

fn item_kinds(language: Language) -> &'static [&'static str] {
    match language {
        Language::Rust => &[
            "function_item",
            "struct_item",
            "enum_item",
            "union_item",
            "trait_item",
            "impl_item",
            "macro_definition",
        ],
        Language::TypeScript => &[
            "function_declaration",
            "generator_function_declaration",
            "class_declaration",
            "abstract_class_declaration",
            "method_definition",
            "interface_declaration",
            "type_alias_declaration",
            "enum_declaration",
        ],
        Language::JavaScript => &[
            "function_declaration",
            "generator_function_declaration",
            "class_declaration",
            "method_definition",
        ],
        Language::Python => &[
            "function_definition",
            "class_definition",
            "decorated_definition",
        ],
        Language::Go => &[
            "function_declaration",
            "method_declaration",
            "type_declaration",
        ],
    }
}

/// None when the grammar cannot parse, so the file still gives windows.
fn syntax_pieces(language: Language, file: &Path, source: &str) -> Option<Vec<Piece>> {
    let mut parser = Parser::new();
    parser.set_language(&grammar(language, file)).ok()?;
    let tree = parser.parse(source, None)?;
    let mut pieces = Vec::new();
    collect_items(tree.root_node(), language, source, &mut pieces);
    Some(pieces)
}

/// Takes a chunk that fits whole, and takes the items inside a chunk that is too large, that
/// holds a parse error, or that holds a character that cannot be typed.
fn collect_items(node: Node, language: Language, source: &str, pieces: &mut Vec<Piece>) {
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if is_item(child, language) && !child.has_error() {
            let piece = item_piece(child, language, source);
            match fits(&piece.text) {
                Fit::Fits if can_be_typed(&piece.text) => {
                    pieces.push(piece);
                    continue;
                }
                Fit::TooSmall => continue,
                Fit::Fits | Fit::TooLarge => {}
            }
        }
        collect_items(child, language, source, pieces);
    }
}

fn is_item(node: Node, language: Language) -> bool {
    match node.kind() {
        "export_statement" => node
            .child_by_field_name("declaration")
            .is_some_and(|declaration| is_item(declaration, language)),
        "lexical_declaration"
            if matches!(language, Language::JavaScript | Language::TypeScript) =>
        {
            let mut cursor = node.walk();
            node.named_children(&mut cursor).any(|declarator| {
                declarator
                    .child_by_field_name("value")
                    .is_some_and(|value| {
                        matches!(value.kind(), "arrow_function" | "function_expression")
                    })
            })
        }
        kind => item_kinds(language).contains(&kind),
    }
}

fn item_piece(node: Node, language: Language, source: &str) -> Piece {
    let mut first = node;
    if language == Language::Rust {
        while let Some(previous) = first
            .prev_sibling()
            .filter(|p| p.kind() == "attribute_item")
        {
            first = previous;
        }
    }
    let start = line_start_if_indented(source, first.start_byte());
    Piece {
        first_line: first.start_position().row + 1,
        last_line: node.end_position().row + 1,
        text: normalise_chunk(&source[start..node.end_byte()]),
    }
}

/// Takes the indentation before a node too, so the shared indentation of its lines comes off
/// evenly. Text before the node on its line, such as `x = `, stays out.
fn line_start_if_indented(source: &str, start: usize) -> usize {
    let line_start = source[..start].rfind('\n').map_or(0, |newline| newline + 1);
    if source[line_start..start].trim().is_empty() {
        line_start
    } else {
        start
    }
}

/// A paragraph is a run of lines with no blank line. A window holds whole paragraphs up to the
/// size limits, and a paragraph over the limits is cut into pieces that fit. Drops a paragraph
/// with a character that cannot be typed and ends the window there, so a window stays one run
/// of the file.
fn window_pieces(source: &str) -> Vec<Piece> {
    let mut paragraphs: Vec<Vec<(usize, &str)>> = Vec::new();
    let mut current: Vec<(usize, &str)> = Vec::new();
    for (index, line) in source.lines().enumerate() {
        if line.is_empty() {
            paragraphs.extend((!current.is_empty()).then(|| std::mem::take(&mut current)));
        } else {
            current.push((index + 1, line));
        }
    }
    paragraphs.extend((!current.is_empty()).then_some(current));

    let mut pieces = Vec::new();
    let mut window: Vec<Vec<(usize, &str)>> = Vec::new();
    for paragraph in paragraphs {
        if !paragraph.iter().all(|(_, line)| can_be_typed(line)) {
            pieces.extend(window_piece(&window));
            window.clear();
            continue;
        }
        for part in split_paragraph(paragraph) {
            let mut candidate = window.clone();
            candidate.push(part.clone());
            if matches!(fits(&window_text(&candidate)), Fit::TooLarge) {
                pieces.extend(window_piece(&window));
                window = vec![part];
            } else {
                window = candidate;
            }
        }
    }
    pieces.extend(window_piece(&window));
    pieces
}

/// A line longer than the character limit can never fit, so it is dropped.
fn split_paragraph(paragraph: Vec<(usize, &str)>) -> Vec<Vec<(usize, &str)>> {
    let mut parts = Vec::new();
    let mut part: Vec<(usize, &str)> = Vec::new();
    let mut chars = 0;
    for (number, line) in paragraph {
        let length = line.chars().count();
        if length > MAX_CHARS {
            continue;
        }
        if part.len() == MAX_LINES || chars + length + 1 > MAX_CHARS {
            parts.push(std::mem::take(&mut part));
            chars = 0;
        }
        chars += length + 1;
        part.push((number, line));
    }
    parts.extend((!part.is_empty()).then_some(part));
    parts
}

fn window_text(window: &[Vec<(usize, &str)>]) -> String {
    let paragraphs: Vec<String> = window
        .iter()
        .map(|paragraph| {
            let lines: Vec<&str> = paragraph.iter().map(|(_, line)| *line).collect();
            lines.join("\n")
        })
        .collect();
    normalise_chunk(&paragraphs.join("\n\n"))
}

fn window_piece(window: &[Vec<(usize, &str)>]) -> Option<Piece> {
    let first_line = window.first()?.first()?.0;
    let last_line = window.last()?.last()?.0;
    let text = window_text(window);
    matches!(fits(&text), Fit::Fits).then_some(Piece {
        first_line,
        last_line,
        text,
    })
}
