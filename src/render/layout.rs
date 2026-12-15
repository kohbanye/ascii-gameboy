#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GridSize {
    pub cols: usize,
    pub rows: usize,
}

impl GridSize {
    fn is_empty(self) -> bool {
        self.cols == 0 || self.rows == 0
    }
}

#[expect(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "terminal and frame sizes are small and positive"
)]
pub fn fit(
    frame_width: usize,
    frame_height: usize,
    area: GridSize,
    cell_height_to_width: f64,
) -> GridSize {
    if frame_width == 0 || frame_height == 0 || area.is_empty() {
        return GridSize::default();
    }

    let picture_rows_per_col = frame_height as f64 / (frame_width as f64 * cell_height_to_width);
    let rows_at_full_width = (area.cols as f64 * picture_rows_per_col).round() as usize;
    let size = if rows_at_full_width <= area.rows {
        GridSize {
            cols: area.cols,
            rows: rows_at_full_width,
        }
    } else {
        let cols_at_full_height = (area.rows as f64 / picture_rows_per_col).round() as usize;
        GridSize {
            cols: cols_at_full_height.min(area.cols),
            rows: area.rows,
        }
    };

    if size.is_empty() {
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
