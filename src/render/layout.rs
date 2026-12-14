//! Fitting the picture into the terminal while keeping its aspect ratio.

/// A size measured in character cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GridSize {
    pub cols: usize,
    pub rows: usize,
}

/// Returns the largest grid that fits in `area` and shows a
/// `frame_width` × `frame_height` picture without distortion.
///
/// `cell_aspect` is the height of a terminal cell divided by its width
/// (about 2.0 for most fonts). The number of virtual pixels per cell does not
/// matter here: it changes the detail, not the size on screen.
#[must_use]
#[expect(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "terminal and frame sizes are small and positive"
)]
pub fn fit(frame_width: usize, frame_height: usize, area: GridSize, cell_aspect: f64) -> GridSize {
    if frame_width == 0 || frame_height == 0 || area.cols == 0 || area.rows == 0 {
        return GridSize::default();
    }

    // Picture height divided by width, measured in cells.
    let rows_per_col = frame_height as f64 / (frame_width as f64 * cell_aspect);

    let rows_at_full_width = (area.cols as f64 * rows_per_col).round() as usize;
    let size = if rows_at_full_width <= area.rows {
        GridSize {
            cols: area.cols,
            rows: rows_at_full_width,
        }
    } else {
        let cols = (area.rows as f64 / rows_per_col).round() as usize;
        GridSize {
            cols: cols.min(area.cols),
            rows: area.rows,
        }
    };

    if size.cols == 0 || size.rows == 0 {
        GridSize::default()
    } else {
        size
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GB_WIDTH: usize = 160;
    const GB_HEIGHT: usize = 144;

    fn fit_gb(cols: usize, rows: usize) -> GridSize {
        fit(GB_WIDTH, GB_HEIGHT, GridSize { cols, rows }, 2.0)
    }

    #[test]
    fn limited_by_height() {
        // 72 rows at aspect 2.0 hold the full 144 pixel lines across 160 columns.
        assert_eq!(
            fit_gb(300, 72),
            GridSize {
                cols: 160,
                rows: 72
            }
        );
        assert_eq!(fit_gb(200, 36), GridSize { cols: 80, rows: 36 });
    }

    #[test]
    fn limited_by_width() {
        assert_eq!(fit_gb(80, 100), GridSize { cols: 80, rows: 36 });
    }

    #[test]
    #[expect(clippy::cast_precision_loss, reason = "small test values")]
    fn always_fits_and_keeps_aspect_ratio() {
        let target = GB_HEIGHT as f64 / GB_WIDTH as f64 / 2.0;
        for cols in 1..=250 {
            for rows in 1..=80 {
                let size = fit_gb(cols, rows);
                assert!(
                    size.cols <= cols && size.rows <= rows,
                    "{size:?} overflows {cols}x{rows}"
                );
                if size.cols >= 20 && size.rows >= 10 {
                    let ratio = size.rows as f64 / size.cols as f64;
                    assert!((ratio / target - 1.0).abs() < 0.1, "{size:?} is distorted");
                }
            }
        }
    }

    #[test]
    fn empty_when_nothing_fits() {
        assert_eq!(fit_gb(0, 10), GridSize::default());
        assert_eq!(fit_gb(1, 1), GridSize::default());
    }
}
