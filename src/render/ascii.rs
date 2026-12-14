use super::glyph_coverage::GLYPH_COVERAGE;
use super::{Cell, CellShape, Renderer};

const CELL_SHAPE: CellShape = CellShape {
    sub_cols: 2,
    sub_rows: 4,
};
const SOLID_PIXEL_INK_PERCENT: i32 = 65;
const STRAY_INK_PENALTY: i32 = 4;
const CANDIDATE_GLYPHS: &str = " .,:;'\"`^-_=+~*<>/\\|()[]{}!#%@&$";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AsciiRenderer {
    invert: bool,
}

impl AsciiRenderer {
    pub fn new(invert: bool) -> Self {
        Self { invert }
    }

    fn wanted_ink(self, luma: u8) -> i32 {
        let ink = if self.invert { luma } else { u8::MAX - luma };
        i32::from(ink) * SOLID_PIXEL_INK_PERCENT / 100
    }

    fn mismatch(glyph_ink: u8, wanted_ink: i32) -> i32 {
        let difference = i32::from(glyph_ink) - wanted_ink;
        let stray_ink = difference > 0;
        let weight = if stray_ink { STRAY_INK_PENALTY } else { 1 };
        weight * difference.pow(2)
    }

    fn closest_glyph(self, row_major_lumas: &[u8]) -> char {
        let wanted: Vec<i32> = row_major_lumas
            .iter()
            .map(|&luma| self.wanted_ink(luma))
            .collect();
        GLYPH_COVERAGE
            .iter()
            .filter(|(glyph, _)| CANDIDATE_GLYPHS.contains(*glyph))
            .min_by_key(|(_, coverage)| {
                coverage
                    .iter()
                    .zip(&wanted)
                    .map(|(&glyph_ink, &wanted_ink)| Self::mismatch(glyph_ink, wanted_ink))
                    .sum::<i32>()
            })
            .map_or(' ', |&(glyph, _)| glyph)
    }
}

impl Renderer for AsciiRenderer {
    fn shape(&self) -> CellShape {
        CELL_SHAPE
    }

    fn cell(&self, row_major_lumas: &[u8]) -> Cell {
        Cell::in_terminal_colors(self.closest_glyph(row_major_lumas))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WHITE: u8 = 255;
    const BLACK: u8 = 0;
    const SAMPLES: usize = 8;

    fn glyph_for(lumas: [u8; SAMPLES]) -> char {
        AsciiRenderer::new(false).cell(&lumas).symbol
    }

    #[test]
    fn blank_cell_is_space() {
        assert_eq!(glyph_for([WHITE; SAMPLES]), ' ');
    }

    #[test]
    fn bottom_edge_is_underscore() {
        #[rustfmt::skip]
        let lumas = [
            WHITE, WHITE,
            WHITE, WHITE,
            WHITE, WHITE,
            BLACK, BLACK,
        ];
        assert_eq!(glyph_for(lumas), '_');
    }

    #[test]
    fn middle_band_is_a_horizontal_stroke() {
        #[rustfmt::skip]
        let lumas = [
            WHITE, WHITE,
            WHITE, WHITE,
            BLACK, BLACK,
            WHITE, WHITE,
        ];
        assert!(
            ['-', '='].contains(&glyph_for(lumas)),
            "{}",
            glyph_for(lumas)
        );
    }

    #[test]
    fn right_column_picks_a_glyph_inked_on_the_right() {
        #[rustfmt::skip]
        let lumas = [
            WHITE, BLACK,
            WHITE, BLACK,
            WHITE, BLACK,
            WHITE, BLACK,
        ];
        let glyph = glyph_for(lumas);
        let (_, coverage) = GLYPH_COVERAGE.iter().find(|(g, _)| *g == glyph).unwrap();
        let left: u32 = coverage.iter().step_by(2).map(|&ink| u32::from(ink)).sum();
        let right: u32 = coverage
            .iter()
            .skip(1)
            .step_by(2)
            .map(|&ink| u32::from(ink))
            .sum();
        assert!(right > left, "{glyph} is not inked on the right");
    }

    #[test]
    fn solid_black_is_dense() {
        assert!(['@', '#', '&', '%', '$'].contains(&glyph_for([BLACK; SAMPLES])));
    }

    #[test]
    fn invert_turns_black_into_blank() {
        let renderer = AsciiRenderer::new(true);
        assert_eq!(renderer.cell(&[BLACK; SAMPLES]).symbol, ' ');
    }
}
