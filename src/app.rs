//! The main loop: input, emulation at hardware speed, and drawing.

use std::io;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use anyhow::Context as _;
use ratatui::crossterm::event::{self, Event};

use crate::emulator::{Emulator, GameboyCore, Rom, SavePolicy};
use crate::input::{Action, HoldTimeouts, InputHandler, ReleaseDetection};
use crate::render::{Rasterizer, RenderOptions, RendererKind};
use crate::terminal::{TerminalSession, Tui};
use crate::timing::{FpsCounter, FramePacer, frame_duration};
use crate::ui::{self, Status};

/// Frames emulated at most in one go when the loop falls behind.
const MAX_CATCH_UP_FRAMES: u32 = 4;

/// Everything needed to start the application.
#[derive(Debug, Clone)]
pub struct Config {
    pub rom: PathBuf,
    pub renderer: RendererKind,
    pub render_options: RenderOptions,
    /// Terminal cell height divided by its width.
    pub cell_aspect: f64,
    pub saves: SavePolicy,
    /// Used when the terminal does not report key releases.
    pub hold_timeouts: HoldTimeouts,
}

/// Loads the ROM, takes over the terminal and runs until the user quits.
///
/// # Errors
///
/// Returns an error if the ROM cannot be started or the terminal fails.
pub fn run(config: Config) -> anyhow::Result<()> {
    let Config {
        rom,
        renderer,
        render_options,
        cell_aspect,
        saves,
        hold_timeouts,
    } = config;

    let rom = Rom::load(rom)?;
    let title = rom.title();
    let emulator = GameboyCore::new(rom, saves)?;

    let mut session = TerminalSession::start().context("failed to set up the terminal")?;
    let release_detection = if session.reports_key_releases() {
        ReleaseDetection::Events
    } else {
        ReleaseDetection::Timeout(hold_timeouts)
    };
    let rasterizer = Rasterizer::new(renderer.build(render_options), cell_aspect);

    let mut app = App::new(
        emulator,
        InputHandler::new(release_detection),
        rasterizer,
        title,
    );
    app.run(session.terminal_mut())
        .context("terminal I/O failed")
    // `session` is dropped here, restoring the terminal before any error is printed.
}

/// Whether the main loop should keep going.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Flow {
    Continue,
    Quit,
}

struct App<E> {
    emulator: E,
    input: InputHandler,
    rasterizer: Rasterizer,
    title: String,
    pacer: FramePacer,
    fps: FpsCounter,
    paused: bool,
    needs_redraw: bool,
    actions: Vec<Action>,
}

impl<E: Emulator> App<E> {
    fn new(emulator: E, input: InputHandler, rasterizer: Rasterizer, title: String) -> Self {
        let now = Instant::now();
        Self {
            emulator,
            input,
            rasterizer,
            title,
            pacer: FramePacer::new(frame_duration(), MAX_CATCH_UP_FRAMES, now),
            fps: FpsCounter::new(now),
            paused: false,
            needs_redraw: true,
            actions: Vec::new(),
        }
    }

    fn run(&mut self, terminal: &mut Tui) -> io::Result<()> {
        loop {
            self.wait_for_events()?;
            if self.process_input(Instant::now()) == Flow::Quit {
                return Ok(());
            }
            self.advance(Instant::now());
            if self.needs_redraw {
                self.draw(terminal)?;
            }
        }
    }

    /// Feeds terminal events to the input handler until the next frame is due.
    fn wait_for_events(&mut self) -> io::Result<()> {
        let mut timeout = self
            .pacer
            .next_deadline()
            .saturating_duration_since(Instant::now());
        while event::poll(timeout)? {
            let event = event::read()?;
            if matches!(event, Event::Resize(..)) {
                self.needs_redraw = true;
            }
            self.input
                .handle_event(&event, Instant::now(), &mut self.actions);
            // Drain whatever else is pending without waiting again.
            timeout = Duration::ZERO;
        }
        Ok(())
    }

    /// Applies pending input actions to the emulator.
    fn process_input(&mut self, now: Instant) -> Flow {
        self.input.expire(now, &mut self.actions);
        let mut actions = std::mem::take(&mut self.actions);
        let mut flow = Flow::Continue;
        for action in actions.drain(..) {
            match action {
                Action::Press(button) => self.emulator.set_button(button, true),
                Action::Release(button) => self.emulator.set_button(button, false),
                Action::TogglePause => self.toggle_pause(now),
                Action::Quit => flow = Flow::Quit,
            }
        }
        // Hand the allocation back for the next round.
        self.actions = actions;
        flow
    }

    fn toggle_pause(&mut self, now: Instant) {
        self.paused = !self.paused;
        if self.paused {
            // Buttons let go during the pause must not stay pressed afterwards.
            let mut released = Vec::new();
            self.input.release_all(&mut released);
            for action in released {
                if let Action::Release(button) = action {
                    self.emulator.set_button(button, false);
                }
            }
        }
        self.needs_redraw = true;
        // Do not try to catch up on the time spent paused.
        self.pacer.restart(now);
    }

    /// Emulates the frames due at `now`.
    fn advance(&mut self, now: Instant) {
        let due = self.pacer.due_frames(now);
        if self.paused || due == 0 {
            return;
        }
        for _ in 0..due {
            self.emulator.step_frame();
        }
        // Only the latest frame is drawn; skipped frames keep emulation at full speed.
        self.fps.tick(now);
        self.needs_redraw = true;
    }

    fn draw(&mut self, terminal: &mut Tui) -> io::Result<()> {
        let status = Status {
            title: &self.title,
            fps: self.fps.fps(),
            paused: self.paused,
            release_detection: self.input.release_detection(),
        };
        let screen = self.emulator.frame();
        let rasterizer = &mut self.rasterizer;
        terminal.draw(|frame| ui::draw(frame, rasterizer, &screen, &status))?;
        self.needs_redraw = false;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::emulator::Button;
    use crate::frame::{FrameView, SCREEN_HEIGHT, SCREEN_WIDTH};

    /// Records what the app asks of the emulator.
    struct FakeEmulator {
        frames: u32,
        pressed: Vec<Button>,
        screen: Vec<u8>,
    }

    impl FakeEmulator {
        fn new() -> Self {
            Self {
                frames: 0,
                pressed: Vec::new(),
                screen: vec![255; SCREEN_WIDTH * SCREEN_HEIGHT * 4],
            }
        }
    }

    impl Emulator for FakeEmulator {
        fn step_frame(&mut self) {
            self.frames += 1;
        }

        fn frame(&self) -> FrameView<'_> {
            FrameView::new(SCREEN_WIDTH, SCREEN_HEIGHT, &self.screen)
        }

        fn set_button(&mut self, button: Button, pressed: bool) {
            self.pressed.retain(|&b| b != button);
            if pressed {
                self.pressed.push(button);
            }
        }
    }

    fn app() -> App<FakeEmulator> {
        let rasterizer = Rasterizer::new(RendererKind::Ascii.build(RenderOptions::default()), 2.0);
        App::new(
            FakeEmulator::new(),
            InputHandler::new(ReleaseDetection::Events),
            rasterizer,
            "TEST".to_owned(),
        )
    }

    #[test]
    fn button_actions_reach_the_emulator() {
        let mut app = app();
        app.actions.push(Action::Press(Button::Start));
        assert_eq!(app.process_input(Instant::now()), Flow::Continue);
        assert_eq!(app.emulator.pressed, [Button::Start]);

        app.actions.push(Action::Release(Button::Start));
        app.process_input(Instant::now());
        assert!(app.emulator.pressed.is_empty());
    }

    #[test]
    fn quit_stops_the_loop() {
        let mut app = app();
        app.actions.push(Action::Quit);
        assert_eq!(app.process_input(Instant::now()), Flow::Quit);
    }

    #[test]
    fn emulates_frames_in_real_time() {
        let mut app = app();
        let start = app
            .pacer
            .next_deadline()
            .checked_sub(frame_duration())
            .unwrap();
        app.advance(start + frame_duration() * 3);
        assert_eq!(app.emulator.frames, 3);
        assert!(app.needs_redraw);
    }

    #[test]
    fn pause_freezes_emulation_and_releases_buttons() {
        let mut app = app();
        let now = Instant::now();
        app.input.handle_event(
            &Event::Key(event::KeyEvent::new(
                event::KeyCode::Char('z'),
                event::KeyModifiers::NONE,
            )),
            now,
            &mut app.actions,
        );
        app.actions.push(Action::TogglePause);
        app.process_input(now);
        assert!(app.paused);
        assert!(app.emulator.pressed.is_empty());

        app.advance(now + Duration::from_secs(1));
        assert_eq!(app.emulator.frames, 0);
    }
}
