const USAGE: &str = "\
Runs a ROM without a terminal and writes selected frames as PGM images.

usage: dump_frames <ROM> <OUT_DIR> <STEP>...

steps, run in order:
  wait:<frames>            emulate without input
  tap:<button>             press for 6 frames, then release for 6
  hold:<button>:<frames>   press for the given frames, then release
  capture:<name>           write <OUT_DIR>/<name>.pgm
  ascii:<name>:<COLS>x<ROWS>  write the ASCII rendering for a terminal area to <OUT_DIR>/<name>.txt

buttons: up, down, left, right, a, b, start, select";

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, bail};
use ascii_gameboy::headless::{Button, Headless};

const TAP_FRAMES: u32 = 6;

fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let (Some(rom), Some(out_dir)) = (args.next(), args.next()) else {
        bail!(USAGE);
    };
    let out_dir = PathBuf::from(out_dir);
    fs::create_dir_all(&out_dir)?;

    let mut gameboy = Headless::boot(Path::new(&rom))?;
    for step in args {
        run_step(&mut gameboy, &step, &out_dir).with_context(|| format!("step `{step}`"))?;
    }
    Ok(())
}

fn run_step(gameboy: &mut Headless, step: &str, out_dir: &Path) -> anyhow::Result<()> {
    let parts: Vec<&str> = step.split(':').collect();
    match parts.as_slice() {
        ["wait", frames] => gameboy.run_frames(frames.parse()?),
        ["tap", button] => hold(gameboy, parse_button(button)?, TAP_FRAMES),
        ["hold", button, frames] => hold(gameboy, parse_button(button)?, frames.parse()?),
        ["capture", name] => write_pgm(gameboy, &out_dir.join(format!("{name}.pgm")))?,
        ["ascii", name, area] => {
            let (cols, rows) = area.split_once('x').context("expected <COLS>x<ROWS>")?;
            let text = gameboy.ascii(cols.parse()?, rows.parse()?).join("\n");
            fs::write(out_dir.join(format!("{name}.txt")), text + "\n")?;
        }
        _ => bail!("unknown step"),
    }
    Ok(())
}

fn hold(gameboy: &mut Headless, button: Button, frames: u32) {
    gameboy.set_button(button, true);
    gameboy.run_frames(frames);
    gameboy.set_button(button, false);
    gameboy.run_frames(TAP_FRAMES);
}

fn parse_button(name: &str) -> anyhow::Result<Button> {
    Ok(match name {
        "up" => Button::Up,
        "down" => Button::Down,
        "left" => Button::Left,
        "right" => Button::Right,
        "a" => Button::A,
        "b" => Button::B,
        "start" => Button::Start,
        "select" => Button::Select,
        _ => bail!("unknown button `{name}`"),
    })
}

fn write_pgm(gameboy: &Headless, path: &Path) -> anyhow::Result<()> {
    let (width, height) = Headless::screen_size();
    let mut image = format!("P5\n{width} {height}\n255\n").into_bytes();
    image.extend(gameboy.luma());
    fs::write(path, image)?;
    Ok(())
}
