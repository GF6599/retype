use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::Parser;
use retype::content::QuoteLength;
use retype::history;
use retype::language::Language;
use retype::source::{self, Filter};
use retype::tui;
use retype::tui::app::Mode;

/// Type the code in a folder, or take a classic typing test.
#[derive(Debug, Parser)]
#[command(version, about)]
struct Args {
    /// The folder or file to take the text from.
    #[arg(default_value = ".")]
    path: PathBuf,

    /// Keep only these languages, for example `rust,py`.
    #[arg(long, value_delimiter = ',')]
    langs: Vec<Language>,

    /// Print the files that give challenges, then stop.
    #[arg(long)]
    list: bool,

    /// Start a timed test of this many seconds over common words.
    #[arg(long, value_name = "SECONDS", value_parser = clap::value_parser!(u64).range(1..), group = "mode")]
    time: Option<u64>,

    /// Start a test of this many common words.
    #[arg(long, value_name = "COUNT", value_parser = clap::value_parser!(u64).range(1..=1000), group = "mode")]
    words: Option<u64>,

    /// Start a quote test.
    #[arg(long, group = "mode")]
    quote: bool,

    /// Start free typing with no target.
    #[arg(long, group = "mode")]
    zen: bool,

    /// Start typing code from the folder.
    #[arg(long, group = "mode")]
    code: bool,

    /// Print the history of finished tests, one JSON line each, then stop.
    #[arg(long)]
    export: bool,
}

fn export(file: Option<&Path>) -> ExitCode {
    let Some(file) = file else {
        return ExitCode::SUCCESS;
    };
    match std::fs::read_to_string(file) {
        Ok(text) => {
            print!("{text}");
            ExitCode::SUCCESS
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("retype: {}: {error}", file.display());
            ExitCode::FAILURE
        }
    }
}

fn list(path: &Path, filter: &Filter) -> ExitCode {
    match source::collect(path, filter) {
        Ok(files) => {
            for file in files {
                println!("{}", file.relative.display());
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("retype: {error}");
            ExitCode::FAILURE
        }
    }
}

fn main() -> ExitCode {
    let args = Args::parse();
    let filter = Filter {
        languages: args.langs,
    };
    if args.list {
        return list(&args.path, &filter);
    }
    let history_file = history::path(std::env::var_os("XDG_DATA_HOME"), std::env::var_os("HOME"));
    if args.export {
        return export(history_file.as_deref());
    }
    // Read before the interface starts its loader thread: the local offset is unsound to read
    // once a second thread runs, and the time crate refuses it then.
    let utc_offset =
        time::UtcOffset::current_local_offset().map_or(0, |offset| offset.whole_seconds());
    let mode = if let Some(seconds) = args.time {
        Some(Mode::Time(seconds))
    } else if let Some(count) = args.words {
        Some(Mode::Words(count as usize))
    } else if args.quote {
        Some(Mode::Quote(QuoteLength::Any))
    } else if args.zen {
        Some(Mode::Zen)
    } else {
        args.code.then_some(Mode::Code)
    };
    match tui::run(args.path, filter, mode, history_file, utc_offset) {
        Ok(None) => ExitCode::SUCCESS,
        Ok(Some(message)) => {
            eprintln!("retype: {message}");
            ExitCode::FAILURE
        }
        Err(error) => {
            eprintln!("retype: {error}");
            ExitCode::FAILURE
        }
    }
}
