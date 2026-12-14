mod ascii;
mod glyph_coverage;
mod half_block;
mod layout;
mod sampler;

pub use self::ascii::AsciiRenderer;
pub use self::half_block::HalfBlockRenderer;
pub use self::layout::GridSize;
use self::sampler::Sampler;
use crate::frame::{FrameView, Rgb};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cell {
    pub symbol: char,
    pub fg: Option<Rgb>,
    pub bg: Option<Rgb>,
}

impl Cell {
    pub fn in_terminal_colors(symbol: char) -> Self {
        Self {
            symbol,
            fg: None,
            bg: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CellGrid {
    size: GridSize,
    cells: Vec<Cell>,
}

impl CellGrid {
    pub fn size(&self) -> GridSize {
        self.size
    }

    pub fn rows(&self) -> impl Iterator<Item = &[Cell]> {
        let cols = self.size.cols;
        (0..self.size.rows).map(move |row| &self.cells[row * cols..(row + 1) * cols])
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
    fn cell(&self, row_major_lumas: &[u8]) -> Cell;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, clap::ValueEnum)]
pub enum RendererKind {
    /// Grey half blocks, two pixels per cell (needs colour support).
    #[default]
    HalfBlock,
    /// ASCII characters chosen to match the shape of each 2x4 pixel block.
    Ascii,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct RenderOptions {
    pub invert: bool,
}

impl RendererKind {
    pub fn build(self, options: RenderOptions) -> Box<dyn Renderer> {
        match self {
            Self::HalfBlock => Box::new(HalfBlockRenderer::new(options.invert)),
            Self::Ascii => Box::new(AsciiRenderer::new(options.invert)),
        }
    }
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

    pub fn rasterize(&mut self, frame: &FrameView<'_>, area: GridSize) -> CellGrid {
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
        let mut cells = Vec::with_capacity(size.cols * size.rows);
        for row in 0..size.rows {
            for col in 0..size.cols {
                cell_lumas.clear();
                for sub_row in 0..shape.sub_rows {
                    let y = row * shape.sub_rows + sub_row;
                    let x = col * shape.sub_cols;
                    cell_lumas.extend_from_slice(&pixels.row(y)[x..x + shape.sub_cols]);
                }
                cells.push(self.renderer.cell(&cell_lumas));
            }
        }
        CellGrid { size, cells }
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

        fn cell(&self, row_major_lumas: &[u8]) -> Cell {
            let dark = row_major_lumas.iter().filter(|&&luma| luma < 128).count();
            Cell::in_terminal_colors(char::from_digit(u32::try_from(dark).unwrap(), 10).unwrap())
        }
    }

    fn symbols(grid: &CellGrid) -> Vec<String> {
        grid.rows()
            .map(|row| row.iter().map(|cell| cell.symbol).collect())
            .collect()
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

        assert_eq!(symbols(&grid), ["30"]);
    }

    #[test]
    fn empty_area_gives_empty_grid() {
        let rgba = grey_rgba(&[0; 4]);
        let frame = FrameView::new(2, 2, &rgba);
        let mut rasterizer =
            Rasterizer::new(RendererKind::Ascii.build(RenderOptions::default()), 2.0);
        let grid = rasterizer.rasterize(&frame, GridSize { cols: 0, rows: 0 });
        assert_eq!(grid.rows().count(), 0);
    }
}
