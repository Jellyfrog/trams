use ratatui::layout::{Constraint, Direction, Layout};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph};
use ratatui::Frame;

use crate::app::{App, AppMode};

pub fn render(frame: &mut Frame, app: &App) {
    if app.mode != AppMode::Debug {
        return;
    }

    let area = frame.area();

    // Use most of the screen.
    let width = area.width.saturating_sub(8).max(40);
    let height = area.height.saturating_sub(4).max(10);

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
    let value_style = Style::default().fg(Color::White);
    let dim_style = Style::default().fg(Color::DarkGray);

    let mut lines: Vec<Line> = Vec::new();
    lines.push(Line::from(""));

    // Render the info lines with header/value styling.
    for line in &app.debug_lines {
        let style = if line.starts_with("  ") {
            value_style
        } else {
            header_style
        };
        lines.push(Line::from(Span::styled(format!(" {line}"), style)));
    }

    // Subscription section with interactive selection.
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        format!(" Subscriptions ({}):", app.debug_subs.len()),
        header_style,
    )));

    if app.debug_subs.is_empty() {
        lines.push(Line::from(Span::styled("   (none)", dim_style)));
    } else {
        for (i, (id, resource, expiry)) in app.debug_subs.iter().enumerate() {
            let expires_in = (*expiry - chrono::Utc::now()).num_minutes();
            let selected = i == app.debug_sub_index;
            let marker = if selected { ">" } else { " " };

            // Shorten the resource path for display.
            let short_resource = shorten_resource(resource);
            let short_id = id.get(..8).unwrap_or(id);

            let style = if selected {
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD)
            } else {
                value_style
            };

            lines.push(Line::from(Span::styled(
                format!("  {marker} {short_resource}  ({expires_in}m)  [{short_id}]"),
                style,
            )));
        }
    }

    // Footer with keybindings.
    lines.push(Line::from(""));
    lines.push(Line::from(vec![
        Span::styled("   Esc", Style::default().fg(Color::Yellow)),
        Span::styled(" close  ", dim_style),
        Span::styled("j/k", Style::default().fg(Color::Yellow)),
        Span::styled(" navigate  ", dim_style),
        Span::styled("d", Style::default().fg(Color::Yellow)),
        Span::styled(" unsubscribe", dim_style),
    ]));

    let block = Block::default()
        .title(" Debug (Ctrl+D) ")
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Yellow));

    let paragraph = Paragraph::new(lines).block(block);

    frame.render_widget(Clear, popup_area);
    frame.render_widget(paragraph, popup_area);
}

/// Shorten long Graph API resource paths for display.
fn shorten_resource(resource: &str) -> String {
    // e.g. /teams/abc-123/channels/def-456/messages -> /teams/../channels/../messages
    let parts: Vec<&str> = resource.split('/').collect();
    let mut result = Vec::new();
    let mut i = 0;
    while i < parts.len() {
        let part = parts[i];
        if (part == "teams" || part == "channels" || part == "chats") && i + 1 < parts.len() {
            let id = parts[i + 1];
            let short_id = id.get(..8).unwrap_or(id);
            result.push(format!("{part}/{short_id}.."));
            i += 2;
        } else {
            result.push(part.to_string());
            i += 1;
        }
    }
    result.join("/")
}
