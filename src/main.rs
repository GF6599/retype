use std::path::PathBuf;
use std::process::ExitCode;

use clap::Parser;
use retype::language::Language;
use retype::source::{self, Filter};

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

fn main() -> ExitCode {
    let args = Args::parse();
    let filter = Filter {
        languages: args.langs,
    };
    let files = match source::collect(&args.path, &filter) {
        Ok(files) => files,
        Err(error) => {
            eprintln!("retype: {error}");
            return ExitCode::FAILURE;
        }
    };
    if args.list {
        for file in files {
            println!("{}", file.relative.display());
        }
    }
    ExitCode::SUCCESS
}
