use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;

use crate::app::{App, AppMode, PRESENCE_TYPES};

pub fn render(frame: &mut Frame, app: &App) {
    if app.mode != AppMode::PresencePicker {
        return;
    }

    let area = frame.area();

    let popup_area = super::layout::centered_popup(area, 34, PRESENCE_TYPES.len() as u16 + 4);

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

    super::layout::render_popup(
        frame,
        popup_area,
        " Set Status ",
        Color::Cyan,
        Paragraph::new(lines),
    );
}

/// Colour and short label for a known Graph `availability` value.
pub fn status_style(availability: &str) -> Option<(Color, &'static str)> {
    Some(match availability {
        "Available" => (Color::Green, "Available"),
        "Busy" => (Color::Red, "Busy"),
        "DoNotDisturb" => (Color::Red, "DND"),
        "BeRightBack" => (Color::Yellow, "BRB"),
        "Away" => (Color::Yellow, "Away"),
        "Offline" => (Color::DarkGray, "Offline"),
        _ => return None,
    })
}

fn status_color(availability: &str) -> Color {
    // Unknown values are the "Reset" entry.
    status_style(availability).map_or(Color::White, |(color, _)| color)
}
