pub const SCREEN_WIDTH: usize = 160;
pub const SCREEN_HEIGHT: usize = 144;

const BYTES_PER_PIXEL: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub fn grey(luma: u8) -> Self {
        Self {
            r: luma,
            g: luma,
            b: luma,
        }
    }

    pub fn luma(self) -> u8 {
        const BT601_WEIGHTS: [u32; 3] = [299, 587, 114];
        const WEIGHT_SUM: u32 = 1000;
        let weighted: u32 = [self.r, self.g, self.b]
            .into_iter()
            .zip(BT601_WEIGHTS)
            .map(|(channel, weight)| u32::from(channel) * weight)
            .sum();
        u8::try_from((weighted + WEIGHT_SUM / 2) / WEIGHT_SUM).unwrap_or(u8::MAX)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct FrameView<'a> {
    width: usize,
    height: usize,
    rgba: &'a [u8],
}

impl<'a> FrameView<'a> {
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

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn height(&self) -> usize {
        self.height
    }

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

    pub fn luma(&self, x: usize, y: usize) -> u8 {
        self.rgb(x, y).luma()
    }
}

#[cfg(test)]
pub fn grey_rgba(lumas: &[u8]) -> Vec<u8> {
    lumas
        .iter()
        .flat_map(|&luma| [luma, luma, luma, u8::MAX])
        .collect()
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
        let red_channel_holds_index = [0, 0, 0, 255, 1, 0, 0, 255, 2, 0, 0, 255, 3, 0, 0, 255];
        let frame = FrameView::new(2, 2, &red_channel_holds_index);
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
