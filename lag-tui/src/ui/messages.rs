use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, List, ListItem, ListState};
use ratatui::Frame;

use crate::app::{App, AppMode, Focus};

pub fn render(frame: &mut Frame, app: &App, area: Rect) {
    let is_focused = app.focus == Focus::Messages || app.mode == AppMode::MessageSelect;

    let title = format!(" {} ", app.active_name());

    let border_style = if is_focused {
        Style::default().fg(Color::Cyan)
    } else {
        Style::default().fg(Color::DarkGray)
    };

    let block = Block::default()
        .title(title)
        .borders(Borders::ALL)
        .border_style(border_style);

    if app.loading {
        let loading = List::new(vec![ListItem::new(Line::from(Span::styled(
            "Loading messages...",
            Style::default().fg(Color::Yellow),
        )))])
        .block(block);
        frame.render_widget(loading, area);
        return;
    }

    if app.messages.is_empty() {
        let empty = List::new(vec![ListItem::new(Line::from(Span::styled(
            "No messages",
            Style::default().fg(Color::DarkGray),
        )))])
        .block(block);
        frame.render_widget(empty, area);
        return;
    }

    let items: Vec<ListItem> = app
        .messages
        .iter()
        .enumerate()
        .map(|(i, msg)| {
            let is_reply = msg.reply_to_id.is_some();
            let indent = if is_reply { "  " } else { "" };

            let timestamp = msg
                .created_date_time
                .map(|dt| dt.format("%H:%M").to_string())
                .unwrap_or_default();

            let sender = msg
                .from
                .as_ref()
                .and_then(|f| {
                    f.user
                        .as_ref()
                        .and_then(|u| u.display_name.clone())
                        .or_else(|| f.application.as_ref().and_then(|a| a.display_name.clone()))
                })
                .unwrap_or_else(|| "Unknown".into());

            let content = msg
                .body
                .as_ref()
                .and_then(|b| b.content.clone())
                .unwrap_or_default();

            // Strip basic HTML tags for display.
            let content = strip_html(&content);

            let is_selected = app.mode == AppMode::MessageSelect && app.selected_message == Some(i);

            let reply_marker = if is_reply { "↳ " } else { "" };

            let header_line = Line::from(vec![
                Span::raw(indent.to_string()),
                Span::styled(
                    format!("{reply_marker}[{timestamp}] "),
                    Style::default().fg(Color::DarkGray),
                ),
                Span::styled(
                    sender,
                    Style::default()
                        .fg(if is_reply { Color::Blue } else { Color::Cyan })
                        .add_modifier(Modifier::BOLD),
                ),
            ]);

            let content_line = Line::from(vec![
                Span::raw(format!("{indent}  ")),
                Span::raw(content),
            ]);

            let mut style = Style::default();
            if is_selected {
                style = style.bg(Color::DarkGray);
            }

            ListItem::new(vec![header_line, content_line]).style(style)
        })
        .collect();

    let visible_height = area.height.saturating_sub(2) as usize; // subtract borders
    let total = items.len();
    let offset = if total > visible_height {
        total.saturating_sub(visible_height).min(app.message_scroll)
    } else {
        0
    };

    let mut state = ListState::default();
    if let Some(selected) = app.selected_message {
        state.select(Some(selected));
    }

    let list = List::new(items).block(block);

    // Adjust scroll offset.
    *state.offset_mut() = offset;

    frame.render_stateful_widget(list, area, &mut state);
}

/// Naive HTML tag stripping for message display.
/// Extracts `alt` attributes from tags (e.g. emoji) so their text is preserved.
fn strip_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();

    while let Some(c) = chars.next() {
        if c == '<' {
            // Collect the entire tag content.
            let mut tag = String::new();
            for tc in chars.by_ref() {
                if tc == '>' {
                    break;
                }
                tag.push(tc);
            }
            // Extract alt="..." if present.
            if let Some(alt_start) = tag.find("alt=\"") {
                let val_start = alt_start + 5;
                if let Some(val_end) = tag[val_start..].find('"') {
                    out.push_str(&tag[val_start..val_start + val_end]);
                }
            }
        } else {
            out.push(c);
        }
    }

    // Decode common HTML entities.
    out.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&nbsp;", " ")
}
