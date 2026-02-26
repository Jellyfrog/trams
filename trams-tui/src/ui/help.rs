use ratatui::layout::{Constraint, Direction, Layout};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph};
use ratatui::Frame;

use crate::app::{App, AppMode};

pub fn render(frame: &mut Frame, app: &App) {
    if app.mode != AppMode::Help {
        return;
    }

    let area = frame.area();

    let width = 48u16.min(area.width.saturating_sub(4));
    let height = 42u16.min(area.height.saturating_sub(2));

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
    let key_style = Style::default().fg(Color::Yellow);
    let desc_style = Style::default().fg(Color::White);
    let dim_style = Style::default().fg(Color::DarkGray);

    let lines = vec![
        Line::from(""),
        Line::from(Span::styled("  GLOBAL", header_style)),
        help_line("    Ctrl+Q", "Quit", key_style, desc_style),
        help_line("    Ctrl+H", "Toggle help", key_style, desc_style),
        help_line("    Tab", "Switch focus", key_style, desc_style),
        help_line("    Ctrl+E", "Set status", key_style, desc_style),
        help_line("    Ctrl+D", "Debug overlay", key_style, desc_style),
        Line::from(""),
        Line::from(Span::styled("  NAVIGATION", header_style)),
        help_line("    j/\u{2193}", "Move down", key_style, desc_style),
        help_line("    k/\u{2191}", "Move up", key_style, desc_style),
        help_line("    Enter", "Select item", key_style, desc_style),
        help_line("    Ctrl+N", "Next channel", key_style, desc_style),
        help_line("    Ctrl+P", "Previous channel", key_style, desc_style),
        help_line("    Ctrl+G", "Channel switcher", key_style, desc_style),
        help_line("    PgUp/PgDn", "Scroll messages", key_style, desc_style),
        Line::from(""),
        Line::from(Span::styled("  MESSAGING", header_style)),
        help_line("    i", "Start typing", key_style, desc_style),
        help_line("    Ctrl+S", "Message select mode", key_style, desc_style),
        help_line("    Enter", "Send message", key_style, desc_style),
        help_line("    Esc", "Cancel", key_style, desc_style),
        help_line("    Alt+E", "Toggle multiline", key_style, desc_style),
        help_line(
            "    \u{2191}/\u{2193}",
            "Input history",
            key_style,
            desc_style,
        ),
        help_line(
            "    Ctrl+\u{2190}/\u{2192}",
            "Word navigation",
            key_style,
            desc_style,
        ),
        help_line("    Alt+B/F", "Word left/right", key_style, desc_style),
        Line::from(""),
        Line::from(Span::styled("  MESSAGE SELECT (Ctrl+S)", header_style)),
        help_line("    r", "Reply to thread", key_style, desc_style),
        help_line("    e", "Edit own message", key_style, desc_style),
        help_line("    d", "Delete own message", key_style, desc_style),
        help_line("    y", "Yank (copy) message", key_style, desc_style),
        help_line("    o", "Open URL in browser", key_style, desc_style),
        help_line("    E", "React with emoji", key_style, desc_style),
        help_line(
            "    c/\u{2190}",
            "Collapse/expand thread",
            key_style,
            desc_style,
        ),
        help_line("    Esc/q", "Exit select mode", key_style, desc_style),
        Line::from(""),
        Line::from(Span::styled("  MOUSE", header_style)),
        help_line("    Click", "Select item/message", key_style, desc_style),
        help_line("    Scroll", "Navigate lists", key_style, desc_style),
        Line::from(""),
        Line::from(Span::styled("       Press any key to close", dim_style)),
    ];

    let block = Block::default()
        .title(" Help (Ctrl+H) ")
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Cyan));

    let paragraph = Paragraph::new(lines).block(block);

    frame.render_widget(Clear, popup_area);
    frame.render_widget(paragraph, popup_area);
}

fn help_line<'a>(key: &'a str, desc: &'a str, key_style: Style, desc_style: Style) -> Line<'a> {
    let padded_key = format!("{:<14}", key);
    Line::from(vec![
        Span::styled(padded_key, key_style),
        Span::styled(desc, desc_style),
    ])
}
