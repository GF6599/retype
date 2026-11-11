use std::path::PathBuf;
use std::process::ExitCode;

use clap::Parser;

/// Type the code in a folder, or take a classic typing test.
#[derive(Debug, Parser)]
#[command(version, about)]
struct Args {
    /// The folder or file to take the text from.
    #[arg(default_value = ".")]
    path: PathBuf,
}

fn main() -> ExitCode {
    let _args = Args::parse();
    ExitCode::SUCCESS
}
