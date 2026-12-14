use std::io;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use anyhow::Context as _;
use ratatui::crossterm::event::{self, Event};

use crate::color_depth::ColorDepth;
use crate::emulator::{Emulator, GameboyCore, Rom, SavePolicy};
use crate::input::{Action, HoldTimeouts, InputHandler, ReleaseDetection};
use crate::render::{Rasterizer, RenderOptions, RendererKind};
use crate::terminal::{TerminalSession, Tui};
use crate::timing::{FpsCounter, FramePacer, frame_duration};
use crate::ui::{self, Status};

const MAX_CATCH_UP_FRAMES: u32 = 4;

#[derive(Debug, Clone)]
pub struct Config {
    pub rom: PathBuf,
    pub renderer: RendererKind,
    pub render_options: RenderOptions,
    pub cell_height_to_width: f64,
    pub saves: SavePolicy,
    pub hold_timeouts: HoldTimeouts,
}

pub fn run(config: Config) -> anyhow::Result<()> {
    let Config {
        rom,
        renderer,
        render_options,
        cell_height_to_width,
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
    let rasterizer = Rasterizer::new(renderer.build(render_options), cell_height_to_width);

    let mut app = App::new(
        emulator,
        InputHandler::new(release_detection),
        rasterizer,
        ColorDepth::detect(),
        title,
    );
    let result = app.run(session.terminal_mut());
    drop(session);
    result.context("terminal I/O failed")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Flow {
    Continue,
    Quit,
}

struct App<E> {
    emulator: E,
    input: InputHandler,
    rasterizer: Rasterizer,
    color_depth: ColorDepth,
    title: String,
    pacer: FramePacer,
    fps: FpsCounter,
    paused: bool,
    needs_redraw: bool,
    actions: Vec<Action>,
}

impl<E: Emulator> App<E> {
    fn new(
        emulator: E,
        input: InputHandler,
        rasterizer: Rasterizer,
        color_depth: ColorDepth,
        title: String,
    ) -> Self {
        let now = Instant::now();
        Self {
            emulator,
            input,
            rasterizer,
            color_depth,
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
            self.collect_events_until_next_frame()?;
            if self.process_input(Instant::now()) == Flow::Quit {
                return Ok(());
            }
            self.emulate_due_frames(Instant::now());
            if self.needs_redraw {
                self.draw(terminal)?;
            }
        }
    }

    fn collect_events_until_next_frame(&mut self) -> io::Result<()> {
        let until_next_frame = self
            .pacer
            .next_deadline()
            .saturating_duration_since(Instant::now());
        if event::poll(until_next_frame)? {
            self.handle_event(&event::read()?);
            while event::poll(Duration::ZERO)? {
                self.handle_event(&event::read()?);
            }
        }
        Ok(())
    }

    fn handle_event(&mut self, event: &Event) {
        if matches!(event, Event::Resize(..)) {
            self.needs_redraw = true;
        }
        self.input
            .handle_event(event, Instant::now(), &mut self.actions);
    }

    fn process_input(&mut self, now: Instant) -> Flow {
        self.input.release_expired_holds(now, &mut self.actions);
        let mut flow = Flow::Continue;
        for action in std::mem::take(&mut self.actions) {
            match action {
                Action::Press(button) => self.emulator.set_button(button, true),
                Action::Release(button) => self.emulator.set_button(button, false),
                Action::TogglePause => self.toggle_pause(now),
                Action::Quit => flow = Flow::Quit,
            }
        }
        flow
    }

    fn toggle_pause(&mut self, now: Instant) {
        self.paused = !self.paused;
        if self.paused {
            self.release_all_buttons();
        }
        self.needs_redraw = true;
        self.pacer.forget_backlog(now);
    }

    fn release_all_buttons(&mut self) {
        let mut released = Vec::new();
        self.input.release_all(&mut released);
        for action in released {
            if let Action::Release(button) = action {
                self.emulator.set_button(button, false);
            }
        }
    }

    fn emulate_due_frames(&mut self, now: Instant) {
        let due = self.pacer.due_frames(now);
        if self.paused || due == 0 {
            return;
        }
        for _ in 0..due {
            self.emulator.step_frame();
        }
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
        let color_depth = self.color_depth;
        terminal.draw(|frame| ui::draw(frame, rasterizer, color_depth, &screen, &status))?;
        self.needs_redraw = false;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::emulator::Button;
    use crate::frame::{FrameView, SCREEN_HEIGHT, SCREEN_WIDTH};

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
            ColorDepth::TrueColor,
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
        app.emulate_due_frames(start + frame_duration() * 3);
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

        app.emulate_due_frames(now + Duration::from_secs(1));
        assert_eq!(app.emulator.frames, 0);
    }
}
