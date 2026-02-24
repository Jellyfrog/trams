use ratatui::layout::{Constraint, Direction, Layout};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph};
use ratatui::Frame;

use crate::app::{App, AppMode};

pub fn render(frame: &mut Frame, app: &App) {
    if app.mode != AppMode::Authenticating {
        return;
    }

    let area = frame.area();

    let width = 52u16.min(area.width.saturating_sub(4));
    let height = 16u16.min(area.height.saturating_sub(2));

    let vertical = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(0),
            Constraint::Length(height),
            Constraint::Min(0),
        ])
        .split(area);

    let horizontal = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Min(0),
            Constraint::Length(width),
            Constraint::Min(0),
        ])
        .split(vertical[1]);

    let popup_area = horizontal[1];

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

    let user_code = app
        .auth_user_code
        .as_deref()
        .unwrap_or("...");

    let mut lines = vec![
        Line::from(""),
        Line::from(Span::styled(
            "  Sign in to Microsoft Teams",
            header_style,
        )),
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

    let block = Block::default()
        .title(" Authentication ")
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Yellow));

    let paragraph = Paragraph::new(lines).block(block);

    frame.render_widget(Clear, popup_area);
    frame.render_widget(paragraph, popup_area);
}
