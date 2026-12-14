use ratatui::Frame;
use ratatui::buffer::Buffer;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Widget;

use crate::color_depth::ColorDepth;
use crate::frame::FrameView;
use crate::input::ReleaseDetection;
use crate::render::{CellGrid, GridSize, Rasterizer};

const KEY_HELP: &str =
    "move: arrows/WASD  A: Z/K  B: X/J  Start: Enter  Select: C  pause: P  quit: Q";

#[derive(Debug, Clone)]
pub struct Status<'a> {
    pub title: &'a str,
    pub fps: f64,
    pub paused: bool,
    pub release_detection: ReleaseDetection,
}

pub fn draw(
    frame: &mut Frame<'_>,
    rasterizer: &mut Rasterizer,
    color_depth: ColorDepth,
    screen: &FrameView<'_>,
    status: &Status<'_>,
) {
    let [screen_area, status_area] =
        Layout::vertical([Constraint::Fill(1), Constraint::Length(1)]).areas(frame.area());

    let grid = rasterizer.rasterize(screen, grid_size(screen_area));
    frame.render_widget(
        ScreenWidget {
            grid: &grid,
            color_depth,
        },
        screen_area,
    );
    frame.render_widget(status_line(status), status_area);
}

fn grid_size(area: Rect) -> GridSize {
    GridSize {
        cols: usize::from(area.width),
        rows: usize::from(area.height),
    }
}

fn status_line(status: &Status<'_>) -> Line<'static> {
    let emphasis = Style::default().add_modifier(Modifier::REVERSED);
    let state = if status.paused {
        Span::styled(" PAUSED ", emphasis.fg(Color::Yellow))
    } else {
        Span::styled(format!(" {:5.1} fps ", status.fps), emphasis)
    };
    let releases = match status.release_detection {
        ReleaseDetection::Events => "key release: reported",
        ReleaseDetection::Timeout(_) => "key release: estimated",
    };
    Line::from(vec![
        state,
        Span::raw(format!(" {}  |  {releases}  |  {KEY_HELP}", status.title)),
    ])
}

struct ScreenWidget<'a> {
    grid: &'a CellGrid,
    color_depth: ColorDepth,
}

impl Widget for ScreenWidget<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let size = self.grid.size();
        let (Ok(width), Ok(height)) = (u16::try_from(size.cols), u16::try_from(size.rows)) else {
            return;
        };
        let origin_x = area.x + area.width.saturating_sub(width) / 2;
        let origin_y = area.y + area.height.saturating_sub(height) / 2;

        for (y, row) in (origin_y..).zip(self.grid.rows()) {
            for (x, cell) in (origin_x..).zip(row) {
                let target = &mut buf[(x, y)];
                target.set_char(cell.symbol);
                if let Some(fg) = cell.fg {
                    target.set_fg(self.color_depth.encode(fg));
                }
                if let Some(bg) = cell.bg {
                    target.set_bg(self.color_depth.encode(bg));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    use super::*;
    use crate::frame::grey_rgba;
    use crate::render::{RenderOptions, RendererKind};

    fn render_to_lines(width: u16, height: u16, lumas_4x2: &[u8]) -> Vec<String> {
        let rgba = grey_rgba(lumas_4x2);
        let screen = FrameView::new(4, 2, &rgba);
        let mut rasterizer =
            Rasterizer::new(RendererKind::Ascii.build(RenderOptions::default()), 1.0);
        let status = Status {
            title: "TEST",
            fps: 59.7,
            paused: false,
            release_detection: ReleaseDetection::Events,
        };

        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal
            .draw(|frame| {
                draw(
                    frame,
                    &mut rasterizer,
                    ColorDepth::TrueColor,
                    &screen,
                    &status,
                );
            })
            .unwrap();
        let buffer = terminal.backend().buffer();
        (0..height)
            .map(|y| (0..width).map(|x| buffer[(x, y)].symbol()).collect())
            .collect()
    }

    #[test]
    fn centres_the_screen_above_the_status_line() {
        #[rustfmt::skip]
        let black_left_half = [
            0, 0, 255, 255,
            0, 0, 255, 255,
        ];
        let lines = render_to_lines(8, 3, &black_left_half);
        assert_eq!(lines[0], "  @@    ");
        assert_eq!(lines[1], "  @@    ");
        assert!(lines[2].contains("59.7"), "{:?}", lines[2]);
    }

    #[test]
    fn status_line_survives_a_one_line_terminal() {
        let lines = render_to_lines(40, 1, &[0; 8]);
        assert!(lines[0].contains("fps"), "{:?}", lines[0]);
    }
}
