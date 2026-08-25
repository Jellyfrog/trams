use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;

use chrono;

use crate::app::{App, AppMode};

/// Render the top header bar.
pub fn render_header(frame: &mut Frame, app: &App, area: Rect) {
    let user_info = match app.mode {
        AppMode::Setup => "Not configured".to_string(),
        AppMode::Authenticating => "Authenticating...".to_string(),
        _ => app
            .user
            .as_ref()
            .and_then(|u| u.user_principal_name.clone())
            .unwrap_or_else(|| "Not logged in".into()),
    };

    let status_indicator = if app.connected {
        if let Some(ref presence) = app.current_presence {
            let (color, label) =
                super::presence_picker::status_style(presence).unwrap_or((Color::Green, "Online"));
            Span::styled(label, Style::default().fg(color))
        } else {
            Span::styled("Connected", Style::default().fg(Color::Green))
        }
    } else {
        Span::styled("Disconnected", Style::default().fg(Color::Red))
    };

    let msg_count = Span::styled(
        format!(
            " | {} msgs | sent: {}",
            app.messages.len(),
            app.total_messages_sent
        ),
        Style::default().fg(Color::DarkGray),
    );

    let unread_count = if app.unread.is_empty() {
        Span::raw("")
    } else {
        Span::styled(
            format!(" | {} unread", app.unread.len()),
            Style::default().fg(Color::Yellow),
        )
    };

    let last_event = match app.last_event_time {
        Some(t) => {
            let ago = chrono::Utc::now().signed_duration_since(t);
            let text = if ago.num_seconds() < 60 {
                format!("{}s ago", ago.num_seconds())
            } else if ago.num_minutes() < 60 {
                format!("{}m ago", ago.num_minutes())
            } else {
                format!("{}h ago", ago.num_hours())
            };
            Span::styled(
                format!(" | last event: {text} ({} events)", app.event_count),
                Style::default().fg(Color::DarkGray),
            )
        }
        None => Span::raw(""),
    };

    let header = Line::from(vec![
        Span::styled(
            " Trams ",
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(format!("- {user_info}"), Style::default().fg(Color::Gray)),
        Span::raw("  "),
        status_indicator,
        msg_count,
        unread_count,
        last_event,
    ]);

    let paragraph =
        Paragraph::new(header).style(Style::default().bg(Color::DarkGray).fg(Color::White));

    frame.render_widget(paragraph, area);
}

/// Render the bottom status bar.
pub fn render_status(frame: &mut Frame, app: &App, area: Rect) {
    let (mode_text, mode_color) = match app.mode {
        AppMode::Setup => ("SETUP", Color::Red),
        AppMode::Authenticating => ("AUTH", Color::Yellow),
        AppMode::Normal => ("NORMAL", Color::Blue),
        AppMode::Input => ("INSERT", Color::Green),
        AppMode::ChannelSwitcher => ("SWITCH", Color::Yellow),
        AppMode::MessageSelect => ("SELECT", Color::Magenta),
        AppMode::ReactionPicker => ("REACT", Color::Yellow),
        AppMode::PresencePicker => ("STATUS", Color::Cyan),
        AppMode::Help => ("HELP", Color::Cyan),
        AppMode::Debug => ("DEBUG", Color::Yellow),
    };

    let default_hint = match app.mode {
        AppMode::Setup => "Press any key to exit and configure",
        AppMode::Authenticating => "Waiting for browser authorization... Esc: cancel",
        AppMode::MessageSelect => {
            "r: reply | e: edit | d: del | y: yank | o: url | E: emoji | c: collapse | Esc: exit"
        }
        AppMode::ReactionPicker => "\u{2190}/\u{2192}: choose | Enter: confirm | Esc: cancel",
        AppMode::PresencePicker => "\u{2191}/\u{2193}: choose | Enter: set | Esc: cancel",
        _ => "Ctrl+H: help | Ctrl+Q: quit | Tab: focus | i: input | Ctrl+S: select msg",
    };

    let status_msg = app.status_message.as_deref().unwrap_or(default_hint);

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

    let paragraph =
        Paragraph::new(status).style(Style::default().bg(Color::Black).fg(Color::White));

    frame.render_widget(paragraph, area);
}
