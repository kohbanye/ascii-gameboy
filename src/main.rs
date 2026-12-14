use std::process::ExitCode;

use ascii_gameboy::{app, cli::Args};
use clap::Parser;

fn main() -> ExitCode {
    let args = Args::parse();
    match app::run(args.into_config()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error:#}");
            ExitCode::FAILURE
        }
    }
}
