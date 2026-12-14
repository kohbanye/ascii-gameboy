//! Turning emulator frames into a grid of text cells.
//!
//! Rendering runs in three stages:
//!
//! 1. [`layout`] decides how many character cells the picture occupies.
//! 2. [`sampler`] downscales the frame to the virtual pixels those cells hold.
//! 3. A [`Renderer`] turns each cell's virtual pixels into a character.
//!
//! Only the last stage differs between output styles, so a new style is
//! added by implementing [`Renderer`] and listing it in [`RendererKind`].

mod ascii;
pub mod layout;
pub mod sampler;

pub use self::ascii::AsciiRenderer;
pub use self::layout::GridSize;
use self::sampler::Sampler;
use crate::frame::{FrameView, Rgb};

/// One character cell of rendered output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cell {
    pub symbol: char,
    /// Foreground colour, or `None` for the terminal default.
    pub fg: Option<Rgb>,
    /// Background colour, or `None` for the terminal default.
    pub bg: Option<Rgb>,
}

impl Cell {
    /// A cell drawn in the terminal's default colours.
    #[must_use]
    pub fn plain(symbol: char) -> Self {
        Self {
            symbol,
            fg: None,
            bg: None,
        }
    }
}

/// A rectangular grid of cells in row-major order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CellGrid {
    size: GridSize,
    cells: Vec<Cell>,
}

impl CellGrid {
    #[must_use]
    pub fn size(&self) -> GridSize {
        self.size
    }

    /// Iterates over the rows from top to bottom.
    pub fn rows(&self) -> impl Iterator<Item = &[Cell]> {
        // `max(1)` keeps `chunks_exact` happy for an empty grid.
        self.cells.chunks_exact(self.size.cols.max(1))
    }
}

/// How many virtual pixels one character cell represents.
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

/// An output style: maps the virtual pixels of one cell to a character.
pub trait Renderer {
    /// The virtual pixel layout of one cell.
    fn shape(&self) -> CellShape;

    /// Builds a cell from `shape().sub_cols * shape().sub_rows` brightness
    /// samples (0 = black, 255 = white) in row-major order.
    fn cell(&self, samples: &[u8]) -> Cell;
}

/// The available output styles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, clap::ValueEnum)]
pub enum RendererKind {
    /// Density ramp of ASCII characters, one pixel per cell.
    #[default]
    Ascii,
}

/// Options shared by all output styles.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct RenderOptions {
    /// Swap light and dark.
    pub invert: bool,
}

impl RendererKind {
    /// Creates the renderer for this style.
    #[must_use]
    pub fn build(self, options: RenderOptions) -> Box<dyn Renderer> {
        match self {
            Self::Ascii => Box::new(AsciiRenderer::new(options.invert)),
        }
    }
}

/// Runs the whole pipeline from a frame to a [`CellGrid`] for a given area.
pub struct Rasterizer {
    renderer: Box<dyn Renderer>,
    sampler: Sampler,
    cell_aspect: f64,
}

impl Rasterizer {
    /// `cell_aspect` is the height of a terminal cell divided by its width.
    #[must_use]
    pub fn new(renderer: Box<dyn Renderer>, cell_aspect: f64) -> Self {
        Self {
            renderer,
            sampler: Sampler::default(),
            cell_aspect,
        }
    }

    /// Renders `frame` as large as possible within `area`, keeping its aspect ratio.
    pub fn rasterize(&mut self, frame: &FrameView<'_>, area: GridSize) -> CellGrid {
        let size = layout::fit(frame.width(), frame.height(), area, self.cell_aspect);
        let shape = self.renderer.shape();
        let pixels = self.sampler.sample(
            frame,
            size.cols * shape.sub_cols,
            size.rows * shape.sub_rows,
        );

        let mut samples = Vec::with_capacity(shape.samples());
        let mut cells = Vec::with_capacity(size.cols * size.rows);
        for row in 0..size.rows {
            for col in 0..size.cols {
                samples.clear();
                for sub_row in 0..shape.sub_rows {
                    let y = row * shape.sub_rows + sub_row;
                    let x = col * shape.sub_cols;
                    samples.extend_from_slice(&pixels.row(y)[x..x + shape.sub_cols]);
                }
                cells.push(self.renderer.cell(&samples));
            }
        }
        CellGrid { size, cells }
    }
}

impl std::fmt::Debug for Rasterizer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Rasterizer")
            .field("shape", &self.renderer.shape())
            .field("cell_aspect", &self.cell_aspect)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Renders each 2x2 cell as the digit count of its dark samples.
    struct CountDark;

    impl Renderer for CountDark {
        fn shape(&self) -> CellShape {
            CellShape {
                sub_cols: 2,
                sub_rows: 2,
            }
        }

        fn cell(&self, samples: &[u8]) -> Cell {
            let dark = samples.iter().filter(|&&luma| luma < 128).count();
            Cell::plain(char::from_digit(u32::try_from(dark).unwrap(), 10).unwrap())
        }
    }

    fn symbols(grid: &CellGrid) -> Vec<String> {
        grid.rows()
            .map(|row| row.iter().map(|cell| cell.symbol).collect())
            .collect()
    }

    #[test]
    fn passes_cell_samples_in_row_major_order() {
        // 4x2 frame whose left half is black and right half is white,
        // except for one white pixel in the top-left corner.
        let mut rgba = Vec::new();
        for y in 0..2 {
            for x in 0..4 {
                let value = if x >= 2 || (x == 0 && y == 0) { 255 } else { 0 };
                rgba.extend_from_slice(&[value, value, value, 255]);
            }
        }
        let frame = FrameView::new(4, 2, &rgba);

        // A 1.0 cell aspect makes the 4x2 frame fit exactly into 2x1 cells.
        let mut rasterizer = Rasterizer::new(Box::new(CountDark), 1.0);
        let grid = rasterizer.rasterize(&frame, GridSize { cols: 2, rows: 1 });

        assert_eq!(symbols(&grid), ["30"]);
    }

    #[test]
    fn empty_area_gives_empty_grid() {
        let rgba = [0; 4 * 4];
        let frame = FrameView::new(2, 2, &rgba);
        let mut rasterizer =
            Rasterizer::new(RendererKind::Ascii.build(RenderOptions::default()), 2.0);
        let grid = rasterizer.rasterize(&frame, GridSize { cols: 0, rows: 0 });
        assert_eq!(grid.rows().count(), 0);
    }
}
