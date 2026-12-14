//! The default key bindings.
//!
//! | Game Boy | Keys                    |
//! |----------|-------------------------|
//! | D-pad    | arrow keys, `W A S D`   |
//! | A        | `Z`, `K`                |
//! | B        | `X`, `J`                |
//! | Start    | `Enter`                 |
//! | Select   | `C`, `Backspace`        |
//! | Pause    | `P`                     |
//! | Quit     | `Q`, `Esc`, `Ctrl+C`    |

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::emulator::Button;

/// What a key is bound to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Command {
    Button(Button),
    TogglePause,
    Quit,
}

/// Looks up the command bound to `key`, if any.
pub(super) fn command_for(key: &KeyEvent) -> Option<Command> {
    if key.modifiers.contains(KeyModifiers::CONTROL) {
        return matches!(key.code, KeyCode::Char('c' | 'C')).then_some(Command::Quit);
    }

    let command = match key.code {
        KeyCode::Up => Command::Button(Button::Up),
        KeyCode::Down => Command::Button(Button::Down),
        KeyCode::Left => Command::Button(Button::Left),
        KeyCode::Right => Command::Button(Button::Right),
        KeyCode::Enter => Command::Button(Button::Start),
        KeyCode::Backspace => Command::Button(Button::Select),
        KeyCode::Esc => Command::Quit,
        KeyCode::Char(c) => match c.to_ascii_lowercase() {
            'w' => Command::Button(Button::Up),
            's' => Command::Button(Button::Down),
            'a' => Command::Button(Button::Left),
            'd' => Command::Button(Button::Right),
            'z' | 'k' => Command::Button(Button::A),
            'x' | 'j' => Command::Button(Button::B),
            'c' => Command::Button(Button::Select),
            'p' => Command::TogglePause,
            'q' => Command::Quit,
            _ => return None,
        },
        _ => return None,
    };
    Some(command)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lookup(code: KeyCode, modifiers: KeyModifiers) -> Option<Command> {
        command_for(&KeyEvent::new(code, modifiers))
    }

    #[test]
    fn every_button_is_reachable() {
        let bound: Vec<Button> = [
            KeyCode::Up,
            KeyCode::Down,
            KeyCode::Left,
            KeyCode::Right,
            KeyCode::Char('z'),
            KeyCode::Char('x'),
            KeyCode::Enter,
            KeyCode::Char('c'),
        ]
        .into_iter()
        .filter_map(|code| match lookup(code, KeyModifiers::NONE) {
            Some(Command::Button(button)) => Some(button),
            _ => None,
        })
        .collect();
        for button in Button::ALL {
            assert!(bound.contains(&button), "{button:?} has no key");
        }
    }

    #[test]
    fn letters_ignore_case() {
        assert_eq!(
            lookup(KeyCode::Char('Z'), KeyModifiers::SHIFT),
            Some(Command::Button(Button::A))
        );
    }

    #[test]
    fn ctrl_c_quits_but_other_ctrl_keys_do_nothing() {
        assert_eq!(
            lookup(KeyCode::Char('c'), KeyModifiers::CONTROL),
            Some(Command::Quit)
        );
        assert_eq!(lookup(KeyCode::Char('z'), KeyModifiers::CONTROL), None);
    }
}
