use ratatui::layout::Rect;
use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph};
use ratatui::Frame;

use crate::app::{App, AppMode};

pub fn render(frame: &mut Frame, app: &App, area: Rect) {
    let is_input_mode = app.mode == AppMode::Input;

    let border_style = if is_input_mode && app.edit_context.is_some() {
        Style::default().fg(Color::Yellow)
    } else if is_input_mode {
        Style::default().fg(Color::Green)
    } else {
        Style::default().fg(Color::DarkGray)
    };

    let prompt = if is_input_mode { "> " } else { "  " };
    let hint = if !is_input_mode && app.input_buffer.is_empty() {
        "Press 'i' to type a message"
    } else {
        ""
    };

    let display_text = if app.input_buffer.is_empty() {
        hint.to_string()
    } else {
        app.input_buffer.clone()
    };

    let text_style = if app.input_buffer.is_empty() && !is_input_mode {
        Style::default().fg(Color::DarkGray)
    } else {
        Style::default().fg(Color::White)
    };

    let line = Line::from(vec![
        Span::styled(prompt, Style::default().fg(Color::Green)),
        Span::styled(display_text, text_style),
    ]);

    let title = if app.edit_context.is_some() {
        " Editing message... (Enter=save, Esc=cancel) ".to_string()
    } else if let Some(ref ctx) = app.reply_context {
        // Look up the parent message sender name.
        let sender = app
            .messages
            .iter()
            .find(|m| m.id == ctx.message_id)
            .and_then(|m| {
                m.from.as_ref().and_then(|f| {
                    f.user
                        .as_ref()
                        .and_then(|u| u.display_name.clone())
                        .or_else(|| f.application.as_ref().and_then(|a| a.display_name.clone()))
                })
            });
        match sender {
            Some(name) => format!(" Replying to {}... ", name),
            None => " Replying to thread... ".to_string(),
        }
    } else {
        String::new()
    };

    let block = Block::default()
        .title(title)
        .borders(Borders::ALL)
        .border_style(border_style);

    let paragraph = Paragraph::new(line).block(block);
    frame.render_widget(paragraph, area);

    // Show cursor in input mode.
    if is_input_mode {
        let cursor_x = area.x + 1 + prompt.len() as u16 + app.input_cursor as u16;
        let cursor_y = area.y + 1;
        frame.set_cursor_position((cursor_x, cursor_y));
    }
}
