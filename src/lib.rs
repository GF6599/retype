//! The typing engine, the source reader and the cutter use no terminal types. The interface
//! lives in `tui`, the only module that uses ratatui and crossterm.

pub mod challenge;
pub mod content;
pub mod engine;
pub mod highlight;
pub mod history;
pub mod language;
pub mod source;
pub mod tui;
