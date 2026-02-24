use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, List, ListItem, ListState};
use ratatui::Frame;

use crate::app::{App, Focus, SidebarItem};

pub fn render(frame: &mut Frame, app: &App, area: Rect) {
    let is_focused = app.focus == Focus::Sidebar;

    let border_style = if is_focused {
        Style::default().fg(Color::Cyan)
    } else {
        Style::default().fg(Color::DarkGray)
    };

    let block = Block::default()
        .title(" Channels ")
        .borders(Borders::ALL)
        .border_style(border_style);

    let items: Vec<ListItem> = app
        .sidebar_items
        .iter()
        .enumerate()
        .map(|(i, item)| {
            let (content, style) = match item {
                SidebarItem::TeamHeader { name, index } => {
                    let arrow = if app.teams[*index].collapsed {
                        "+"
                    } else {
                        "-"
                    };
                    let line = Line::from(vec![
                        Span::styled(format!("{arrow} "), Style::default().fg(Color::Yellow)),
                        Span::styled(
                            name.clone(),
                            Style::default()
                                .fg(Color::White)
                                .add_modifier(Modifier::BOLD),
                        ),
                    ]);
                    (line, Style::default())
                }
                SidebarItem::Channel {
                    name, channel_id, ..
                } => {
                    let unread_count = app.unread_count(channel_id);
                    let (prefix, name_style, item_fg) = if unread_count > 0 {
                        (
                            Span::styled(
                                format!("({unread_count}) "),
                                Style::default().fg(Color::Rgb(255, 165, 0)),
                            ),
                            Style::default()
                                .fg(Color::Rgb(255, 165, 0))
                                .add_modifier(Modifier::BOLD),
                            Style::default().fg(Color::Rgb(255, 165, 0)),
                        )
                    } else {
                        (
                            Span::raw("  "),
                            Style::default(),
                            Style::default().fg(Color::Gray),
                        )
                    };
                    let line = Line::from(vec![
                        prefix,
                        Span::styled("#", Style::default().fg(Color::DarkGray)),
                        Span::styled(name.clone(), name_style),
                    ]);
                    (line, item_fg)
                }
                SidebarItem::ChatSection => {
                    let line = Line::from(Span::styled(
                        "CHATS",
                        Style::default()
                            .fg(Color::Yellow)
                            .add_modifier(Modifier::BOLD),
                    ));
                    (line, Style::default())
                }
                SidebarItem::Chat {
                    name, chat_id, ..
                } => {
                    let unread_count = app.unread_count(chat_id);
                    let (prefix, name_style, item_fg) = if unread_count > 0 {
                        (
                            Span::styled(
                                format!("({unread_count}) "),
                                Style::default().fg(Color::Rgb(255, 165, 0)),
                            ),
                            Style::default()
                                .fg(Color::Rgb(255, 165, 0))
                                .add_modifier(Modifier::BOLD),
                            Style::default().fg(Color::Rgb(255, 165, 0)),
                        )
                    } else {
                        (
                            Span::raw("  "),
                            Style::default(),
                            Style::default().fg(Color::Gray),
                        )
                    };
                    let line =
                        Line::from(vec![prefix, Span::styled(name.clone(), name_style)]);
                    (line, item_fg)
                }
            };

            let mut item_style = style;
            if i == app.sidebar_index && is_focused {
                item_style = item_style.bg(Color::DarkGray).fg(Color::White);
            }

            ListItem::new(content).style(item_style)
        })
        .collect();

    let mut state = ListState::default();
    state.select(Some(app.sidebar_index));

    let list = List::new(items).block(block).highlight_style(
        Style::default()
            .bg(Color::DarkGray)
            .add_modifier(Modifier::BOLD),
    );

    frame.render_stateful_widget(list, area, &mut state);
}
