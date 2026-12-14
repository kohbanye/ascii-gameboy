//! The emulator abstraction and its implementation on top of the `gameboy` crate.
//!
//! Nothing outside this module refers to types from the `gameboy` crate, so a
//! change of emulator core stays contained here.

mod gameboy;
mod rom;

pub use self::gameboy::{GameboyCore, SavePolicy};
pub use self::rom::{Rom, RomError};
use crate::frame::FrameView;

/// A Game Boy button.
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
    /// Every button, in a fixed order.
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

/// A running console that can be advanced frame by frame.
pub trait Emulator {
    /// Advances emulation by one frame (up to the next vertical blank).
    fn step_frame(&mut self);

    /// The most recently completed frame.
    fn frame(&self) -> FrameView<'_>;

    /// Presses or releases a button.
    fn set_button(&mut self, button: Button, pressed: bool);
}

/// Errors raised while starting an emulator.
#[derive(Debug, thiserror::Error)]
pub enum EmulatorError {
    #[error(transparent)]
    Rom(#[from] RomError),

    #[error("the emulator core rejected the ROM: {0}")]
    CoreRejected(String),
}
