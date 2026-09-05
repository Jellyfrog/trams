use std::fs;

use clap::Parser;
use trams_api::ConversationRef;
use trams_tui::capture::{self, CapturedState};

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
                conv.target.as_ref().map_or("?", ConversationRef::kind),
                conv.name,
                conv.messages.len()
            );
        }
        return;
    }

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
                        c.target.as_ref().map_or("?", ConversationRef::kind),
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

    if conv_index >= state.conversations.len() && !state.conversations.is_empty() {
        eprintln!(
            "Conversation index {} out of range (0..{})",
            conv_index,
            state.conversations.len()
        );
        std::process::exit(1);
    }

    let mut app = state.into_app(conv_index);
    for line in capture::render_to_lines(&mut app, cli.width, cli.height) {
        println!("{line}");
    }
}
