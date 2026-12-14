//! A tiny Game Boy program generated in code, so tests need no third-party ROM.
//!
//! The program fills the background with 8-pixel wide black and white
//! vertical stripes, starting with black at the left edge. While the A button
//! is held, it inverts the background palette, turning the stripes around.

const ROM_SIZE: usize = 0x8000;
const ENTRY_POINT: usize = 0x100;
const PROGRAM_START: usize = 0x150;
const TITLE: &[u8] = b"TESTROM";

/// Machine code placed at `PROGRAM_START`; see the comments for each instruction.
#[rustfmt::skip]
const PROGRAM: &[u8] = &[
    // Tile 1 = solid black: write 0xFF to its 16 bytes at 0x8010.
    0x21, 0x10, 0x80, // 0x150  LD HL, 0x8010
    0x06, 0x10,       // 0x153  LD B, 16
    0x3E, 0xFF,       // 0x155  LD A, 0xFF
    0x22,             // 0x157  fill: LD (HL+), A
    0x05,             // 0x158  DEC B
    0x20, 0xFC,       // 0x159  JR NZ, fill
    // Both tile maps (0x9800-0x9FFF) = alternating tiles 1 and 0.
    0x21, 0x00, 0x98, // 0x15B  LD HL, 0x9800
    0x1E, 0x04,       // 0x15E  LD E, 4
    0x06, 0x00,       // 0x160  outer: LD B, 0 (256 iterations)
    0x3E, 0x01,       // 0x162  inner: LD A, 1
    0x22,             // 0x164  LD (HL+), A
    0xAF,             // 0x165  XOR A
    0x22,             // 0x166  LD (HL+), A
    0x05,             // 0x167  DEC B
    0x20, 0xF8,       // 0x168  JR NZ, inner
    0x1D,             // 0x16A  DEC E
    0x20, 0xF3,       // 0x16B  JR NZ, outer
    // Main loop: select the button row and read the A button (bit 0, 0 = pressed).
    0x3E, 0x10,       // 0x16D  main: LD A, 0x10
    0xE0, 0x00,       // 0x16F  LDH (0xFF00), A
    0xF0, 0x00,       // 0x171  LDH A, (0xFF00)
    0xCB, 0x47,       // 0x173  BIT 0, A
    0x28, 0x04,       // 0x175  JR Z, pressed
    0x3E, 0xE4,       // 0x177  LD A, 0xE4 (normal palette)
    0x18, 0x02,       // 0x179  JR store
    0x3E, 0x1B,       // 0x17B  pressed: LD A, 0x1B (inverted palette)
    0xE0, 0x47,       // 0x17D  store: LDH (0xFF47), A
    0x18, 0xEC,       // 0x17F  JR main
];

/// A program that switches the LCD off and then spins forever.
#[rustfmt::skip]
const LCD_OFF_PROGRAM: &[u8] = &[
    0xAF,             // 0x150  XOR A
    0xE0, 0x40,       // 0x151  LDH (0xFF40), A
    0x18, 0xFE,       // 0x153  spin: JR spin
];

/// Builds the stripe test ROM with a valid header (no cartridge controller, 32 KiB).
pub(crate) fn build() -> Vec<u8> {
    with_program(PROGRAM)
}

/// Builds a ROM that keeps the LCD switched off.
pub(crate) fn build_lcd_off() -> Vec<u8> {
    with_program(LCD_OFF_PROGRAM)
}

fn with_program(program: &[u8]) -> Vec<u8> {
    let mut rom = vec![0; ROM_SIZE];
    // NOP; JP 0x0150
    rom[ENTRY_POINT..ENTRY_POINT + 4].copy_from_slice(&[0x00, 0xC3, 0x50, 0x01]);
    rom[0x134..0x134 + TITLE.len()].copy_from_slice(TITLE);
    rom[PROGRAM_START..PROGRAM_START + program.len()].copy_from_slice(program);
    fix_header_checksum(&mut rom);
    rom
}

/// Recomputes the header checksum at 0x14D after the header was modified.
pub(crate) fn fix_header_checksum(rom: &mut [u8]) {
    rom[0x14D] = rom[0x134..0x14D]
        .iter()
        .fold(0u8, |acc, &byte| acc.wrapping_sub(byte).wrapping_sub(1));
}
