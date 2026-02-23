use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;

use crate::app::{App, AppMode};

/// Render the top header bar.
pub fn render_header(frame: &mut Frame, app: &App, area: Rect) {
    let user_info = app
        .user
        .as_ref()
        .and_then(|u| u.user_principal_name.clone())
        .unwrap_or_else(|| "Not logged in".into());

    let status_indicator = if app.connected {
        Span::styled("Connected", Style::default().fg(Color::Green))
    } else {
        Span::styled("Disconnected", Style::default().fg(Color::Red))
    };

    let header = Line::from(vec![
        Span::styled(
            " Lag ",
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!("- {user_info}"),
            Style::default().fg(Color::Gray),
        ),
        Span::raw("  "),
        status_indicator,
    ]);

    let paragraph = Paragraph::new(header).style(
        Style::default()
            .bg(Color::DarkGray)
            .fg(Color::White),
    );

    frame.render_widget(paragraph, area);
}

/// Render the bottom status bar.
pub fn render_status(frame: &mut Frame, app: &App, area: Rect) {
    let mode_text = match app.mode {
        AppMode::Normal => "NORMAL",
        AppMode::Input => "INSERT",
        AppMode::ChannelSwitcher => "SWITCH",
        AppMode::MessageSelect => "SELECT",
    };

    let mode_color = match app.mode {
        AppMode::Normal => Color::Blue,
        AppMode::Input => Color::Green,
        AppMode::ChannelSwitcher => Color::Yellow,
        AppMode::MessageSelect => Color::Magenta,
    };

    let status_msg = app
        .status_message
        .as_deref()
        .unwrap_or("Ctrl-q: quit | Tab: switch focus | i: input | Ctrl-g: switcher");

    let status = Line::from(vec![
        Span::styled(
            format!(" {mode_text} "),
            Style::default()
                .bg(mode_color)
                .fg(Color::Black)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw(" "),
        Span::styled(status_msg, Style::default().fg(Color::DarkGray)),
    ]);

    let paragraph = Paragraph::new(status).style(
        Style::default()
            .bg(Color::Black)
            .fg(Color::White),
    );

    frame.render_widget(paragraph, area);
}
