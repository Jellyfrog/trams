use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, List, ListItem, ListState};
use ratatui::Frame;

use std::collections::HashMap;

use crate::app::{App, AppMode, Focus, REACTION_TYPES};

pub fn render(frame: &mut Frame, app: &App, area: Rect) {
    let is_focused = app.focus == Focus::Messages || app.mode == AppMode::MessageSelect;

    let title = if app.mode == AppMode::MessageSelect {
        " SELECT: r=reply  e=edit  d=del  y=yank  o=url  E=emoji  c=collapse  Esc=exit ".to_string()
    } else {
        format!(" {} ", app.active_name())
    };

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

    let visible = app.visible_messages();

    let items: Vec<ListItem> = visible
        .iter()
        .enumerate()
        .map(|(vi, (orig_idx, msg, hidden_count))| {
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

            let content = strip_html(&content);

            let is_selected =
                app.mode == AppMode::MessageSelect && app.selected_message == Some(*orig_idx);

            let reply_marker = if is_reply { "↳ " } else { "" };

            // Collapse indicator for parent messages that have replies.
            let collapse_indicator = if !is_reply {
                let has_replies = app
                    .messages
                    .iter()
                    .any(|m| m.reply_to_id.as_deref() == Some(&msg.id));
                if has_replies {
                    if app.collapsed_threads.contains(&msg.id) {
                        "[▸] "
                    } else {
                        "[▾] "
                    }
                } else {
                    ""
                }
            } else {
                ""
            };

            let is_own = app.is_own_message(msg);
            let sender_color = if is_own {
                Color::Green
            } else if is_reply {
                Color::Blue
            } else {
                Color::Cyan
            };

            let header_line = Line::from(vec![
                Span::raw(indent.to_string()),
                Span::styled(
                    collapse_indicator.to_string(),
                    Style::default().fg(Color::Yellow),
                ),
                Span::styled(
                    format!("{reply_marker}[{timestamp}] "),
                    Style::default().fg(Color::DarkGray),
                ),
                Span::styled(
                    sender,
                    Style::default()
                        .fg(sender_color)
                        .add_modifier(Modifier::BOLD),
                ),
            ]);

            let mut content_spans = vec![
                Span::raw(format!("{indent}  ")),
                Span::raw(content),
            ];

            if let Some(count) = hidden_count {
                content_spans.push(Span::styled(
                    format!(" (+{count} more)"),
                    Style::default()
                        .fg(Color::Yellow)
                        .add_modifier(Modifier::ITALIC),
                ));
            }

            let content_line = Line::from(content_spans);

            let mut lines = vec![header_line, content_line];

            // Render reactions if present.
            if !msg.reactions.is_empty() {
                let mut counts: HashMap<&str, usize> = HashMap::new();
                for r in &msg.reactions {
                    if let Some(ref rt) = r.reaction_type {
                        *counts.entry(rt.as_str()).or_insert(0) += 1;
                    }
                }
                if !counts.is_empty() {
                    let mut reaction_spans = vec![Span::raw(format!("{indent}  "))];
                    for (emoji, api_type) in &REACTION_TYPES {
                        if let Some(&count) = counts.get(api_type) {
                            reaction_spans.push(Span::styled(
                                format!("{emoji} {count}  "),
                                Style::default().fg(Color::Yellow),
                            ));
                        }
                    }
                    lines.push(Line::from(reaction_spans));
                }
            }

            // Highlight the reply target message when composing a reply.
            let is_reply_target = app.mode == AppMode::Input
                && app.reply_context.is_some()
                && app
                    .reply_context
                    .as_ref()
                    .map(|ctx| ctx.message_id == msg.id || msg.reply_to_id.as_deref() == Some(&ctx.message_id))
                    .unwrap_or(false)
                && msg.reply_to_id.is_none(); // only highlight parent

            let mut style = Style::default();
            if is_selected {
                style = style.bg(Color::DarkGray);
            } else if is_reply_target {
                style = style.bg(Color::Rgb(40, 40, 60));
            }

            let _ = vi; // used for indexing only
            ListItem::new(lines).style(style)
        })
        .collect();

    let visible_height = area.height.saturating_sub(2) as usize;
    let total = items.len();
    let offset = if total > visible_height {
        total.saturating_sub(visible_height).min(app.message_scroll)
    } else {
        0
    };

    // Map selected_message (original index) to visible index for the list state.
    let mut state = ListState::default();
    if let Some(selected) = app.selected_message {
        let vis_idx = visible
            .iter()
            .position(|(orig, _, _)| *orig == selected);
        state.select(vis_idx);
    }

    let list = List::new(items).block(block);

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
