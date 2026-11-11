# CLAUDE.md

## Project overview

retype is a terminal typing trainer, written in Rust. It makes typing challenges from the code in any folder, and it has the timed, word, quote and zen tests of a classic typing test. clap parses the flags. The crate is a library (`src/lib.rs`) and a binary (`src/main.rs`), so the integration tests in `tests/` can use the library.

## Layout rule

The typing engine and the source reader live in the library and use no terminal types. Only the interface module depends on ratatui and crossterm. A test of the engine or the reader therefore runs with no terminal.

## Content and licence

retype is MIT. Each word list and quote set that ships must have a licence that permits an MIT binary. Record its source and licence beside the file. Do not copy content from a GPL project, such as Monkeytype or its forks.

## Commands

| Recipe | Runs |
|---|---|
| `just check` | clippy with warnings denied, the tests, `cargo deny check`, and the format check. CI runs the same recipe |
| `just test` | `cargo test --locked --all-targets` |
| `just fmt` | `cargo fmt --all` |
| `just tools` | installs the pinned cargo-deny |
| `just run [ARGS]` | `cargo run` with the arguments |
| `just ship` | the release build, signed ad hoc, copied to `~/self-made-bin/` |

## Tests

An integration test file starts with `#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]`. The clippy test exemptions cover only `#[test]` functions, not a helper in the same file.

## Commits

Gitmoji, `<emoji> <scope>: Subject`, subject only.
