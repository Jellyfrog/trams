use ratatui::layout::{Constraint, Direction, Layout};
use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph};
use ratatui::Frame;

use crate::app::{App, AppMode};

pub fn render(frame: &mut Frame, app: &App) {
    if app.mode != AppMode::Debug {
        return;
    }

    let area = frame.area();

    let width = 60u16.min(area.width.saturating_sub(4));
    let height = (app.debug_lines.len() as u16 + 4).min(area.height.saturating_sub(2));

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
    lines.push(Line::from(""));

    for line in &app.debug_lines {
        let style = if line.starts_with("  ") {
            Style::default().fg(Color::White)
        } else {
            Style::default().fg(Color::Cyan)
        };
        lines.push(Line::from(Span::styled(format!(" {line}"), style)));
    }

    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        "       Press any key to close",
        Style::default().fg(Color::DarkGray),
    )));

    let block = Block::default()
        .title(" Debug (Ctrl+D) ")
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Yellow));

    let paragraph = Paragraph::new(lines).block(block);

    frame.render_widget(Clear, popup_area);
    frame.render_widget(paragraph, popup_area);
}
