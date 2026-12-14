mod gameboy;
mod rom;

pub use self::gameboy::{GameboyCore, SavePolicy};
pub use self::rom::{Rom, RomError};
use crate::frame::FrameView;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Button {
    Up,
    Down,
    Left,
    Right,
    A,
    B,
    Start,
    Select,
}

impl Button {
    #[cfg(test)]
    pub const ALL: [Self; 8] = [
        Self::Up,
        Self::Down,
        Self::Left,
        Self::Right,
        Self::A,
        Self::B,
        Self::Start,
        Self::Select,
    ];
}

pub trait Emulator {
    fn step_frame(&mut self);
    fn frame(&self) -> FrameView<'_>;
    fn set_button(&mut self, button: Button, pressed: bool);
}

#[derive(Debug, thiserror::Error)]
pub enum EmulatorError {
    #[error(transparent)]
    Rom(#[from] RomError),

    #[error("the emulator core rejected the ROM: {0}")]
    CoreRejected(String),
}
