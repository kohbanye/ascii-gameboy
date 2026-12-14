//! Area-average downscaling of a frame into a brightness grid.
//!
//! Each output pixel is the mean brightness of the source area it covers,
//! weighted by how much of each source pixel falls inside. Compared with
//! picking the nearest pixel, thin lines fade instead of disappearing.

use crate::frame::FrameView;

/// A grid of brightness values (0 = black, 255 = white) in row-major order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LumaGrid {
    width: usize,
    height: usize,
    data: Vec<u8>,
}

impl LumaGrid {
    #[must_use]
    pub fn width(&self) -> usize {
        self.width
    }

    #[must_use]
    pub fn height(&self) -> usize {
        self.height
    }

    /// The pixels of row `y`.
    #[must_use]
    pub fn row(&self, y: usize) -> &[u8] {
        &self.data[y * self.width..(y + 1) * self.width]
    }
}

/// One source pixel contributing to an output pixel along a single axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Contribution {
    source: usize,
    weight: usize,
}

/// Contributions of the source pixels to each output pixel along one axis.
///
/// Output pixel `i` covers `[i * source, (i + 1) * source)` and source pixel
/// `s` covers `[s * target, (s + 1) * target)`, both in units of
/// `1 / (source * target)`; the overlap is the weight. Weights of one output
/// pixel always sum to `source`, so everything stays in exact integers.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct AxisWeights {
    source: usize,
    target: usize,
    per_target: Vec<Vec<Contribution>>,
}

impl AxisWeights {
    fn new(source: usize, target: usize) -> Self {
        let per_target = (0..target)
            .map(|i| {
                let start = i * source;
                let end = start + source;
                (start / target..end.div_ceil(target))
                    .filter_map(|s| {
                        let overlap = end.min((s + 1) * target) - start.max(s * target);
                        (overlap > 0).then_some(Contribution {
                            source: s,
                            weight: overlap,
                        })
                    })
                    .collect()
            })
            .collect();
        Self {
            source,
            target,
            per_target,
        }
    }

    fn matches(&self, source: usize, target: usize) -> bool {
        self.source == source && self.target == target
    }
}

/// Downscales frames, caching the weights between calls of the same size.
#[derive(Debug, Clone, Default)]
pub struct Sampler {
    columns: AxisWeights,
    rows: AxisWeights,
    luma: Vec<u8>,
}

impl Sampler {
    /// Resamples `frame` to `width` × `height` pixels.
    pub fn sample(&mut self, frame: &FrameView<'_>, width: usize, height: usize) -> LumaGrid {
        if !self.columns.matches(frame.width(), width) {
            self.columns = AxisWeights::new(frame.width(), width);
        }
        if !self.rows.matches(frame.height(), height) {
            self.rows = AxisWeights::new(frame.height(), height);
        }

        self.luma.clear();
        for y in 0..frame.height() {
            self.luma
                .extend((0..frame.width()).map(|x| frame.luma(x, y)));
        }

        let total_weight = frame.width() * frame.height();
        let mut data = Vec::with_capacity(width * height);
        for row in &self.rows.per_target {
            for column in &self.columns.per_target {
                let sum: usize = row
                    .iter()
                    .flat_map(|r| {
                        let line = &self.luma[r.source * frame.width()..];
                        column
                            .iter()
                            .map(move |c| usize::from(line[c.source]) * r.weight * c.weight)
                    })
                    .sum();
                let mean = (sum + total_weight / 2) / total_weight;
                data.push(u8::try_from(mean).unwrap_or(u8::MAX));
            }
        }

        LumaGrid {
            width,
            height,
            data,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Builds a grey-scale RGBA frame from brightness values.
    fn frame_buffer(width: usize, lumas: &[u8]) -> (usize, usize, Vec<u8>) {
        let rgba = lumas.iter().flat_map(|&l| [l, l, l, 255]).collect();
        (width, lumas.len() / width, rgba)
    }

    fn sample(width: usize, lumas: &[u8], out_width: usize, out_height: usize) -> LumaGrid {
        let (w, h, rgba) = frame_buffer(width, lumas);
        Sampler::default().sample(&FrameView::new(w, h, &rgba), out_width, out_height)
    }

    #[test]
    fn identity_keeps_pixels() {
        let lumas = [0, 50, 100, 150, 200, 250];
        let grid = sample(3, &lumas, 3, 2);
        assert_eq!(grid.row(0), [0, 50, 100]);
        assert_eq!(grid.row(1), [150, 200, 250]);
    }

    #[test]
    fn halving_averages_blocks() {
        let lumas = [0, 0, 255, 255, 0, 0, 255, 255];
        let grid = sample(4, &lumas, 2, 1);
        assert_eq!(grid.row(0), [0, 255]);
    }

    #[test]
    fn stripes_blend_to_grey() {
        // A one-pixel stripe pattern must not vanish when shrunk.
        let lumas = [0, 255, 0, 255, 0, 255];
        let grid = sample(6, &lumas, 2, 1);
        assert_eq!(grid.row(0), [85, 170]);
    }

    #[test]
    fn fractional_scale_weights_partial_pixels() {
        // Three pixels into two: each output takes 1.5 source pixels.
        let lumas = [0, 120, 240];
        let grid = sample(3, &lumas, 2, 1);
        assert_eq!(grid.row(0), [40, 200]);
    }

    #[test]
    fn upscaling_repeats_pixels() {
        let grid = sample(2, &[10, 20], 4, 1);
        assert_eq!(grid.row(0), [10, 10, 20, 20]);
    }

    #[test]
    fn weights_cover_every_source_pixel_once() {
        for (source, target) in [(160, 37), (144, 41), (5, 5), (3, 7)] {
            let axis = AxisWeights::new(source, target);
            let mut coverage = vec![0; source];
            for contribution in axis.per_target.iter().flatten() {
                coverage[contribution.source] += contribution.weight;
            }
            assert!(
                coverage.iter().all(|&c| c == target),
                "{source} -> {target}"
            );
        }
    }
}
