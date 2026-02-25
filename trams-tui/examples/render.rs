use std::fs;

use clap::Parser;
use ratatui::backend::TestBackend;
use ratatui::Terminal;
use trams_tui::app::{ActiveConversation, App, AppMode, Focus, TeamNode};
use trams_tui::capture::CapturedState;

#[derive(Parser)]
#[command(name = "render", about = "Render TUI from captured JSON fixture")]
struct Cli {
    /// Path to captured JSON fixture file.
    fixture: String,

    /// Terminal width.
    #[arg(long, default_value = "120")]
    width: u16,

    /// Terminal height.
    #[arg(long, default_value = "40")]
    height: u16,

    /// Which conversation index to display (0-based).
    #[arg(long, default_value = "0")]
    conversation: usize,

    /// Open a conversation by name (case-insensitive substring match).
    #[arg(long)]
    channel: Option<String>,

    /// List available conversations and exit.
    #[arg(long)]
    list: bool,
}

fn main() {
    let cli = Cli::parse();

    let json = fs::read_to_string(&cli.fixture)
        .unwrap_or_else(|e| panic!("Failed to read {}: {e}", cli.fixture));
    let state: CapturedState =
        serde_json::from_str(&json).unwrap_or_else(|e| panic!("Failed to parse JSON: {e}"));

    // List mode: print conversations and exit.
    if cli.list {
        println!("Conversations in {}:", cli.fixture);
        for (i, conv) in state.conversations.iter().enumerate() {
            println!(
                "  [{i}] ({}) {} — {} messages",
                conv.kind,
                conv.name,
                conv.messages.len()
            );
        }
        return;
    }

    // Build App state.
    let mut app = App::new();
    app.user = Some(state.user);
    app.mode = AppMode::Normal;
    app.focus = Focus::Sidebar;
    app.connected = true;
    app.enable_images = false;

    // Build TeamNode vec, restoring channel.team_id.
    for node in &state.teams {
        let mut channels = node.channels.clone();
        for ch in &mut channels {
            ch.team_id = node.team.id.clone();
        }
        app.teams.push(TeamNode {
            team: node.team.clone(),
            channels,
            collapsed: false,
        });
    }

    app.chats = state.chats;
    app.rebuild_sidebar();

    // Resolve conversation index: --channel name takes priority over --conversation index.
    let conv_index = if let Some(ref name) = cli.channel {
        let lower = name.to_lowercase();
        match state
            .conversations
            .iter()
            .position(|c| c.name.to_lowercase().contains(&lower))
        {
            Some(idx) => idx,
            None => {
                eprintln!("No conversation matching \"{name}\". Available:");
                for (i, c) in state.conversations.iter().enumerate() {
                    eprintln!(
                        "  [{i}] ({}) {} — {} messages",
                        c.kind,
                        c.name,
                        c.messages.len()
                    );
                }
                std::process::exit(1);
            }
        }
    } else {
        cli.conversation
    };

    // Set active conversation and messages.
    if let Some(conv) = state.conversations.get(conv_index) {
        app.messages = conv.messages.clone();
        match conv.kind.as_str() {
            "channel" => {
                if let Some((team_id, channel_id)) = conv.id.split_once(':') {
                    app.active = ActiveConversation::Channel {
                        team_id: team_id.to_string(),
                        channel_id: channel_id.to_string(),
                    };
                }
            }
            "chat" => {
                app.active = ActiveConversation::Chat {
                    chat_id: conv.id.clone(),
                };
            }
            _ => {}
        }
    } else if !state.conversations.is_empty() {
        eprintln!(
            "Conversation index {} out of range (0..{})",
            conv_index,
            state.conversations.len()
        );
        std::process::exit(1);
    }

    // Render using TestBackend.
    let backend = TestBackend::new(cli.width, cli.height);
    let mut terminal = Terminal::new(backend).expect("Failed to create terminal");

    terminal
        .draw(|frame| trams_tui::ui::render(frame, &mut app))
        .expect("Failed to render");

    // Print the buffer contents.
    let buffer = terminal.backend().buffer();
    for y in 0..buffer.area.height {
        let mut line = String::new();
        for x in 0..buffer.area.width {
            let cell = &buffer[(x, y)];
            line.push_str(cell.symbol());
        }
        // Trim trailing whitespace for cleaner output.
        println!("{}", line.trim_end());
    }
}
