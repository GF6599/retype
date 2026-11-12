//! Syntax classes for the characters of a challenge, from the same tree-sitter grammars the
//! cutter uses. The interface maps each class to a colour.

use std::path::Path;

use tree_sitter::{Node, Parser};

use crate::challenge::grammar;
use crate::language::Language;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    Plain,
    Keyword,
    Type,
    Function,
    String,
    Number,
    Comment,
    Punctuation,
}

const KEYWORD_NODES: &[&str] = &[
    "self",
    "super",
    "crate",
    "mutable_specifier",
    "true",
    "false",
    "boolean",
    "none",
    "null",
    "undefined",
    "this",
];

const TYPE_NODES: &[&str] = &[
    "type_identifier",
    "primitive_type",
    "predefined_type",
    "builtin_type",
];

const NAME_NODES: &[&str] = &["identifier", "field_identifier", "property_identifier"];

/// Gives one class for each character of `text`. A file with no grammar is plain.
pub fn classes(file: &Path, text: &str) -> Vec<Class> {
    let mut by_byte = vec![Class::Plain; text.len()];
    if let Some(language) = Language::of(file) {
        let mut parser = Parser::new();
        if parser.set_language(&grammar(language, file)).is_ok()
            && let Some(tree) = parser.parse(text, None)
        {
            paint(tree.root_node(), text, &mut by_byte);
        }
    }
    text.char_indices()
        .map(|(index, _)| by_byte[index])
        .collect()
}

fn paint(node: Node, text: &str, by_byte: &mut [Class]) {
    let class = if node.kind().contains("comment") {
        Some(Class::Comment)
    } else if node.kind().contains("string") || node.kind() == "char_literal" {
        Some(Class::String)
    } else if TYPE_NODES.contains(&node.kind()) {
        Some(Class::Type)
    } else if node.child_count() == 0 {
        leaf(node, text)
    } else {
        None
    };
    if let Some(class) = class {
        by_byte[node.start_byte()..node.end_byte()].fill(class);
        return;
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        paint(child, text, by_byte);
    }
}

fn leaf(node: Node, text: &str) -> Option<Class> {
    let kind = node.kind();
    if !node.is_named() {
        let word = kind.chars().any(char::is_alphabetic)
            && kind.chars().all(|c| c.is_alphanumeric() || c == '_');
        return Some(if word {
            Class::Keyword
        } else {
            Class::Punctuation
        });
    }
    if kind.contains("integer") || kind.contains("float") || kind == "number" {
        Some(Class::Number)
    } else if KEYWORD_NODES.contains(&kind) {
        Some(Class::Keyword)
    } else if NAME_NODES.contains(&kind) {
        if names_a_function(node) {
            Some(Class::Function)
        } else if text[node.byte_range()].starts_with(char::is_uppercase) {
            Some(Class::Type)
        } else {
            None
        }
    } else {
        None
    }
}

/// A name is a function when it names a function or method where it is defined, or when it is
/// the callee of a call, directly or as the field of a member access.
fn names_a_function(node: Node) -> bool {
    let Some(parent) = node.parent() else {
        return false;
    };
    let kind = parent.kind();
    if kind.contains("function") || kind.contains("method") {
        return parent.child_by_field_name("name") == Some(node);
    }
    if kind.contains("call") {
        return parent.child_by_field_name("function") == Some(node);
    }
    parent
        .parent()
        .filter(|call| call.kind().contains("call"))
        .is_some_and(|call| call.child_by_field_name("function") == Some(parent))
}
