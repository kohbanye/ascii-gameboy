//! ascii-gameboy: play Game Boy games in the terminal.

use std::process::ExitCode;

use ascii_gameboy::{app, cli::Args};
use clap::Parser;

fn main() -> ExitCode {
    let args = Args::parse();
    // Returning (rather than calling `process::exit`) lets the emulator write
    // the save file and the terminal session restore the screen on drop.
    match app::run(args.into_config()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error:#}");
            ExitCode::FAILURE
        }
    }
}
