use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;

use crate::app::App;

pub fn render(frame: &mut Frame, app: &App) {
    let (title, message) = if app.shutting_down {
        ("Shutting down", "Unregistering subscriptions...")
    } else if let Some(ref status) = app.startup_status {
        ("Starting up", status.as_str())
    } else {
        return;
    };

    let area = frame.area();

    let popup_area = super::layout::centered_popup(area, 44, 6);

    let lines = vec![
        Line::from(""),
        Line::from(vec![Span::styled(
            format!("  {message}"),
            Style::default().fg(Color::Yellow),
        )]),
    ];

    super::layout::render_popup(
        frame,
        popup_area,
        format!(" {title} "),
        Color::Yellow,
        Paragraph::new(lines),
    );
}
