use std::ops::Range;

use crate::frame::FrameView;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LumaGrid {
    width: usize,
    data: Vec<u8>,
}

impl LumaGrid {
    pub fn row(&self, y: usize) -> &[u8] {
        &self.data[y * self.width..(y + 1) * self.width]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Contribution {
    source_pixel: usize,
    overlap: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct AxisWeights {
    source_len: usize,
    target_len: usize,
    per_target_pixel: Vec<Vec<Contribution>>,
}

impl AxisWeights {
    fn new(source_len: usize, target_len: usize) -> Self {
        let common_unit_span =
            |pixel: usize, pixel_len: usize| pixel * pixel_len..(pixel + 1) * pixel_len;

        let per_target_pixel = (0..target_len)
            .map(|target_pixel| {
                let target_span = common_unit_span(target_pixel, source_len);
                let first_source = target_span.start / target_len;
                let end_source = target_span.end.div_ceil(target_len);
                (first_source..end_source)
                    .map(|source_pixel| Contribution {
                        source_pixel,
                        overlap: overlap(&target_span, &common_unit_span(source_pixel, target_len)),
                    })
                    .filter(|contribution| contribution.overlap > 0)
                    .collect()
            })
            .collect();

        Self {
            source_len,
            target_len,
            per_target_pixel,
        }
    }

    fn total_overlap_per_target_pixel(&self) -> usize {
        self.source_len
    }

    fn matches(&self, source_len: usize, target_len: usize) -> bool {
        self.source_len == source_len && self.target_len == target_len
    }
}

fn overlap(a: &Range<usize>, b: &Range<usize>) -> usize {
    a.end.min(b.end).saturating_sub(a.start.max(b.start))
}

#[derive(Debug, Clone, Default)]
pub struct Sampler {
    columns: AxisWeights,
    rows: AxisWeights,
    frame_lumas: Vec<u8>,
}

impl Sampler {
    pub fn sample(&mut self, frame: &FrameView<'_>, width: usize, height: usize) -> LumaGrid {
        if !self.columns.matches(frame.width(), width) {
            self.columns = AxisWeights::new(frame.width(), width);
        }
        if !self.rows.matches(frame.height(), height) {
            self.rows = AxisWeights::new(frame.height(), height);
        }

        self.frame_lumas.clear();
        for y in 0..frame.height() {
            self.frame_lumas
                .extend((0..frame.width()).map(|x| frame.luma(x, y)));
        }

        let total_overlap = self.columns.total_overlap_per_target_pixel()
            * self.rows.total_overlap_per_target_pixel();
        let mut data = Vec::with_capacity(width * height);
        for row_sources in &self.rows.per_target_pixel {
            for column_sources in &self.columns.per_target_pixel {
                let weighted_sum: usize = row_sources
                    .iter()
                    .flat_map(|row| {
                        let source_row = &self.frame_lumas[row.source_pixel * frame.width()..];
                        column_sources.iter().map(move |column| {
                            usize::from(source_row[column.source_pixel])
                                * row.overlap
                                * column.overlap
                        })
                    })
                    .sum();
                let mean = (weighted_sum + total_overlap / 2) / total_overlap;
                data.push(u8::try_from(mean).unwrap_or(u8::MAX));
            }
        }

        LumaGrid { width, data }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::grey_rgba;

    fn sample(width: usize, lumas: &[u8], out_width: usize, out_height: usize) -> LumaGrid {
        let rgba = grey_rgba(lumas);
        let frame = FrameView::new(width, lumas.len() / width, &rgba);
        Sampler::default().sample(&frame, out_width, out_height)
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
    fn thin_stripes_blend_to_grey_instead_of_vanishing() {
        let lumas = [0, 255, 0, 255, 0, 255];
        let grid = sample(6, &lumas, 2, 1);
        assert_eq!(grid.row(0), [85, 170]);
    }

    #[test]
    fn three_pixels_into_two_split_the_middle_one() {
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
        for (source_len, target_len) in [(160, 37), (144, 41), (5, 5), (3, 7)] {
            let axis = AxisWeights::new(source_len, target_len);
            let mut coverage = vec![0; source_len];
            for contribution in axis.per_target_pixel.iter().flatten() {
                coverage[contribution.source_pixel] += contribution.overlap;
            }
            assert!(
                coverage.iter().all(|&c| c == target_len),
                "{source_len} -> {target_len}"
            );
        }
    }
}
