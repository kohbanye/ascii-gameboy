use std::any::Any;
use std::fmt;
use std::panic;

use gameboy::KeypadKey;
use gameboy::cpu::core::Cpu;

use super::{Button, Emulator, EmulatorError, Rom};
use crate::frame::{FrameView, SCREEN_HEIGHT, SCREEN_WIDTH};

const CYCLES_PER_FRAME: u32 = 154 * 456;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SavePolicy {
    #[default]
    Enabled,
    Disabled,
}

// Drives the crate's `Cpu` rather than its `Gameboy` wrapper: `Gameboy::frame`
// never returns while a game keeps the LCD off, which would freeze the app.
pub struct GameboyCore {
    cpu: Cpu<'static>,
}

impl GameboyCore {
    pub fn new(rom: Rom, saves: SavePolicy) -> Result<Self, EmulatorError> {
        let (data, path) = rom.into_parts();
        // Without a path the core also ignores the cartridge type and emulates MBC3.
        let save_path = match saves {
            SavePolicy::Enabled => Some(path),
            SavePolicy::Disabled => None,
        };
        let cpu = catch_panic_silently(move || Cpu::new(data, save_path))
            .map_err(EmulatorError::CoreRejected)?;
        Ok(Self { cpu })
    }
}

impl Emulator for GameboyCore {
    fn step_frame(&mut self) {
        let mut cycles = 0;
        while cycles < CYCLES_PER_FRAME {
            cycles += self.cpu.do_cycle();
            let screen_redrawn = std::mem::take(&mut self.cpu.memory.gpu.updated);
            if screen_redrawn {
                break;
            }
        }
    }

    fn frame(&self) -> FrameView<'_> {
        FrameView::new(SCREEN_WIDTH, SCREEN_HEIGHT, &self.cpu.memory.gpu.data[..])
    }

    fn set_button(&mut self, button: Button, pressed: bool) {
        let key = keypad_key(button);
        let keypad = &mut self.cpu.memory.keypad;
        if pressed {
            keypad.keydown(key);
        } else {
            keypad.keyup(key);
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

fn catch_panic_silently<T>(f: impl FnOnce() -> T + panic::UnwindSafe) -> Result<T, String> {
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
        let rom = Rom::from_bytes(
            test_rom::build_stripes_inverted_while_a_is_held(),
            "test.gb",
        )
        .unwrap();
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
    fn step_frame_returns_while_lcd_is_off() {
        let (done, finished) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let rom = Rom::from_bytes(test_rom::build_lcd_off(), "lcd-off.gb").unwrap();
            let mut core = GameboyCore::new(rom, SavePolicy::Disabled).unwrap();
            run_frames(&mut core, 3);
            done.send(()).unwrap();
        });
        assert!(
            finished
                .recv_timeout(std::time::Duration::from_secs(5))
                .is_ok(),
            "step_frame did not return with the LCD off"
        );
    }

    #[test]
    fn panic_becomes_error() {
        let result = catch_panic_silently(|| -> () { panic!("boom") });
        assert_eq!(result.unwrap_err(), "boom");
    }
}
