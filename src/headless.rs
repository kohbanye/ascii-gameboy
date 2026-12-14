use std::path::Path;

pub use crate::emulator::Button;
use crate::emulator::{Emulator, EmulatorError, GameboyCore, Rom, SavePolicy};
use crate::frame::{SCREEN_HEIGHT, SCREEN_WIDTH};
use crate::render::{AsciiRenderer, GridSize, Rasterizer};

const TYPICAL_CELL_HEIGHT_TO_WIDTH: f64 = 2.0;

#[derive(Debug)]
pub struct Headless {
    core: GameboyCore,
}

impl Headless {
    pub fn boot(rom: &Path) -> Result<Self, EmulatorError> {
        let rom = Rom::load(rom)?;
        Ok(Self {
            core: GameboyCore::new(rom, SavePolicy::Disabled)?,
        })
    }

    pub fn run_frames(&mut self, frames: u32) {
        for _ in 0..frames {
            self.core.step_frame();
        }
    }

    pub fn set_button(&mut self, button: Button, pressed: bool) {
        self.core.set_button(button, pressed);
    }

    pub fn screen_size() -> (usize, usize) {
        (SCREEN_WIDTH, SCREEN_HEIGHT)
    }

    pub fn luma(&self) -> Vec<u8> {
        let frame = self.core.frame();
        (0..frame.height())
            .flat_map(|y| (0..frame.width()).map(move |x| frame.luma(x, y)))
            .collect()
    }

    pub fn ascii(&self, cols: usize, rows: usize) -> Vec<String> {
        let mut rasterizer = Rasterizer::new(
            Box::new(AsciiRenderer::new(false)),
            TYPICAL_CELL_HEIGHT_TO_WIDTH,
        );
        rasterizer
            .rasterize(&self.core.frame(), GridSize { cols, rows })
            .rows()
            .map(|row| row.iter().collect())
            .collect()
    }
}
