use std::path::PathBuf;
use std::time::Duration;

use clap::Parser;

use crate::app::Config;
use crate::emulator::SavePolicy;
use crate::input::HoldTimeouts;
use crate::render::{RenderOptions, RendererKind};

/// Play Game Boy games in the terminal, drawn with text characters.
#[derive(Debug, Parser)]
#[command(version, about)]
pub struct Args {
    /// Path to the ROM file.
    pub rom: PathBuf,

    /// How the screen is drawn.
    #[arg(long, value_enum, default_value_t)]
    pub renderer: RendererKind,

    /// Swap light and dark (useful on light terminal backgrounds).
    #[arg(long)]
    pub invert: bool,

    /// Height of a terminal cell divided by its width.
    #[arg(long, value_name = "RATIO", default_value_t = 2.0, value_parser = parse_cell_aspect)]
    pub cell_aspect: f64,

    /// Do not load or write the cartridge save file (<rom>.gbsave).
    #[arg(long)]
    pub no_save: bool,

    /// How long a key counts as held after the first press, on terminals
    /// that do not report key releases.
    #[arg(long, value_name = "MS", default_value_t = 500)]
    pub initial_hold_ms: u64,

    /// How long a key counts as held after each auto-repeat, on terminals
    /// that do not report key releases.
    #[arg(long, value_name = "MS", default_value_t = 150)]
    pub repeat_hold_ms: u64,
}

impl Args {
    pub fn into_config(self) -> Config {
        Config {
            rom: self.rom,
            renderer: self.renderer,
            render_options: RenderOptions {
                invert: self.invert,
            },
            cell_height_to_width: self.cell_aspect,
            saves: if self.no_save {
                SavePolicy::Disabled
            } else {
                SavePolicy::Enabled
            },
            hold_timeouts: HoldTimeouts {
                after_first_press: Duration::from_millis(self.initial_hold_ms),
                after_repeat: Duration::from_millis(self.repeat_hold_ms),
            },
        }
    }
}

fn parse_cell_aspect(value: &str) -> Result<f64, String> {
    let ratio: f64 = value
        .parse()
        .map_err(|_| format!("`{value}` is not a number"))?;
    if (0.25..=8.0).contains(&ratio) {
        Ok(ratio)
    } else {
        Err("expected a ratio between 0.25 and 8".to_owned())
    }
}

#[cfg(test)]
mod tests {
    use clap::CommandFactory;

    use super::*;

    #[test]
    fn command_definition_is_valid() {
        Args::command().debug_assert();
    }

    #[test]
    fn defaults() {
        let config = Args::parse_from(["ascii-gameboy", "game.gb"]).into_config();
        assert_eq!(config.rom, PathBuf::from("game.gb"));
        assert_eq!(config.renderer, RendererKind::HalfBlock);
        assert_eq!(config.saves, SavePolicy::Enabled);
        assert_eq!(config.hold_timeouts, HoldTimeouts::default());
        assert!((config.cell_height_to_width - 2.0).abs() < f64::EPSILON);
    }

    #[test]
    fn options() {
        let config = Args::parse_from([
            "ascii-gameboy",
            "game.gb",
            "--invert",
            "--no-save",
            "--cell-aspect",
            "2.5",
            "--repeat-hold-ms",
            "200",
        ])
        .into_config();
        assert!(config.render_options.invert);
        assert_eq!(config.saves, SavePolicy::Disabled);
        assert!((config.cell_height_to_width - 2.5).abs() < f64::EPSILON);
        assert_eq!(
            config.hold_timeouts.after_repeat,
            Duration::from_millis(200)
        );
    }

    #[test]
    fn rejects_bad_cell_aspect() {
        assert!(Args::try_parse_from(["ascii-gameboy", "game.gb", "--cell-aspect", "0"]).is_err());
        assert!(Args::try_parse_from(["ascii-gameboy", "game.gb", "--cell-aspect", "x"]).is_err());
    }
}
