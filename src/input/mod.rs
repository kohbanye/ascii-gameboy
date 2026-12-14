//! Translating terminal key events into emulator actions.
//!
//! [`InputHandler`] is fed terminal events and the current time and answers
//! with [`Action`]s; it never reads from the terminal itself, which keeps it
//! deterministic and testable.

mod hold;
mod keymap;

use std::time::Instant;

use ratatui::crossterm::event::{Event, KeyEventKind};

use self::hold::HoldTracker;
pub use self::hold::{HoldTimeouts, ReleaseDetection};
use self::keymap::Command;
use crate::emulator::Button;

/// What the application should do in response to input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Press(Button),
    Release(Button),
    TogglePause,
    Quit,
}

/// Turns key events into button presses and releases.
#[derive(Debug, Clone)]
pub struct InputHandler {
    tracker: HoldTracker,
}

impl InputHandler {
    #[must_use]
    pub fn new(detection: ReleaseDetection) -> Self {
        Self {
            tracker: HoldTracker::new(detection),
        }
    }

    /// How key releases are detected.
    #[must_use]
    pub fn release_detection(&self) -> ReleaseDetection {
        self.tracker.detection()
    }

    /// Handles one terminal event received at `now`, appending resulting actions to `actions`.
    pub fn handle_event(&mut self, event: &Event, now: Instant, actions: &mut Vec<Action>) {
        match event {
            Event::Key(key) => {
                let Some(command) = keymap::command_for(key) else {
                    return;
                };
                match (command, key.kind) {
                    (Command::Button(button), KeyEventKind::Press | KeyEventKind::Repeat) => {
                        if self.tracker.press(button, now) {
                            actions.push(Action::Press(button));
                        }
                    }
                    (Command::Button(button), KeyEventKind::Release) => {
                        if self.tracker.release(button) {
                            actions.push(Action::Release(button));
                        }
                    }
                    (Command::Quit, KeyEventKind::Press) => actions.push(Action::Quit),
                    (Command::TogglePause, KeyEventKind::Press) => {
                        actions.push(Action::TogglePause);
                    }
                    _ => {}
                }
            }
            // Release events never arrive for keys let go while unfocused.
            Event::FocusLost => self.release_all(actions),
            _ => {}
        }
    }

    /// Releases buttons whose hold time ran out by `now`.
    pub fn expire(&mut self, now: Instant, actions: &mut Vec<Action>) {
        actions.extend(self.tracker.expire(now).map(Action::Release));
    }

    /// Releases every held button.
    pub fn release_all(&mut self, actions: &mut Vec<Action>) {
        actions.extend(self.tracker.release_all().map(Action::Release));
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyEventState, KeyModifiers};

    use super::*;

    fn key(code: KeyCode, kind: KeyEventKind) -> Event {
        Event::Key(KeyEvent {
            code,
            modifiers: KeyModifiers::NONE,
            kind,
            state: KeyEventState::NONE,
        })
    }

    fn handle(handler: &mut InputHandler, event: &Event, now: Instant) -> Vec<Action> {
        let mut actions = Vec::new();
        handler.handle_event(event, now, &mut actions);
        actions
    }

    #[test]
    fn press_and_release_events() {
        let mut handler = InputHandler::new(ReleaseDetection::Events);
        let now = Instant::now();

        let press = key(KeyCode::Char('z'), KeyEventKind::Press);
        let repeat = key(KeyCode::Char('z'), KeyEventKind::Repeat);
        let release = key(KeyCode::Char('z'), KeyEventKind::Release);
        assert_eq!(
            handle(&mut handler, &press, now),
            [Action::Press(Button::A)]
        );
        assert_eq!(handle(&mut handler, &repeat, now), []);
        assert_eq!(
            handle(&mut handler, &release, now),
            [Action::Release(Button::A)]
        );
    }

    #[test]
    fn fallback_releases_after_timeout() {
        let timeouts = HoldTimeouts {
            initial: Duration::from_millis(500),
            repeat: Duration::from_millis(150),
        };
        let mut handler = InputHandler::new(ReleaseDetection::Timeout(timeouts));
        let start = Instant::now();

        let press = key(KeyCode::Up, KeyEventKind::Press);
        assert_eq!(
            handle(&mut handler, &press, start),
            [Action::Press(Button::Up)]
        );

        let mut actions = Vec::new();
        handler.expire(start + Duration::from_millis(499), &mut actions);
        assert_eq!(actions, []);
        handler.expire(start + Duration::from_millis(500), &mut actions);
        assert_eq!(actions, [Action::Release(Button::Up)]);
    }

    #[test]
    fn quit_only_on_press() {
        let mut handler = InputHandler::new(ReleaseDetection::Events);
        let now = Instant::now();
        let release = key(KeyCode::Char('q'), KeyEventKind::Release);
        assert_eq!(handle(&mut handler, &release, now), []);
        let press = key(KeyCode::Char('q'), KeyEventKind::Press);
        assert_eq!(handle(&mut handler, &press, now), [Action::Quit]);
    }

    #[test]
    fn focus_loss_releases_everything() {
        let mut handler = InputHandler::new(ReleaseDetection::Events);
        let now = Instant::now();
        handle(&mut handler, &key(KeyCode::Left, KeyEventKind::Press), now);
        handle(&mut handler, &key(KeyCode::Enter, KeyEventKind::Press), now);

        let mut released = handle(&mut handler, &Event::FocusLost, now);
        released.sort_by_key(|action| format!("{action:?}"));
        assert_eq!(
            released,
            [
                Action::Release(Button::Left),
                Action::Release(Button::Start)
            ]
        );
    }

    #[test]
    fn ignores_unmapped_keys() {
        let mut handler = InputHandler::new(ReleaseDetection::Events);
        let event = key(KeyCode::Char('m'), KeyEventKind::Press);
        assert_eq!(handle(&mut handler, &event, Instant::now()), []);
    }
}
