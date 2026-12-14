use super::{Cell, CellShape, Renderer};

const LIGHT_TO_DARK: &[u8] = b" .:-=+*#%@";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AsciiRenderer {
    invert: bool,
}

impl AsciiRenderer {
    pub fn new(invert: bool) -> Self {
        Self { invert }
    }

    fn symbol(self, luma: u8) -> char {
        let darkness = if self.invert { luma } else { u8::MAX - luma };
        let darkest_index = LIGHT_TO_DARK.len() - 1;
        let max = usize::from(u8::MAX);
        let index = (usize::from(darkness) * darkest_index + max / 2) / max;
        char::from(LIGHT_TO_DARK[index])
    }
}

impl Renderer for AsciiRenderer {
    fn shape(&self) -> CellShape {
        CellShape {
            sub_cols: 1,
            sub_rows: 1,
        }
    }

    fn cell(&self, row_major_lumas: &[u8]) -> Cell {
        Cell::in_terminal_colors(self.symbol(row_major_lumas[0]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DMG_SHADES: [u8; 4] = [255, 192, 96, 0];

    #[test]
    fn maps_extremes_to_ramp_ends() {
        let renderer = AsciiRenderer::new(false);
        assert_eq!(renderer.cell(&[255]).symbol, ' ');
        assert_eq!(renderer.cell(&[0]).symbol, '@');
    }

    #[test]
    fn invert_swaps_the_ramp() {
        let renderer = AsciiRenderer::new(true);
        assert_eq!(renderer.cell(&[255]).symbol, '@');
        assert_eq!(renderer.cell(&[0]).symbol, ' ');
    }

    #[test]
    fn darker_never_gets_lighter_symbol() {
        let renderer = AsciiRenderer::new(false);
        let density = |luma: u8| {
            LIGHT_TO_DARK
                .iter()
                .position(|&c| char::from(c) == renderer.symbol(luma))
        };
        for luma in 1..=255u8 {
            assert!(density(luma) <= density(luma - 1));
        }
    }

    #[test]
    fn game_boy_shades_are_distinct() {
        let renderer = AsciiRenderer::new(false);
        let symbols: Vec<char> = DMG_SHADES.iter().map(|&l| renderer.symbol(l)).collect();
        for (i, a) in symbols.iter().enumerate() {
            assert!(!symbols[i + 1..].contains(a), "{symbols:?} has duplicates");
        }
    }
}
