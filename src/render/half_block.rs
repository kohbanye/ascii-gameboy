use super::{Cell, CellShape, Renderer};
use crate::frame::Rgb;

const UPPER_HALF_BLOCK: char = '▀';

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct HalfBlockRenderer {
    invert: bool,
}

impl HalfBlockRenderer {
    pub fn new(invert: bool) -> Self {
        Self { invert }
    }

    fn color(self, luma: u8) -> Rgb {
        Rgb::grey(if self.invert { u8::MAX - luma } else { luma })
    }
}

impl Renderer for HalfBlockRenderer {
    fn shape(&self) -> CellShape {
        CellShape {
            sub_cols: 1,
            sub_rows: 2,
        }
    }

    fn cell(&self, row_major_lumas: &[u8]) -> Cell {
        let [top, bottom] = [row_major_lumas[0], row_major_lumas[1]];
        Cell {
            symbol: UPPER_HALF_BLOCK,
            fg: Some(self.color(top)),
            bg: Some(self.color(bottom)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn top_pixel_is_foreground_and_bottom_pixel_is_background() {
        let cell = HalfBlockRenderer::new(false).cell(&[0, 255]);
        assert_eq!(cell.symbol, UPPER_HALF_BLOCK);
        assert_eq!(cell.fg, Some(Rgb::grey(0)));
        assert_eq!(cell.bg, Some(Rgb::grey(255)));
    }

    #[test]
    fn invert_swaps_light_and_dark() {
        let cell = HalfBlockRenderer::new(true).cell(&[0, 96]);
        assert_eq!(cell.fg, Some(Rgb::grey(255)));
        assert_eq!(cell.bg, Some(Rgb::grey(159)));
    }
}
