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

pub type Tui = Terminal<CrosstermBackend<BufWriter<Stdout>>>;

// REPORT_EVENT_TYPES alone still sends Enter, Tab and Backspace as legacy bytes
// without release events, which would leave Start and Select stuck.
const KEYBOARD_FLAGS: KeyboardEnhancementFlags =
    KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES
        .union(KeyboardEnhancementFlags::REPORT_EVENT_TYPES)
        .union(KeyboardEnhancementFlags::REPORT_ALL_KEYS_AS_ESCAPE_CODES);

static KEYBOARD_ENHANCED: AtomicBool = AtomicBool::new(false);
static PANIC_HOOK: Once = Once::new();

pub struct TerminalSession {
    terminal: Tui,
    reports_key_releases: bool,
}

impl TerminalSession {
    pub fn start() -> io::Result<Self> {
        install_panic_hook();
        let mut session = Self {
            terminal: Terminal::new(CrosstermBackend::new(BufWriter::new(io::stdout())))?,
            reports_key_releases: false,
        };
        session.enter_full_screen()?;
        Ok(session)
    }

    fn enter_full_screen(&mut self) -> io::Result<()> {
        enable_raw_mode()?;
        let out = self.terminal.backend_mut();
        execute!(out, EnterAlternateScreen, Hide, EnableFocusChange)?;
        if supports_keyboard_enhancement().unwrap_or(false) {
            execute!(out, PushKeyboardEnhancementFlags(KEYBOARD_FLAGS))?;
            KEYBOARD_ENHANCED.store(true, Ordering::SeqCst);
            self.reports_key_releases = true;
        }
        self.terminal.clear()
    }

    pub fn reports_key_releases(&self) -> bool {
        self.reports_key_releases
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

fn restore() {
    let mut out = io::stdout();
    if KEYBOARD_ENHANCED.swap(false, Ordering::SeqCst) {
        let _ = execute!(out, PopKeyboardEnhancementFlags);
    }
    let _ = execute!(out, DisableFocusChange, Show, LeaveAlternateScreen);
    let _ = disable_raw_mode();
}

fn install_panic_hook() {
    PANIC_HOOK.call_once(|| {
        let previous = panic::take_hook();
        panic::set_hook(Box::new(move |info| {
            restore();
            previous(info);
        }));
    });
}
