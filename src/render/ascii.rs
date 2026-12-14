//! Plain ASCII output: one pixel per cell, drawn with a density ramp.

use super::{Cell, CellShape, Renderer};

/// Characters ordered from lightest to darkest.
const RAMP: &[u8] = b" .:-=+*#%@";

/// Draws each pixel as an ASCII character whose ink density matches its darkness.
///
/// The Game Boy background is usually white, so by default white maps to a
/// space and black to `@`, which suits terminals with a dark background too:
/// the picture reads as "ink" on the terminal background.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AsciiRenderer {
    invert: bool,
}

impl AsciiRenderer {
    /// With `invert`, black maps to a space and white to `@`.
    #[must_use]
    pub fn new(invert: bool) -> Self {
        Self { invert }
    }

    fn symbol(self, luma: u8) -> char {
        let darkness = if self.invert { luma } else { u8::MAX - luma };
        let steps = RAMP.len() - 1;
        let index =
            (usize::from(darkness) * steps + usize::from(u8::MAX) / 2) / usize::from(u8::MAX);
        char::from(RAMP[index])
    }
}

impl Renderer for AsciiRenderer {
    fn shape(&self) -> CellShape {
        CellShape {
            sub_cols: 1,
            sub_rows: 1,
        }
    }

    fn cell(&self, samples: &[u8]) -> Cell {
        Cell::plain(self.symbol(samples[0]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
            RAMP.iter()
                .position(|&c| char::from(c) == renderer.symbol(luma))
        };
        for luma in 1..=255u8 {
            assert!(density(luma) <= density(luma - 1));
        }
    }

    #[test]
    fn game_boy_shades_are_distinct() {
        // The four DMG shades as rendered by the core.
        let renderer = AsciiRenderer::new(false);
        let symbols: Vec<char> = [255, 192, 96, 0]
            .iter()
            .map(|&l| renderer.symbol(l))
            .collect();
        for (i, a) in symbols.iter().enumerate() {
            assert!(!symbols[i + 1..].contains(a), "{symbols:?} has duplicates");
        }
    }
}
