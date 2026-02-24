use ratatui::layout::{Constraint, Direction, Layout};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph};
use ratatui::Frame;

use crate::app::{App, AppMode, REACTION_TYPES};

pub fn render(frame: &mut Frame, app: &App) {
    if app.mode != AppMode::ReactionPicker {
        return;
    }

    let area = frame.area();

    // Center a small box horizontally, position it in the lower third.
    let width = 36u16.min(area.width.saturating_sub(4));
    let height = 3u16;

    let vertical = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage(60),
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

    let spans: Vec<Span> = REACTION_TYPES
        .iter()
        .enumerate()
        .flat_map(|(i, (emoji, _))| {
            let style = if i == app.reaction_index {
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD | Modifier::UNDERLINED)
            } else {
                Style::default().fg(Color::White)
            };
            vec![
                Span::styled(format!(" {emoji} "), style),
                Span::raw(" "),
            ]
        })
        .collect();

    let line = Line::from(spans);

    let block = Block::default()
        .title(" React ")
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Yellow));

    let paragraph = Paragraph::new(line).block(block);

    frame.render_widget(Clear, popup_area);
    frame.render_widget(paragraph, popup_area);
}
