use ratatui::style::Color;

use crate::frame::Rgb;

const XTERM_CUBE_START: u8 = 16;
const XTERM_CUBE_LEVELS: [u8; 6] = [0, 95, 135, 175, 215, 255];
const XTERM_GREY_RAMP_START: u8 = 232;
const XTERM_GREY_RAMP_LEN: u8 = 24;
const XTERM_GREY_RAMP_FIRST_LEVEL: u8 = 8;
const XTERM_GREY_RAMP_STEP: u8 = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorDepth {
    TrueColor,
    Indexed256,
}

impl ColorDepth {
    pub fn detect() -> Self {
        Self::from_colorterm(std::env::var("COLORTERM").ok().as_deref())
    }

    fn from_colorterm(colorterm: Option<&str>) -> Self {
        match colorterm {
            Some("truecolor" | "24bit") => Self::TrueColor,
            _ => Self::Indexed256,
        }
    }

    pub fn encode(self, rgb: Rgb) -> Color {
        match self {
            Self::TrueColor => Color::Rgb(rgb.r, rgb.g, rgb.b),
            Self::Indexed256 => Color::Indexed(nearest_xterm_index(rgb)),
        }
    }
}

fn nearest_xterm_index(rgb: Rgb) -> u8 {
    let candidates = [nearest_in_cube(rgb), nearest_in_grey_ramp(rgb)];
    let (index, _) = candidates
        .into_iter()
        .min_by_key(|&(_, candidate)| squared_distance(rgb, candidate))
        .unwrap_or(candidates[0]);
    index
}

fn nearest_in_cube(rgb: Rgb) -> (u8, Rgb) {
    let nearest_level = |channel: u8| {
        let (index, level) = (0u8..)
            .zip(XTERM_CUBE_LEVELS)
            .min_by_key(|&(_, level)| channel.abs_diff(level))
            .unwrap_or((0, 0));
        (index, level)
    };
    let (r_index, r) = nearest_level(rgb.r);
    let (g_index, g) = nearest_level(rgb.g);
    let (b_index, b) = nearest_level(rgb.b);
    let index = XTERM_CUBE_START + 36 * r_index + 6 * g_index + b_index;
    (index, Rgb { r, g, b })
}

fn nearest_in_grey_ramp(rgb: Rgb) -> (u8, Rgb) {
    let luma = rgb.luma();
    let step = luma.saturating_sub(XTERM_GREY_RAMP_FIRST_LEVEL) + XTERM_GREY_RAMP_STEP / 2;
    let ramp_index = (step / XTERM_GREY_RAMP_STEP).min(XTERM_GREY_RAMP_LEN - 1);
    let level = XTERM_GREY_RAMP_FIRST_LEVEL + ramp_index * XTERM_GREY_RAMP_STEP;
    (XTERM_GREY_RAMP_START + ramp_index, Rgb::grey(level))
}

fn squared_distance(a: Rgb, b: Rgb) -> u32 {
    [(a.r, b.r), (a.g, b.g), (a.b, b.b)]
        .into_iter()
        .map(|(x, y)| u32::from(x.abs_diff(y)).pow(2))
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_true_color_from_colorterm() {
        assert_eq!(
            ColorDepth::from_colorterm(Some("truecolor")),
            ColorDepth::TrueColor
        );
        assert_eq!(
            ColorDepth::from_colorterm(Some("24bit")),
            ColorDepth::TrueColor
        );
        assert_eq!(ColorDepth::from_colorterm(None), ColorDepth::Indexed256);
    }

    #[test]
    fn true_color_keeps_the_exact_colour() {
        let rgb = Rgb { r: 1, g: 2, b: 3 };
        assert_eq!(ColorDepth::TrueColor.encode(rgb), Color::Rgb(1, 2, 3));
    }

    #[test]
    fn indexed_maps_black_and_white_to_cube_corners() {
        assert_eq!(
            ColorDepth::Indexed256.encode(Rgb::grey(0)),
            Color::Indexed(16)
        );
        assert_eq!(
            ColorDepth::Indexed256.encode(Rgb::grey(255)),
            Color::Indexed(231)
        );
    }

    #[test]
    fn indexed_uses_the_grey_ramp_for_mid_greys() {
        assert_eq!(
            ColorDepth::Indexed256.encode(Rgb::grey(128)),
            Color::Indexed(244)
        );
        assert_eq!(
            ColorDepth::Indexed256.encode(Rgb::grey(192)),
            Color::Indexed(250)
        );
    }

    #[test]
    fn indexed_keeps_game_boy_shades_distinct() {
        let shades: Vec<Color> = [255, 192, 96, 0]
            .map(|luma| ColorDepth::Indexed256.encode(Rgb::grey(luma)))
            .to_vec();
        for (i, shade) in shades.iter().enumerate() {
            assert!(!shades[i + 1..].contains(shade), "{shades:?}");
        }
    }
}
