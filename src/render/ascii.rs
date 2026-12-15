use super::blur::GaussianBlur;
use super::glyph_coverage::GLYPH_COVERAGE;
use super::{CellShape, Renderer};

const CELL_SHAPE: CellShape = CellShape {
    sub_cols: 4,
    sub_rows: 8,
};
const SAMPLES_PER_CELL: usize = 32;
const SHADE_GLYPHS: [(f32, char); 4] = [(0.0, ' '), (0.25, '.'), (0.62, '+'), (1.0, '#')];
const UNIFORM_CELL_MAX_INK_RANGE: f32 = 0.05;
const BLUR_SIGMA_IN_SAMPLES: f32 = 0.8;
const SOLID_PIXEL_INK: f32 = 0.65;
const STRAY_INK_PENALTY: f32 = 4.0;

type CellInk = [f32; SAMPLES_PER_CELL];

#[derive(Debug, Clone)]
pub struct AsciiRenderer {
    invert: bool,
    blur: GaussianBlur,
    blurred_glyphs: Vec<(char, Vec<f32>)>,
}

impl AsciiRenderer {
    pub fn new(invert: bool) -> Self {
        let blur = GaussianBlur::new(BLUR_SIGMA_IN_SAMPLES);
        let densest = GLYPH_COVERAGE
            .iter()
            .flat_map(|(_, coverage)| coverage)
            .copied()
            .max()
            .map_or(1.0, f32::from);
        let blurred_glyphs = GLYPH_COVERAGE
            .iter()
            .map(|(glyph, coverage)| {
                let relative: Vec<f32> = coverage.iter().map(|&c| f32::from(c) / densest).collect();
                (
                    *glyph,
                    blur.apply(&relative, CELL_SHAPE.sub_cols, CELL_SHAPE.sub_rows),
                )
            })
            .collect();
        Self {
            invert,
            blur,
            blurred_glyphs,
        }
    }

    fn cell_ink(&self, row_major_lumas: &[u8]) -> CellInk {
        let mut ink = [0.0; SAMPLES_PER_CELL];
        for (ink, &luma) in ink.iter_mut().zip(row_major_lumas) {
            let brightness = f32::from(luma) / f32::from(u8::MAX);
            *ink = if self.invert {
                brightness
            } else {
                1.0 - brightness
            };
        }
        ink
    }

    fn closest_glyph(&self, ink: &CellInk) -> char {
        let wanted: Vec<f32> = self
            .blur
            .apply(ink, CELL_SHAPE.sub_cols, CELL_SHAPE.sub_rows)
            .into_iter()
            .map(|ink| ink * SOLID_PIXEL_INK)
            .collect();
        self.blurred_glyphs
            .iter()
            .map(|(glyph, glyph_ink)| (*glyph, mismatch(glyph_ink, &wanted)))
            .min_by(|(_, a), (_, b)| a.total_cmp(b))
            .map_or(' ', |(glyph, _)| glyph)
    }
}

impl Renderer for AsciiRenderer {
    fn shape(&self) -> CellShape {
        CELL_SHAPE
    }

    fn glyph(&self, row_major_lumas: &[u8]) -> char {
        let ink = self.cell_ink(row_major_lumas);
        if is_uniform(&ink) {
            shade_glyph(mean(&ink))
        } else {
            self.closest_glyph(&ink)
        }
    }
}

fn is_uniform(ink: &CellInk) -> bool {
    let (min, max) = ink.iter().fold((f32::MAX, f32::MIN), |(min, max), &v| {
        (min.min(v), max.max(v))
    });
    max - min < UNIFORM_CELL_MAX_INK_RANGE
}

#[expect(
    clippy::cast_precision_loss,
    reason = "the cell has a few dozen samples"
)]
fn mean(ink: &CellInk) -> f32 {
    ink.iter().sum::<f32>() / SAMPLES_PER_CELL as f32
}

fn shade_glyph(ink: f32) -> char {
    SHADE_GLYPHS
        .iter()
        .min_by(|(a, _), (b, _)| (a - ink).abs().total_cmp(&(b - ink).abs()))
        .map_or(' ', |&(_, glyph)| glyph)
}

fn mismatch(glyph_ink: &[f32], wanted_ink: &[f32]) -> f32 {
    glyph_ink
        .iter()
        .zip(wanted_ink)
        .map(|(&glyph, &wanted)| {
            let difference = glyph - wanted;
            let weight = if difference > 0.0 {
                STRAY_INK_PENALTY
            } else {
                1.0
            };
            weight * difference * difference
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    const WHITE: u8 = 255;
    const LIGHT_GREY: u8 = 192;
    const DARK_GREY: u8 = 96;
    const BLACK: u8 = 0;

    fn glyph_for(rows_of_four: [[u8; 4]; 8]) -> char {
        AsciiRenderer::new(false).glyph(rows_of_four.as_flattened())
    }

    fn uniform(luma: u8) -> [[u8; 4]; 8] {
        [[luma; 4]; 8]
    }

    fn with_rows(background: u8, ink: u8, ink_rows: std::ops::Range<usize>) -> [[u8; 4]; 8] {
        let mut cell = uniform(background);
        for row in ink_rows {
            cell[row] = [ink; 4];
        }
        cell
    }

    #[test]
    fn game_boy_shades_fill_with_fixed_glyphs() {
        assert_eq!(glyph_for(uniform(WHITE)), ' ');
        assert_eq!(glyph_for(uniform(LIGHT_GREY)), '.');
        assert_eq!(glyph_for(uniform(DARK_GREY)), '+');
        assert_eq!(glyph_for(uniform(BLACK)), '#');
    }

    #[test]
    fn bottom_edge_is_underscore() {
        assert_eq!(glyph_for(with_rows(WHITE, BLACK, 7..8)), '_');
    }

    #[test]
    fn middle_band_is_a_dash() {
        assert_eq!(glyph_for(with_rows(WHITE, BLACK, 4..5)), '-');
    }

    #[test]
    fn centre_column_is_a_bar() {
        let mut cell = uniform(WHITE);
        for row in &mut cell {
            row[1] = BLACK;
            row[2] = BLACK;
        }
        assert_eq!(glyph_for(cell), '|');
    }

    #[test]
    fn invert_swaps_blank_and_solid() {
        let renderer = AsciiRenderer::new(true);
        assert_eq!(renderer.glyph(uniform(BLACK).as_flattened()), ' ');
        assert_eq!(renderer.glyph(uniform(WHITE).as_flattened()), '#');
    }
}
