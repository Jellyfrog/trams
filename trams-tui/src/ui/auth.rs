use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;

use crate::app::{App, AppMode};

pub fn render(frame: &mut Frame, app: &App) {
    if app.mode != AppMode::Authenticating {
        return;
    }

    let area = frame.area();

    let popup_area = super::layout::centered_popup(area, 52, 16);

    let header_style = Style::default()
        .fg(Color::Cyan)
        .add_modifier(Modifier::BOLD);
    let text_style = Style::default().fg(Color::White);
    let url_style = Style::default()
        .fg(Color::Blue)
        .add_modifier(Modifier::UNDERLINED);
    let code_style = Style::default()
        .fg(Color::Yellow)
        .add_modifier(Modifier::BOLD);
    let dim_style = Style::default().fg(Color::DarkGray);
    let error_style = Style::default().fg(Color::Red);

    let uri = app
        .auth_verification_uri
        .as_deref()
        .unwrap_or("https://microsoft.com/devicelogin");

    let user_code = app.auth_user_code.as_deref().unwrap_or("...");

    let mut lines = vec![
        Line::from(""),
        Line::from(Span::styled("  Sign in to Microsoft Teams", header_style)),
        Line::from(""),
        Line::from(Span::styled("  Open this URL in your browser:", text_style)),
        Line::from(Span::styled(format!("  {uri}"), url_style)),
        Line::from(""),
        Line::from(Span::styled("  Enter this code:", text_style)),
        Line::from(Span::styled(format!("  {user_code}"), code_style)),
        Line::from(""),
    ];

    if let Some(ref err) = app.auth_error {
        lines.push(Line::from(Span::styled(
            format!("  Error: {err}"),
            error_style,
        )));
    } else {
        lines.push(Line::from(Span::styled(
            "  Waiting for authorization...",
            dim_style,
        )));
    }

    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        "  Esc or Ctrl+Q to cancel",
        dim_style,
    )));

    super::layout::render_popup(
        frame,
        popup_area,
        " Authentication ",
        Color::Yellow,
        Paragraph::new(lines),
    );
}
