# ascii-gameboy design

ascii-gameboy runs Game Boy ROMs in a terminal and draws the screen with text characters.
Emulation itself is delegated to [`raphamorim/gameboy`](https://github.com/raphamorim/gameboy)
(the `gameboy` 0.1.5 crate on crates.io). This repository only implements rendering, input,
the run loop and terminal management.

## 1. Requirements and where they live

| Requirement | Module |
| --- | --- |
| Run ROMs with `raphamorim/gameboy` | `emulator` (adapter over the external crate) |
| Show the screen as text in a terminal | `render` + `ui` |
| ASCII output in the first version | `render::ascii` (half blocks in `render::half_block` are the default for legibility) |
| Update the screen in real time | `app` (fixed-timestep main loop) |
| D-pad, A, B, Start and Select from the keyboard | `input` |
| Start with a ROM path | `cli` |
| Shrink the picture to fit the terminal | `render::layout` + `render::sampler` |
| Restore the terminal on exit | `terminal` (RAII guard + panic hook) |
| Allow other output styles later (blocks, Braille) | `render::Renderer` trait |
| Do not reimplement the emulator | `emulator` only delegates to the external crate |

## 2. Facts about the `gameboy` crate

Findings from reading the 0.1.5 sources that shape this design:

- **Public API**: `gameboy::gameboy::Gameboy` offers `new(rom: Vec<u8>, path: Option<PathBuf>)`,
  `frame()`, `image() -> &[u8]`, `keydown(KeypadKey)` and `keyup(KeypadKey)`. The image is
  160×144 RGBA (4 bytes per pixel).
- **Features**: the default features pull in glutin, gl, ratatui 0.29, image and more.
  `default-features = false` alone does not compile, but
  `default-features = false, features = ["ffi"]` removes the bundled frontends and builds only
  the dependency-free core (verified). The `ffi` feature only toggles the internal `screen`
  module and `RenderMode`; the C entry points (`load`, `frame`, ...) are exported either way.
- **Errors**: `Gameboy::new` calls `unwrap()` internally and panics on an invalid ROM. A ROM
  shorter than 0x150 bytes also panics while the header is read.
- **Cartridges and saves**: with `path = None` every ROM is treated as MBC3 without a save.
  With `Some(rom_path)` the controller matching the header is used, and battery-backed
  cartridges write `<rom>.gbsave` when dropped.
- **`frame()`**: runs the CPU until the GPU sets its `updated` flag, so it does not return while
  the LCD is off (confirmed with a test ROM). The adapter therefore drives the public
  `gameboy::cpu::core::Cpu` directly instead of the `Gameboy` wrapper (§4.1).
- **CGB**: the core always initialises with `new_cgb`, so the output may be colour RGB.

## 3. Architecture

```
                 ┌──────────────┐
  CLI args ───▶ │     cli      │  builds Config
                 └──────┬───────┘
                        ▼
┌──────────┐   ┌────────────────┐   ┌──────────────┐
│ terminal │◀──│      app       │──▶│   emulator   │── gameboy crate
│ (RAII)   │   │   main loop    │   │  (adapter)   │
└──────────┘   └──┬─────────┬───┘   └──────────────┘
                  │         │
          ┌───────▼──┐   ┌──▼───────────────────┐
          │  input   │   │ render ──▶ ui        │
          │ KeyEvent │   │ frame → cells → draw │
          │ → Action │   └──────────────────────┘
          └──────────┘
```

Dependencies point one way, from `app` to the other modules. `render` and `input` do not depend
on `emulator`. Only `emulator` may touch types from the external crate (`KeypadKey`, the RGBA
slice).

### Layout

```
src/
├── main.rs            # entry point: parse args, call app::run
├── cli.rs             # clap (derive) arguments and conversion to Config
├── app.rs             # main loop, timing, shutdown
├── emulator/
│   ├── mod.rs         # Emulator trait, Button, EmulatorError
│   ├── gameboy.rs     # adapter over the gameboy crate (GameboyCore)
│   └── rom.rs         # ROM loading and header validation
├── frame.rs           # FrameView, a read-only view of the screen buffer
├── render/
│   ├── mod.rs         # Renderer trait, RendererKind, Cell, CellGrid
│   ├── layout.rs      # terminal size → output cell count (keeps aspect ratio)
│   ├── sampler.rs     # area-average downscaling into a luminance grid
│   ├── ascii.rs       # AsciiRenderer
│   └── half_block.rs  # HalfBlockRenderer (default)
├── input/
│   ├── mod.rs         # Action, InputHandler
│   ├── keymap.rs      # KeyCode → Action table
│   └── hold.rs        # button hold state (hides whether releases are reported)
├── terminal.rs        # TerminalSession (raw mode, alternate screen, restore)
├── color_depth.rs     # true colour or xterm-256 encoding of cell colours
└── ui.rs              # ratatui widgets (screen + status line)
```

## 4. Modules

### 4.1 `emulator`: isolating the external crate

A trait sits in front of the crate so that API changes, or a switch to another core, stay inside
this module.

```rust
pub enum Button { Up, Down, Left, Right, A, B, Start, Select }

pub trait Emulator {
    /// Advances emulation by one frame (up to the next VBlank).
    fn step_frame(&mut self);
    /// Returns the most recent frame.
    fn frame(&self) -> FrameView<'_>;
    fn set_button(&mut self, button: Button, pressed: bool);
}
```

- `GameboyCore` implements `Emulator` and converts `Button` to `KeypadKey`. It owns the crate's
  public `Cpu` rather than the `Gameboy` wrapper. `step_frame` runs the CPU until the screen is
  redrawn or one frame's worth of cycles (70224) has passed, whichever comes first. With the LCD
  on this matches `Gameboy::frame`; with the LCD off it still returns on time, so input and
  quitting keep working.
- **ROM validation (`rom.rs`)**: to keep `Gameboy::new` from panicking, check the following up
  front and return an `EmulatorError` instead:
  - the ROM is at least 0x150 bytes long;
  - the header checksum (0x14D) matches;
  - the cartridge type (0x147) is a supported controller.
  - Construction is additionally wrapped in `std::panic::catch_unwind` to turn any remaining
    panic into an error.
- **Saves**: `Some(rom_path)` is passed by default, which selects the right controller and
  enables saves. `--no-save` passes `None`. Saves are written on drop, so the program never calls
  `std::process::exit`; it returns from `main` normally.

### 4.2 `frame`: the screen buffer

```rust
pub struct FrameView<'a> { width: usize, height: usize, rgba: &'a [u8] }
impl FrameView<'_> {
    pub fn rgb(&self, x: usize, y: usize) -> Rgb;
    pub fn luma(&self, x: usize, y: usize) -> u8; // ITU-R BT.601
}
```

The view borrows instead of copying. It exposes RGB rather than pre-computed luminance so colour
renderers can be added later.

### 4.3 `render`: the extension point for output styles

Output styles differ in only two ways: how many virtual pixels one character cell holds, and
which character represents them. Rendering is therefore split into three stages:

1. **layout**: from the drawable area (cols × rows) and the terminal cell aspect ratio (2.0 by
   default), compute the largest output that fits while keeping the Game Boy aspect ratio. The
   renderer's cell shape is not needed here: it changes the detail, not the size on screen.
2. **sampler**: downscale the frame to a `(cols × sub_cols) × (rows × sub_rows)` luminance grid.
   Each virtual pixel holds the area average of the matching source rectangle, which keeps thin
   lines visible better than nearest-neighbour sampling.
3. **renderer**: turn the virtual pixels of each cell into a `Cell` (a character plus optional
   foreground and background colours).

```rust
pub struct CellShape { pub sub_cols: usize, pub sub_rows: usize }

pub trait Renderer {
    fn shape(&self) -> CellShape;
    /// Builds a cell from `sub_cols * sub_rows` luminance samples in row-major order.
    fn cell(&self, samples: &[u8]) -> Cell;
}

pub enum RendererKind { HalfBlock, Ascii /* , Braille */ }
```

| Style | CellShape | Mapping |
| --- | --- | --- |
| HalfBlock (default) | 1×2 | `▀` with foreground/background greys for the two pixels |
| ASCII | 1×1 | luminance → density ramp `" .:-=+*#%@"` |
| Braille (future) | 2×4 | threshold to bits and OR them into U+2800 |

`Rasterizer` runs the three stages and caches the sampling weights between frames of the same
size. Adding a style takes one file implementing `Renderer` plus a `RendererKind` variant; layout and
sampling are shared. For ASCII the bright Game Boy background (white) should be blank, so the ramp
maps bright to space. `--invert` reverses it.

### 4.4 `ui`: drawing with ratatui

- Cell colours are encoded as 24-bit colour when `COLORTERM` is `truecolor` or `24bit`, and as
  the nearest xterm-256 colour otherwise, so half blocks also work on 256-colour terminals.
- Terminal output goes through **ratatui + crossterm**. It only writes cells that changed since
  the previous frame, which keeps output small at 60 fps, and makes resizing easy.
- `ScreenWidget` writes the `CellGrid` into the `Buffer`, centred in the drawable area. The last
  line is a status line with FPS, key help and the key-release detection mode.

### 4.5 `input`: keyboard input

**Default key bindings**

| Game Boy | Keys |
| --- | --- |
| D-pad | arrow keys / WASD |
| A | `Z` / `K` |
| B | `X` / `J` |
| Start | `Enter` |
| Select | `C` / `Backspace` |
| Quit | `Q` / `Esc` / `Ctrl+C` |
| Pause | `P` |

**The key-release problem**: most terminals report key presses but never key releases.
`hold.rs` handles two modes:

- **Enhanced mode**: when crossterm's `supports_keyboard_enhancement()` returns true (kitty,
  WezTerm, foot, Ghostty, ...), enable `REPORT_EVENT_TYPES` and use real press/release events.
  `REPORT_ALL_KEYS_AS_ESCAPE_CODES` is required too: without it Enter, Tab and Backspace are
  sent as legacy bytes with no release events, leaving Start and Select stuck.
- **Fallback mode**: on other terminals, every press or auto-repeat extends a deadline, and the
  button counts as released once the deadline passes. The OS waits 250–500 ms before the first
  auto-repeat, so the first deadline is long (500 ms by default) and later ones are short
  (150 ms by default).

In both modes `InputHandler` turns terminal events into `Action::Press(Button)`,
`Action::Release(Button)`, `Quit` and `TogglePause`, so `app` does not care which mode is active.
It receives events and the current time as arguments instead of reading the terminal, which keeps
it pure and testable. Terminal focus reporting is enabled as well: losing focus releases every
button, because release events never arrive for keys let go while another window has focus.

### 4.6 `terminal`: terminal state

`TerminalSession` is an RAII guard.

- **On creation**: enable raw mode → enter the alternate screen → hide the cursor → push keyboard
  enhancement flags (when supported).
- **On drop**: undo the steps in reverse order. A failing step does not stop the remaining ones,
  so as much state as possible is restored.
- **Panic hook**: restore the terminal, then call the previous hook, so the panic message is not
  lost in the alternate screen.
- **Signals**: in raw mode `Ctrl+C` arrives as a key event and is treated as `Quit`. SIGTERM is
  out of scope for the first version (§7).

### 4.7 `app`: the main loop

The loop runs on a single thread. The emulator does not need a `Mutex`, and the control flow is
easy to follow.

```
loop {
    read terminal events → input actions; break on Quit; apply Press/Release to the emulator
    run emulator.step_frame() until caught up (at most N frames when behind)
    terminal.draw(ui::view(emulator.frame(), renderer))
    wait for the next frame deadline (as the input poll timeout)
}
```

- The target speed matches the hardware, about 59.73 fps (4194304 Hz / 70224 cycles).
- When behind, at most 4 frames are emulated to catch up; anything beyond that is dropped. On
  slow terminals drawing is skipped and emulation speed takes priority.
- Waiting happens in `event::poll(timeout)`, so key input is handled immediately even while
  waiting.

## 5. CLI

```
ascii-gameboy <ROM> [OPTIONS]

  --renderer <STYLE>       output style: half-block (default) or ascii
  --invert                 swap light and dark
  --cell-aspect <FLOAT>    terminal cell height/width ratio (default 2.0)
  --no-save                do not read or write save files
  --initial-hold-ms <MS>   fallback mode: hold time after the first press (default 500)
  --repeat-hold-ms <MS>    fallback mode: hold time after each auto-repeat (default 150)
```

Arguments are parsed with `clap` (derive). `anyhow` carries errors to `main`, which prints them
with context. Library-like layers (`emulator`, `render`) define typed errors with `thiserror`.

## 6. Quality automation

| Area | Tool / configuration |
| --- | --- |
| Formatting | `rustfmt` (`rustfmt.toml`: edition 2024, `max_width = 100`) |
| Lints | `clippy` with `clippy::pedantic` as warnings and `unwrap_used` denied outside tests, set in `[lints]` in `Cargo.toml` |
| Toolchain | `rust-toolchain.toml` pins stable with rustfmt and clippy |
| Shortcuts | `make fmt`, `make lint`, `make test`, `make check` (fmt --check + clippy -D warnings + test) |
| CI | GitHub Actions runs the same checks |
| Editors | `.editorconfig` |

**Testing**: unit tests focus on pure logic that needs neither a terminal nor an emulator:

- `layout`: the aspect ratio is kept and the output fits for many terminal sizes;
- `sampler`: area averaging is correct (uniform and striped images);
- `ascii`, `half_block`: luminance extremes and inverted mapping;
- `color_depth`: colour detection and xterm-256 mapping;
- `hold`: press/release transitions with injected time;
- `rom`: short ROMs, bad checksums and unsupported controllers are rejected.

Because `Emulator` can be replaced with a fake, the loop logic in `app` is testable without a
terminal. Integration tests that run a ROM use a tiny ROM generated by the test code itself, so no
third-party ROM is needed.

## 7. Out of scope for the first version

- Sound (the crate does not implement it either)
- Colour (CGB) and Braille output (only the extension point exists)
- A configuration file for key bindings
- Restoring the terminal on SIGTERM/SIGHUP (add `signal-hook` and emit `Quit` if needed)
- Save states and fast-forward

## 8. Risks

| Risk | Mitigation |
| --- | --- |
| `frame()` does not return while the LCD is off, freezing input and drawing | Confirmed; resolved by driving the public `Cpu` with a per-frame cycle cap (§4.1). Covered by a test with an LCD-off ROM. Worth proposing upstream |
| Panics inside the crate (unimplemented opcodes, HDMA, ...) | At start-up, `catch_unwind` turns them into errors. At run time the panic hook restores the terminal before exiting |
| Fallback mode feels sluggish (long presses start late, releases lag) | Show the current mode in the status line, list supported terminals in the README, and make it tunable with `--initial-hold-ms` / `--repeat-hold-ms` |
| Slow terminal output | Covered by ratatui's diffing and frame skipping |
| `Gameboy` is not `Send` outside Apple targets | Irrelevant with a single-threaded design |
