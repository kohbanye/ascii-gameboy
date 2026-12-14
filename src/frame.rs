//! Read-only access to an emulator's screen buffer.

/// Width of the Game Boy screen in pixels.
pub const SCREEN_WIDTH: usize = 160;
/// Height of the Game Boy screen in pixels.
pub const SCREEN_HEIGHT: usize = 144;

const BYTES_PER_PIXEL: usize = 4;

/// An RGB colour with 8 bits per channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    /// Perceived brightness using the ITU-R BT.601 weights.
    #[must_use]
    pub fn luma(self) -> u8 {
        let weighted = 299 * u32::from(self.r) + 587 * u32::from(self.g) + 114 * u32::from(self.b);
        // The weights sum to 1000, so the rounded quotient always fits in a u8.
        u8::try_from((weighted + 500) / 1000).unwrap_or(u8::MAX)
    }
}

/// A borrowed view of an RGBA frame buffer laid out in row-major order.
#[derive(Debug, Clone, Copy)]
pub struct FrameView<'a> {
    width: usize,
    height: usize,
    rgba: &'a [u8],
}

impl<'a> FrameView<'a> {
    /// Wraps an RGBA buffer of `width * height` pixels.
    ///
    /// # Panics
    ///
    /// Panics if `rgba` does not hold exactly `width * height` pixels.
    #[must_use]
    pub fn new(width: usize, height: usize, rgba: &'a [u8]) -> Self {
        assert_eq!(
            rgba.len(),
            width * height * BYTES_PER_PIXEL,
            "frame buffer size does not match {width}x{height}"
        );
        Self {
            width,
            height,
            rgba,
        }
    }

    #[must_use]
    pub fn width(&self) -> usize {
        self.width
    }

    #[must_use]
    pub fn height(&self) -> usize {
        self.height
    }

    /// Colour of the pixel at (`x`, `y`).
    ///
    /// # Panics
    ///
    /// Panics if the coordinates are outside the frame.
    #[must_use]
    pub fn rgb(&self, x: usize, y: usize) -> Rgb {
        assert!(
            x < self.width && y < self.height,
            "pixel ({x}, {y}) is out of bounds"
        );
        let offset = (y * self.width + x) * BYTES_PER_PIXEL;
        Rgb {
            r: self.rgba[offset],
            g: self.rgba[offset + 1],
            b: self.rgba[offset + 2],
        }
    }

    /// Brightness of the pixel at (`x`, `y`), from 0 (black) to 255 (white).
    ///
    /// # Panics
    ///
    /// Panics if the coordinates are outside the frame.
    #[must_use]
    pub fn luma(&self, x: usize, y: usize) -> u8 {
        self.rgb(x, y).luma()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn luma_of_extremes() {
        assert_eq!(Rgb { r: 0, g: 0, b: 0 }.luma(), 0);
        assert_eq!(
            Rgb {
                r: 255,
                g: 255,
                b: 255
            }
            .luma(),
            255
        );
    }

    #[test]
    fn luma_weights_green_most() {
        let red = Rgb { r: 255, g: 0, b: 0 }.luma();
        let green = Rgb { r: 0, g: 255, b: 0 }.luma();
        let blue = Rgb { r: 0, g: 0, b: 255 }.luma();
        assert!(green > red && red > blue);
    }

    #[test]
    fn reads_pixels_in_row_major_order() {
        // 2x2 frame: each pixel's red channel holds its index.
        let rgba = [0, 0, 0, 255, 1, 0, 0, 255, 2, 0, 0, 255, 3, 0, 0, 255];
        let frame = FrameView::new(2, 2, &rgba);
        assert_eq!(frame.rgb(1, 0).r, 1);
        assert_eq!(frame.rgb(0, 1).r, 2);
        assert_eq!(frame.rgb(1, 1).r, 3);
    }

    #[test]
    #[should_panic(expected = "does not match")]
    fn rejects_mismatched_buffer() {
        let _ = FrameView::new(2, 2, &[0; 4]);
    }
}
