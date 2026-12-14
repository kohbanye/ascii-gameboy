//! [`Emulator`] implementation backed by the `gameboy` crate.

use std::any::Any;
use std::fmt;
use std::panic;

use gameboy::KeypadKey;
use gameboy::gameboy::Gameboy;

use super::{Button, Emulator, EmulatorError, Rom};
use crate::frame::{FrameView, SCREEN_HEIGHT, SCREEN_WIDTH};

/// Whether battery-backed cartridge RAM is persisted next to the ROM.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SavePolicy {
    /// Load `<rom>.gbsave` at start-up and write it back on exit.
    #[default]
    Enabled,
    /// Never touch the file system.
    Disabled,
}

/// A Game Boy powered by the `gameboy` crate.
pub struct GameboyCore {
    inner: Gameboy,
}

impl GameboyCore {
    /// Boots `rom`.
    ///
    /// # Errors
    ///
    /// Returns an error if the core fails to initialise for this ROM.
    pub fn new(rom: Rom, saves: SavePolicy) -> Result<Self, EmulatorError> {
        let (data, path) = rom.into_parts();
        // With a path the core picks the controller from the header and enables
        // saves; without one it treats every cartridge as MBC3 without RAM saving.
        let save_path = match saves {
            SavePolicy::Enabled => Some(path),
            SavePolicy::Disabled => None,
        };
        let inner = catch_panic(move || Gameboy::new(data, save_path))
            .map_err(EmulatorError::CoreRejected)?;
        Ok(Self { inner })
    }
}

impl Emulator for GameboyCore {
    fn step_frame(&mut self) {
        self.inner.frame();
    }

    fn frame(&self) -> FrameView<'_> {
        FrameView::new(SCREEN_WIDTH, SCREEN_HEIGHT, self.inner.image())
    }

    fn set_button(&mut self, button: Button, pressed: bool) {
        let key = keypad_key(button);
        if pressed {
            self.inner.keydown(key);
        } else {
            self.inner.keyup(key);
        }
    }
}

impl fmt::Debug for GameboyCore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GameboyCore").finish_non_exhaustive()
    }
}

fn keypad_key(button: Button) -> KeypadKey {
    match button {
        Button::Up => KeypadKey::Up,
        Button::Down => KeypadKey::Down,
        Button::Left => KeypadKey::Left,
        Button::Right => KeypadKey::Right,
        Button::A => KeypadKey::A,
        Button::B => KeypadKey::B,
        Button::Start => KeypadKey::Start,
        Button::Select => KeypadKey::Select,
    }
}

/// Runs `f`, turning a panic into an error message.
///
/// The default panic hook is silenced meanwhile so the message is reported
/// once, through the returned error, instead of also being printed to stderr.
fn catch_panic<T>(f: impl FnOnce() -> T + panic::UnwindSafe) -> Result<T, String> {
    let previous_hook = panic::take_hook();
    panic::set_hook(Box::new(|_| {}));
    let result = panic::catch_unwind(f);
    panic::set_hook(previous_hook);
    result.map_err(|payload| panic_message(payload.as_ref()))
}

fn panic_message(payload: &(dyn Any + Send)) -> String {
    if let Some(message) = payload.downcast_ref::<&str>() {
        (*message).to_owned()
    } else if let Some(message) = payload.downcast_ref::<String>() {
        message.clone()
    } else {
        "unknown error".to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_rom;

    fn boot_test_rom() -> GameboyCore {
        let rom = Rom::from_bytes(test_rom::build(), "test.gb").unwrap();
        GameboyCore::new(rom, SavePolicy::Disabled).unwrap()
    }

    fn run_frames(core: &mut GameboyCore, count: usize) {
        for _ in 0..count {
            core.step_frame();
        }
    }

    #[test]
    fn renders_the_test_pattern() {
        let mut core = boot_test_rom();
        run_frames(&mut core, 5);

        let frame = core.frame();
        assert_eq!(
            (frame.width(), frame.height()),
            (SCREEN_WIDTH, SCREEN_HEIGHT)
        );
        assert!(frame.luma(0, 0) < 64, "first stripe should be dark");
        assert!(frame.luma(8, 0) > 192, "second stripe should be light");
    }

    #[test]
    fn reacts_to_buttons() {
        let mut core = boot_test_rom();
        run_frames(&mut core, 5);

        core.set_button(Button::A, true);
        run_frames(&mut core, 2);
        assert!(
            core.frame().luma(0, 0) > 192,
            "holding A inverts the palette"
        );

        core.set_button(Button::A, false);
        run_frames(&mut core, 2);
        assert!(
            core.frame().luma(0, 0) < 64,
            "releasing A restores the palette"
        );
    }

    #[test]
    fn panic_becomes_error() {
        let result = catch_panic(|| -> () { panic!("boom") });
        assert_eq!(result.unwrap_err(), "boom");
    }
}
