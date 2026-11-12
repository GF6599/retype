use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::Parser;
use retype::language::Language;
use retype::source::{self, Filter};
use retype::tui;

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
    match tui::run(args.path, filter) {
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
