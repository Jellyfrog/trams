use ratatui::layout::{Constraint, Direction, Layout};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, List, ListItem, Paragraph};
use ratatui::Frame;

use crate::app::{App, AppMode, SidebarItem};

pub fn render(frame: &mut Frame, app: &App) {
    if app.mode != AppMode::ChannelSwitcher {
        return;
    }

    let area = frame.area();
    let popup = super::layout::centered_percent(area, 50, 50);

    // Clear the area behind the popup.
    frame.render_widget(Clear, popup);

    let block = Block::default()
        .title(" Switch Channel (Ctrl-g) ")
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Cyan));

    let inner = block.inner(popup);
    frame.render_widget(block, popup);

    // Split inner area: query input (1 line) + results list.
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Min(1)])
        .split(inner);

    // Render query input.
    let query_line = Line::from(vec![
        Span::styled("> ", Style::default().fg(Color::Cyan)),
        Span::raw(&app.switcher_query),
    ]);
    frame.render_widget(Paragraph::new(query_line), chunks[0]);

    // Render results list.
    let items: Vec<ListItem> = app
        .switcher_results
        .iter()
        .enumerate()
        .map(|(i, item)| {
            let name = match item {
                SidebarItem::Channel { name, .. } => format!("#{name}"),
                SidebarItem::Chat { name, .. } => name.clone(),
                _ => String::new(),
            };

            let style = if i == app.switcher_index {
                Style::default()
                    .bg(Color::DarkGray)
                    .fg(Color::White)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::Gray)
            };

            ListItem::new(Line::from(Span::raw(name))).style(style)
        })
        .collect();

    let list = List::new(items);
    frame.render_widget(list, chunks[1]);
}
