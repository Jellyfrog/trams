use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;

use crate::app::{App, AppMode, REACTION_TYPES};

pub fn render(frame: &mut Frame, app: &App) {
    if app.mode != AppMode::ReactionPicker {
        return;
    }

    let area = frame.area();

    // Center a small box horizontally, position it in the lower third.
    let popup_area = super::layout::popup_below(area, 60, 36, 3);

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
            vec![Span::styled(format!(" {emoji} "), style), Span::raw(" ")]
        })
        .collect();

    let line = Line::from(spans);

    super::layout::render_popup(
        frame,
        popup_area,
        " React ",
        Color::Yellow,
        Paragraph::new(line),
    );
}
