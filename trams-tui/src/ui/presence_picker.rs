use ratatui::layout::{Constraint, Direction, Layout};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph};
use ratatui::Frame;

use crate::app::{App, AppMode, PRESENCE_TYPES};

pub fn render(frame: &mut Frame, app: &App) {
    if app.mode != AppMode::PresencePicker {
        return;
    }

    let area = frame.area();

    let width = 34u16.min(area.width.saturating_sub(4));
    let height = (PRESENCE_TYPES.len() as u16 + 4).min(area.height.saturating_sub(2));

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

    let mut lines: Vec<Line> = Vec::new();

    for (i, (label, availability, _activity)) in PRESENCE_TYPES.iter().enumerate() {
        let selected = i == app.presence_index;
        let marker = if selected { ">" } else { " " };

        let is_current = app
            .current_presence
            .as_deref()
            .is_some_and(|p| p == *availability);

        let color = status_color(availability);

        let mut style = if selected {
            Style::default()
                .fg(color)
                .add_modifier(Modifier::BOLD | Modifier::UNDERLINED)
        } else {
            Style::default().fg(color)
        };

        if is_current {
            style = style.add_modifier(Modifier::ITALIC);
        }

        let current_marker = if is_current { " *" } else { "" };
        lines.push(Line::from(Span::styled(
            format!("  {marker} {label}{current_marker}"),
            style,
        )));
    }

    lines.push(Line::from(Span::styled(
        "  Enter: set | Esc: cancel",
        Style::default().fg(Color::DarkGray),
    )));

    let block = Block::default()
        .title(" Set Status ")
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Cyan));

    let paragraph = Paragraph::new(lines).block(block);

    frame.render_widget(Clear, popup_area);
    frame.render_widget(paragraph, popup_area);
}

fn status_color(availability: &str) -> Color {
    match availability {
        "Available" => Color::Green,
        "Busy" => Color::Red,
        "DoNotDisturb" => Color::Red,
        "BeRightBack" => Color::Yellow,
        "Away" => Color::Yellow,
        "Offline" => Color::DarkGray,
        _ => Color::White, // Reset
    }
}
