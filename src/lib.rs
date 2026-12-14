//! A terminal frontend for the [`gameboy`] emulator crate.
//!
//! The emulator core is used as-is; this crate only adds text rendering,
//! keyboard input, the run loop and terminal management. See
//! `docs/DESIGN.md` for the overall design.

pub mod app;
pub mod cli;
pub mod emulator;
pub mod frame;
pub mod input;
pub mod render;
pub mod terminal;
pub mod timing;
pub mod ui;

#[cfg(test)]
pub(crate) mod test_rom;
