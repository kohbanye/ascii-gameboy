pub mod app;
pub mod cli;

mod color_depth;
mod emulator;
mod frame;
mod input;
mod render;
mod terminal;
mod timing;
mod ui;

#[cfg(test)]
mod test_rom;
