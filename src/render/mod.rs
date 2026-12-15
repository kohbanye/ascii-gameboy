mod ascii;
mod blur;
mod glyph_coverage;
mod layout;
mod sampler;

pub use self::ascii::AsciiRenderer;
pub use self::layout::GridSize;
use self::sampler::Sampler;
use crate::frame::FrameView;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextGrid {
    size: GridSize,
    glyphs: Vec<char>,
}

impl TextGrid {
    pub fn size(&self) -> GridSize {
        self.size
    }

    pub fn rows(&self) -> impl Iterator<Item = &[char]> {
        let cols = self.size.cols;
        (0..self.size.rows).map(move |row| &self.glyphs[row * cols..(row + 1) * cols])
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CellShape {
    pub sub_cols: usize,
    pub sub_rows: usize,
}

impl CellShape {
    fn samples(self) -> usize {
        self.sub_cols * self.sub_rows
    }
}

pub trait Renderer {
    fn shape(&self) -> CellShape;
    fn glyph(&self, row_major_lumas: &[u8]) -> char;
}

pub struct Rasterizer {
    renderer: Box<dyn Renderer>,
    sampler: Sampler,
    cell_height_to_width: f64,
}

impl Rasterizer {
    pub fn new(renderer: Box<dyn Renderer>, cell_height_to_width: f64) -> Self {
        Self {
            renderer,
            sampler: Sampler::default(),
            cell_height_to_width,
        }
    }

    pub fn rasterize(&mut self, frame: &FrameView<'_>, area: GridSize) -> TextGrid {
        let size = layout::fit(
            frame.width(),
            frame.height(),
            area,
            self.cell_height_to_width,
        );
        let shape = self.renderer.shape();
        let pixels = self.sampler.sample(
            frame,
            size.cols * shape.sub_cols,
            size.rows * shape.sub_rows,
        );

        let mut cell_lumas = Vec::with_capacity(shape.samples());
        let mut glyphs = Vec::with_capacity(size.cols * size.rows);
        for row in 0..size.rows {
            for col in 0..size.cols {
                cell_lumas.clear();
                for sub_row in 0..shape.sub_rows {
                    let y = row * shape.sub_rows + sub_row;
                    let x = col * shape.sub_cols;
                    cell_lumas.extend_from_slice(&pixels.row(y)[x..x + shape.sub_cols]);
                }
                glyphs.push(self.renderer.glyph(&cell_lumas));
            }
        }
        TextGrid { size, glyphs }
    }
}

impl std::fmt::Debug for Rasterizer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Rasterizer")
            .field("shape", &self.renderer.shape())
            .field("cell_height_to_width", &self.cell_height_to_width)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::grey_rgba;

    struct CountDarkIn2x2;

    impl Renderer for CountDarkIn2x2 {
        fn shape(&self) -> CellShape {
            CellShape {
                sub_cols: 2,
                sub_rows: 2,
            }
        }

        fn glyph(&self, row_major_lumas: &[u8]) -> char {
            let dark = row_major_lumas.iter().filter(|&&luma| luma < 128).count();
            char::from_digit(u32::try_from(dark).unwrap(), 10).unwrap()
        }
    }

    fn lines(grid: &TextGrid) -> Vec<String> {
        grid.rows().map(|row| row.iter().collect()).collect()
    }

    #[test]
    fn each_cell_gets_its_own_pixels() {
        #[rustfmt::skip]
        let rgba = grey_rgba(&[
            255, 0, 255, 255,
            0,   0, 255, 255,
        ]);
        let frame = FrameView::new(4, 2, &rgba);
        let square_cells = 1.0;
        let mut rasterizer = Rasterizer::new(Box::new(CountDarkIn2x2), square_cells);

        let grid = rasterizer.rasterize(&frame, GridSize { cols: 2, rows: 1 });

        assert_eq!(lines(&grid), ["30"]);
    }

    #[test]
    fn empty_area_gives_empty_grid() {
        let rgba = grey_rgba(&[0; 4]);
        let frame = FrameView::new(2, 2, &rgba);
        let mut rasterizer = Rasterizer::new(Box::new(AsciiRenderer::new(false)), 2.0);
        let grid = rasterizer.rasterize(&frame, GridSize { cols: 0, rows: 0 });
        assert_eq!(grid.rows().count(), 0);
    }
}
