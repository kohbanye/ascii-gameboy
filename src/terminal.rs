//! Setting up the terminal for full-screen drawing and restoring it afterwards.

use std::io::{self, BufWriter, Stdout, Write};
use std::panic;
use std::sync::Once;
use std::sync::atomic::{AtomicBool, Ordering};

use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
use ratatui::crossterm::cursor::{Hide, Show};
use ratatui::crossterm::event::{
    DisableFocusChange, EnableFocusChange, KeyboardEnhancementFlags, PopKeyboardEnhancementFlags,
    PushKeyboardEnhancementFlags,
};
use ratatui::crossterm::execute;
use ratatui::crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
    supports_keyboard_enhancement,
};

/// The ratatui terminal type used by the application.
pub type Tui = Terminal<CrosstermBackend<BufWriter<Stdout>>>;

/// Keyboard protocol features requested from terminals that support them.
///
/// `REPORT_EVENT_TYPES` alone is not enough: Enter, Tab and Backspace still
/// arrive as legacy bytes without release events, which would leave Start and
/// Select pressed forever. `REPORT_ALL_KEYS_AS_ESCAPE_CODES` makes every key
/// report its release.
const KEYBOARD_FLAGS: KeyboardEnhancementFlags =
    KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES
        .union(KeyboardEnhancementFlags::REPORT_EVENT_TYPES)
        .union(KeyboardEnhancementFlags::REPORT_ALL_KEYS_AS_ESCAPE_CODES);

/// Whether keyboard enhancement flags were pushed and must be popped on restore.
static KEYBOARD_ENHANCED: AtomicBool = AtomicBool::new(false);
static PANIC_HOOK: Once = Once::new();

/// Puts the terminal into full-screen mode for as long as it is alive.
///
/// Dropping the session, returning early with an error, or panicking all
/// restore the terminal to its previous state.
pub struct TerminalSession {
    terminal: Tui,
}

impl TerminalSession {
    /// Enters raw mode and the alternate screen, and enables release
    /// reporting where the terminal supports it.
    ///
    /// # Errors
    ///
    /// Returns an error if the terminal cannot be configured. Any step
    /// already applied is undone.
    pub fn start() -> io::Result<Self> {
        install_panic_hook();

        // Created first so that a failure in a later step still restores
        // whatever was changed before it.
        let mut session = Self {
            terminal: Terminal::new(CrosstermBackend::new(BufWriter::new(io::stdout())))?,
        };
        enable_raw_mode()?;
        let out = session.terminal.backend_mut();
        execute!(out, EnterAlternateScreen, Hide, EnableFocusChange)?;

        if supports_keyboard_enhancement().unwrap_or(false) {
            execute!(out, PushKeyboardEnhancementFlags(KEYBOARD_FLAGS))?;
            KEYBOARD_ENHANCED.store(true, Ordering::SeqCst);
        }
        session.terminal.clear()?;
        Ok(session)
    }

    /// Whether the terminal reports key releases.
    #[must_use]
    pub fn reports_key_releases(&self) -> bool {
        KEYBOARD_ENHANCED.load(Ordering::SeqCst)
    }

    pub fn terminal_mut(&mut self) -> &mut Tui {
        &mut self.terminal
    }
}

impl Drop for TerminalSession {
    fn drop(&mut self) {
        let _ = self.terminal.backend_mut().flush();
        restore();
    }
}

impl std::fmt::Debug for TerminalSession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TerminalSession")
            .field("reports_key_releases", &self.reports_key_releases())
            .finish_non_exhaustive()
    }
}

/// Undoes every change made by [`TerminalSession::start`].
///
/// Each step is attempted even if an earlier one fails, so that as much of
/// the terminal state as possible is recovered. Calling it twice is harmless.
fn restore() {
    let mut out = io::stdout();
    if KEYBOARD_ENHANCED.swap(false, Ordering::SeqCst) {
        let _ = execute!(out, PopKeyboardEnhancementFlags);
    }
    let _ = execute!(out, DisableFocusChange, Show, LeaveAlternateScreen);
    let _ = disable_raw_mode();
}

/// Restores the terminal before the panic message is printed, so that the
/// message is visible instead of being lost in the alternate screen.
fn install_panic_hook() {
    PANIC_HOOK.call_once(|| {
        let previous = panic::take_hook();
        panic::set_hook(Box::new(move |info| {
            restore();
            previous(info);
        }));
    });
}
