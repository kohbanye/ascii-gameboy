const ROM_SIZE: usize = 0x8000;
const ENTRY_POINT: usize = 0x100;
const PROGRAM_START: u16 = 0x150;
const TITLE: &[u8] = b"TESTROM";

const TILE_DATA: u16 = 0x8010;
const TILE_MAPS: u16 = 0x9800;
const TILE_MAPS_LEN: u16 = 0x800;
const JOYPAD: u8 = 0x00;
const SELECT_BUTTONS: u8 = 0x10;
const LCD_CONTROL: u8 = 0x40;
const BG_PALETTE: u8 = 0x47;
const NORMAL_PALETTE: u8 = 0xE4;
const INVERTED_PALETTE: u8 = 0x1B;

pub(crate) fn build_stripes_inverted_while_a_is_held() -> Vec<u8> {
    let mut asm = Assembler::new();

    asm.ld_hl(TILE_DATA).ld_b(16).ld_a(0xFF);
    let fill_black_tile = asm.here();
    asm.ld_hli_a().dec_b().jr_nz(fill_black_tile);

    let tile_pairs = TILE_MAPS_LEN / 2;
    let [outer_count, _] = (tile_pairs / 256).to_le_bytes();
    asm.ld_hl(TILE_MAPS).ld_e(outer_count);
    let outer = asm.here();
    asm.ld_b(0);
    let inner = asm.here();
    asm.ld_a(1)
        .ld_hli_a()
        .xor_a()
        .ld_hli_a()
        .dec_b()
        .jr_nz(inner);
    asm.dec_e().jr_nz(outer);

    let main_loop = asm.here();
    asm.ld_a(SELECT_BUTTONS)
        .ldh_to(JOYPAD)
        .ldh_from(JOYPAD)
        .bit0_a();
    let jump_if_pressed = asm.jr_z_forward();
    asm.ld_a(NORMAL_PALETTE);
    let jump_to_store = asm.jr_forward();
    asm.patch_forward(jump_if_pressed);
    asm.ld_a(INVERTED_PALETTE);
    asm.patch_forward(jump_to_store);
    asm.ldh_to(BG_PALETTE).jr(main_loop);

    rom_with(&asm.code)
}

pub(crate) fn build_lcd_off() -> Vec<u8> {
    let mut asm = Assembler::new();
    asm.xor_a().ldh_to(LCD_CONTROL);
    let spin = asm.here();
    asm.jr(spin);
    rom_with(&asm.code)
}

pub(crate) fn fix_header_checksum(rom: &mut [u8]) {
    rom[0x14D] = rom[0x134..0x14D]
        .iter()
        .fold(0u8, |acc, &byte| acc.wrapping_sub(byte).wrapping_sub(1));
}

fn rom_with(program: &[u8]) -> Vec<u8> {
    let mut rom = vec![0; ROM_SIZE];
    let [start_low, start_high] = PROGRAM_START.to_le_bytes();
    let nop_then_jp_program = [0x00, 0xC3, start_low, start_high];
    rom[ENTRY_POINT..ENTRY_POINT + 4].copy_from_slice(&nop_then_jp_program);
    rom[0x134..0x134 + TITLE.len()].copy_from_slice(TITLE);
    let start = usize::from(PROGRAM_START);
    rom[start..start + program.len()].copy_from_slice(program);
    fix_header_checksum(&mut rom);
    rom
}

struct Assembler {
    code: Vec<u8>,
}

#[derive(Clone, Copy)]
struct ForwardJump {
    operand_index: usize,
}

impl Assembler {
    fn new() -> Self {
        Self { code: Vec::new() }
    }

    fn here(&self) -> usize {
        self.code.len()
    }

    fn emit(&mut self, bytes: &[u8]) -> &mut Self {
        self.code.extend_from_slice(bytes);
        self
    }

    fn ld_a(&mut self, value: u8) -> &mut Self {
        self.emit(&[0x3E, value])
    }

    fn ld_b(&mut self, value: u8) -> &mut Self {
        self.emit(&[0x06, value])
    }

    fn ld_e(&mut self, value: u8) -> &mut Self {
        self.emit(&[0x1E, value])
    }

    fn ld_hl(&mut self, value: u16) -> &mut Self {
        let [low, high] = value.to_le_bytes();
        self.emit(&[0x21, low, high])
    }

    fn ld_hli_a(&mut self) -> &mut Self {
        self.emit(&[0x22])
    }

    fn ldh_to(&mut self, io_register: u8) -> &mut Self {
        self.emit(&[0xE0, io_register])
    }

    fn ldh_from(&mut self, io_register: u8) -> &mut Self {
        self.emit(&[0xF0, io_register])
    }

    fn xor_a(&mut self) -> &mut Self {
        self.emit(&[0xAF])
    }

    fn dec_b(&mut self) -> &mut Self {
        self.emit(&[0x05])
    }

    fn dec_e(&mut self) -> &mut Self {
        self.emit(&[0x1D])
    }

    fn bit0_a(&mut self) -> &mut Self {
        self.emit(&[0xCB, 0x47])
    }

    fn jr(&mut self, target: usize) -> &mut Self {
        self.relative_jump(0x18, target)
    }

    fn jr_nz(&mut self, target: usize) -> &mut Self {
        self.relative_jump(0x20, target)
    }

    fn jr_forward(&mut self) -> ForwardJump {
        self.unresolved_jump(0x18)
    }

    fn jr_z_forward(&mut self) -> ForwardJump {
        self.unresolved_jump(0x28)
    }

    fn patch_forward(&mut self, jump: ForwardJump) {
        self.code[jump.operand_index] = Self::offset(jump.operand_index + 1, self.here());
    }

    fn relative_jump(&mut self, opcode: u8, target: usize) -> &mut Self {
        let offset = Self::offset(self.here() + 2, target);
        self.emit(&[opcode, offset])
    }

    fn unresolved_jump(&mut self, opcode: u8) -> ForwardJump {
        self.emit(&[opcode, 0]);
        ForwardJump {
            operand_index: self.here() - 1,
        }
    }

    fn offset(next_instruction: usize, target: usize) -> u8 {
        let distance = i64::try_from(target).unwrap() - i64::try_from(next_instruction).unwrap();
        i8::try_from(distance).unwrap().to_le_bytes()[0]
    }
}
