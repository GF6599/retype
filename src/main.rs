use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::Parser;
use retype::content::QuoteLength;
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
    match tui::run(args.path, filter, mode) {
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
