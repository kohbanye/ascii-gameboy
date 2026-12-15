# ascii-gameboy

Play Game Boy games in your terminal, drawn with text characters.

![Tobu Tobu Girl running in ascii-gameboy: the title screen and a stage](docs/screenshot.png)

<sub>Shown: [Tobu Tobu Girl](https://github.com/SimonLarsen/tobutobugirl) by Tangram Games, assets
licensed under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).</sub>

Emulation is provided by [raphamorim/gameboy](https://github.com/raphamorim/gameboy). This
project adds text rendering, keyboard input, real-time pacing and terminal handling on top of it.

## Features

- Runs Game Boy ROMs at the original speed (59.73 fps)
- ASCII rendering: flat areas get one character per Game Boy shade (` `, `.`, `+`, `#`) and
  edges get the character closest in shape (`|`, `/`, `_`, `(`, ...), scaled to fit the terminal
  while keeping the aspect ratio
- Keyboard control of the D-pad, A, B, Start and Select
- Battery-backed saves (`<rom>.gbsave` next to the ROM)
- Always restores the terminal on exit, on errors and on panics
- Output styles are pluggable, so others (such as Braille) can be added

## Install

Download the archive for your platform from
[Releases](https://github.com/kohbanye/ascii-gameboy/releases), extract it and put
`ascii-gameboy` on your `PATH`. Builds are provided for macOS (Apple Silicon and Intel) and Linux
(x86_64 and arm64).

Or build it from source with Rust 1.88 or newer:

```sh
cargo install --git https://github.com/kohbanye/ascii-gameboy
```

## Usage

```sh
ascii-gameboy path/to/game.gb
```

### Controls

| Game Boy | Keys                  |
| -------- | --------------------- |
| D-pad    | Arrow keys, `W A S D` |
| A        | `Z`, `K`              |
| B        | `X`, `J`              |
| Start    | `Enter`               |
| Select   | `C`, `Backspace`      |
| Pause    | `P`                   |
| Quit     | `Q`, `Esc`, `Ctrl+C`  |

### Options

| Option                   | Description                                                          |
| ------------------------ | -------------------------------------------------------------------- |
| `--invert`               | Swap light and dark                                                  |
| `--cell-aspect <RATIO>`  | Height of a terminal cell divided by its width (default `2.0`)       |
| `--no-save`              | Do not load or write the save file                                   |
| `--initial-hold-ms <MS>` | Hold time after the first key press when releases are estimated (default `500`) |
| `--repeat-hold-ms <MS>`  | Hold time after each auto-repeat when releases are estimated (default `150`)    |

If the picture looks squashed or stretched, adjust `--cell-aspect` for your font. A smaller font
size gives more cells and therefore a more detailed picture.

Characters are drawn in the terminal's own text colour: dark Game Boy pixels become dense characters
and the white background stays blank. `--invert` makes light pixels dense instead.

## Terminal support and key releases

Most terminals report when a key is pressed but not when it is released. ascii-gameboy handles
both cases, and the status line shows which one is active:

- **`key release: reported`**: terminals that support the
  [kitty keyboard protocol](https://sw.kovidgoyal.net/kitty/keyboard-protocol/) (for example
  kitty, foot, Ghostty, or WezTerm with `enable_kitty_keyboard = true`) report releases, so
  buttons follow the keys exactly.
- **`key release: estimated`**: on other terminals a button counts as held until key presses and
  auto-repeats stop arriving. A short tap therefore holds the button for about half a second.
  Most terminals only auto-repeat the last key pressed, so holding two keys at once (say, Right
  while tapping A) can release the first one. Tune the timing with `--initial-hold-ms` and
  `--repeat-hold-ms` to match your OS key repeat settings.

## Development

```sh
make fmt     # format with rustfmt
make lint    # clippy with warnings as errors
make test    # run the tests
make check   # everything CI runs
```

The tests do not need any ROM: they generate a tiny Game Boy program in code.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT) at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in
this project by you, as defined in the Apache-2.0 license, shall be dual licensed as above,
without any additional terms or conditions.
