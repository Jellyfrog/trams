use ratatui::layout::{Constraint, Direction, Layout, Rect};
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
