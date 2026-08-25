use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Style};
use ratatui::text::Line;
use ratatui::widgets::{Block, Borders, Clear, Paragraph};
use ratatui::Frame;

use crate::app::App;

/// Render the full Matterhorn-style layout.
pub fn render(frame: &mut Frame, app: &mut App) {
    let size = frame.area();

    // Main layout: header, body, status bar.
    let main_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1), // Header
            Constraint::Min(5),    // Body
            Constraint::Length(3), // Input
            Constraint::Length(1), // Status bar
        ])
        .split(size);

    // Body: sidebar + messages.
    let body_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Length(app_sidebar_width(app, size)),
            Constraint::Min(20),
        ])
        .split(main_chunks[1]);

    // Store layout areas for mouse hit-testing.
    app.area_sidebar = body_chunks[0];
    app.area_messages = body_chunks[1];
    app.area_input = main_chunks[2];

    super::statusbar::render_header(frame, app, main_chunks[0]);
    super::sidebar::render(frame, app, body_chunks[0]);
    super::messages::render(frame, app, body_chunks[1]);
    super::input::render(frame, app, main_chunks[2]);
    super::statusbar::render_status(frame, app, main_chunks[3]);

    // Overlays.
    super::switcher::render(frame, app);
    super::reaction_picker::render(frame, app);
    super::presence_picker::render(frame, app);
    super::help::render(frame, app);
    super::debug::render(frame, app);
    super::setup::render(frame, app);
    super::auth::render(frame, app);
    super::shutdown::render(frame, app);
}

fn app_sidebar_width(_app: &App, area: Rect) -> u16 {
    // Use ~25% of width, min 20, max 40.
    let quarter = area.width / 4;
    quarter.clamp(20, 40)
}

/// Centre a fixed-size popup inside `area`, clamped to leave a small margin.
pub fn centered_popup(area: Rect, width: u16, height: u16) -> Rect {
    let height = height.min(area.height.saturating_sub(2));
    popup_rect(
        area,
        [
            Constraint::Min(0),
            Constraint::Length(height),
            Constraint::Min(0),
        ],
        width,
    )
}

/// A popup centred horizontally and pushed `top_percent` of the way down `area`.
pub fn popup_below(area: Rect, top_percent: u16, width: u16, height: u16) -> Rect {
    popup_rect(
        area,
        [
            Constraint::Percentage(top_percent),
            Constraint::Length(height),
            Constraint::Min(0),
        ],
        width,
    )
}

/// A centred `Rect` that is `percent_x`% wide and `percent_y`% tall.
pub fn centered_percent(area: Rect, percent_x: u16, percent_y: u16) -> Rect {
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(area);

    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(rows[1])[1]
}

/// Pick the middle row given by `vertical`, then centre `width` inside it.
fn popup_rect(area: Rect, vertical: [Constraint; 3], width: u16) -> Rect {
    let width = width.min(area.width.saturating_sub(4));

    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints(vertical)
        .split(area);

    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Min(0),
            Constraint::Length(width),
            Constraint::Min(0),
        ])
        .split(rows[1])[1]
}

/// Draw a bordered popup over `area`, clearing whatever is underneath it.
pub fn render_popup<'a>(
    frame: &mut Frame,
    area: Rect,
    title: impl Into<Line<'a>>,
    border: Color,
    body: Paragraph<'a>,
) {
    let block = Block::default()
        .title(title)
        .borders(Borders::ALL)
        .border_style(Style::default().fg(border));

    frame.render_widget(Clear, area);
    frame.render_widget(body.block(block), area);
}
