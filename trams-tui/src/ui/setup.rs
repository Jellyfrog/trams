use ratatui::layout::{Constraint, Direction, Layout};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph};
use ratatui::Frame;

use crate::app::{App, AppMode};

pub fn render(frame: &mut Frame, app: &App) {
    if app.mode != AppMode::Setup {
        return;
    }

    let area = frame.area();

    let width = 64u16.min(area.width.saturating_sub(4));
    let height = 34u16.min(area.height.saturating_sub(2));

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
    let step_style = Style::default()
        .fg(Color::Yellow)
        .add_modifier(Modifier::BOLD);
    let text_style = Style::default().fg(Color::White);
    let path_style = Style::default()
        .fg(Color::Green)
        .add_modifier(Modifier::BOLD);
    let dim_style = Style::default().fg(Color::DarkGray);
    let perm_style = Style::default().fg(Color::Magenta);

    let config_path = &app.config_path;

    let lines = vec![
        Line::from(""),
        Line::from(Span::styled("  Welcome to Trams!", header_style)),
        Line::from(""),
        Line::from(Span::styled(
            "  You need to register an Azure AD app to use Trams.",
            text_style,
        )),
        Line::from(""),
        Line::from(Span::styled("  1.", step_style)),
        Line::from(Span::styled(
            "     Go to https://portal.azure.com",
            text_style,
        )),
        Line::from(Span::styled(
            "     > Azure Active Directory > App registrations",
            text_style,
        )),
        Line::from(""),
        Line::from(Span::styled("  2.", step_style)),
        Line::from(Span::styled(
            "     Click 'New registration', name it 'Trams'",
            text_style,
        )),
        Line::from(Span::styled(
            "     Set 'Public client' redirect to mobile/desktop",
            text_style,
        )),
        Line::from(""),
        Line::from(Span::styled("  3.", step_style)),
        Line::from(Span::styled(
            "     Under 'API permissions', add Microsoft Graph:",
            text_style,
        )),
        Line::from(Span::styled(
            "       User.Read, Team.ReadBasic.All,",
            perm_style,
        )),
        Line::from(Span::styled(
            "       Channel.ReadBasic.All, ChannelMessage.Read.All,",
            perm_style,
        )),
        Line::from(Span::styled(
            "       ChannelMessage.ReadWrite, ChannelMessage.Send,",
            perm_style,
        )),
        Line::from(Span::styled(
            "       Chat.ReadWrite, ChatMessage.Read,",
            perm_style,
        )),
        Line::from(Span::styled("       ChatMessage.Send", perm_style)),
        Line::from(""),
        Line::from(Span::styled("  4.", step_style)),
        Line::from(Span::styled(
            "     Enable 'Allow public client flows'",
            text_style,
        )),
        Line::from(""),
        Line::from(Span::styled("  5.", step_style)),
        Line::from(Span::styled(
            "     Copy the Application (client) ID and add to:",
            text_style,
        )),
        Line::from(Span::styled(format!("     {config_path}"), path_style)),
        Line::from(""),
        Line::from(Span::styled(
            "     client_id = \"your-app-client-id\"",
            Style::default().fg(Color::Green),
        )),
        Line::from(""),
        Line::from(Span::styled(
            "       Press any key to exit and configure",
            dim_style,
        )),
    ];

    let block = Block::default()
        .title(" Setup Guide ")
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Cyan));

    let paragraph = Paragraph::new(lines).block(block);

    frame.render_widget(Clear, popup_area);
    frame.render_widget(paragraph, popup_area);
}
