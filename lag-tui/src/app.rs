use std::sync::Arc;

use lag_api::models::{Channel, Chat, Message, Team, User};
use lag_api::GraphClient;

/// Which panel has focus.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Focus {
    Sidebar,
    Messages,
}

/// Current app mode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppMode {
    Normal,
    Input,
    ChannelSwitcher,
    MessageSelect,
}

/// Sub-mode for input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputMode {
    SingleLine,
    MultiLine,
}

/// What is currently selected in the sidebar.
#[derive(Debug, Clone)]
pub enum ActiveConversation {
    Channel {
        team_id: String,
        channel_id: String,
    },
    Chat {
        chat_id: String,
    },
    None,
}

/// A team with its channels in the sidebar tree.
#[derive(Debug, Clone)]
pub struct TeamNode {
    pub team: Team,
    pub channels: Vec<Channel>,
    pub collapsed: bool,
}

/// Application state.
pub struct App {
    pub running: bool,
    pub mode: AppMode,
    pub focus: Focus,
    pub input_mode: InputMode,

    // Data.
    pub user: Option<User>,
    pub teams: Vec<TeamNode>,
    pub chats: Vec<Chat>,
    pub messages: Vec<Message>,
    pub active: ActiveConversation,

    // Sidebar state.
    pub sidebar_index: usize,
    pub sidebar_items: Vec<SidebarItem>,

    // Message view state.
    pub message_scroll: usize,
    pub selected_message: Option<usize>,

    // Input state.
    pub input_buffer: String,
    pub input_cursor: usize,

    // Channel switcher state.
    pub switcher_query: String,
    pub switcher_index: usize,
    pub switcher_results: Vec<SidebarItem>,

    // Status.
    pub status_message: Option<String>,
    pub connected: bool,

    // API client (set after auth).
    pub graph_client: Option<Arc<GraphClient>>,
}

/// Items that appear in the sidebar.
#[derive(Debug, Clone)]
pub enum SidebarItem {
    TeamHeader {
        index: usize,
        name: String,
    },
    Channel {
        team_index: usize,
        channel_index: usize,
        team_id: String,
        channel_id: String,
        name: String,
    },
    ChatSection,
    Chat {
        chat_index: usize,
        chat_id: String,
        name: String,
    },
}

impl App {
    pub fn new() -> Self {
        Self {
            running: true,
            mode: AppMode::Normal,
            focus: Focus::Sidebar,
            input_mode: InputMode::SingleLine,
            user: None,
            teams: Vec::new(),
            chats: Vec::new(),
            messages: Vec::new(),
            active: ActiveConversation::None,
            sidebar_index: 0,
            sidebar_items: Vec::new(),
            message_scroll: 0,
            selected_message: None,
            input_buffer: String::new(),
            input_cursor: 0,
            switcher_query: String::new(),
            switcher_index: 0,
            switcher_results: Vec::new(),
            status_message: None,
            connected: false,
            graph_client: None,
        }
    }

    /// Rebuild the flat list of sidebar items from teams/chats data.
    pub fn rebuild_sidebar(&mut self) {
        self.sidebar_items.clear();

        for (ti, team_node) in self.teams.iter().enumerate() {
            let name = team_node
                .team
                .display_name
                .clone()
                .unwrap_or_else(|| "Unknown Team".into());

            self.sidebar_items.push(SidebarItem::TeamHeader {
                index: ti,
                name,
            });

            if !team_node.collapsed {
                for (ci, channel) in team_node.channels.iter().enumerate() {
                    let ch_name = channel
                        .display_name
                        .clone()
                        .unwrap_or_else(|| "unknown".into());

                    self.sidebar_items.push(SidebarItem::Channel {
                        team_index: ti,
                        channel_index: ci,
                        team_id: team_node.team.id.clone(),
                        channel_id: channel.id.clone(),
                        name: ch_name,
                    });
                }
            }
        }

        if !self.chats.is_empty() {
            self.sidebar_items.push(SidebarItem::ChatSection);

            for (ci, chat) in self.chats.iter().enumerate() {
                let name = chat
                    .topic
                    .clone()
                    .or_else(|| {
                        // Use member names for unnamed chats.
                        let names: Vec<_> = chat
                            .members
                            .iter()
                            .filter_map(|m| m.display_name.clone())
                            .collect();
                        if names.is_empty() {
                            None
                        } else {
                            Some(names.join(", "))
                        }
                    })
                    .unwrap_or_else(|| format!("Chat {}", ci + 1));

                self.sidebar_items.push(SidebarItem::Chat {
                    chat_index: ci,
                    chat_id: chat.id.clone(),
                    name,
                });
            }
        }
    }

    /// Move sidebar selection up.
    pub fn sidebar_up(&mut self) {
        if self.sidebar_index > 0 {
            self.sidebar_index -= 1;
        }
    }

    /// Move sidebar selection down.
    pub fn sidebar_down(&mut self) {
        if self.sidebar_index + 1 < self.sidebar_items.len() {
            self.sidebar_index += 1;
        }
    }

    /// Toggle team collapse in sidebar.
    pub fn toggle_collapse(&mut self) {
        if let Some(SidebarItem::TeamHeader { index, .. }) =
            self.sidebar_items.get(self.sidebar_index)
        {
            let idx = *index;
            self.teams[idx].collapsed = !self.teams[idx].collapsed;
            self.rebuild_sidebar();
        }
    }

    /// Select the current sidebar item.
    pub fn select_sidebar_item(&mut self) -> Option<ActiveConversation> {
        match self.sidebar_items.get(self.sidebar_index)? {
            SidebarItem::TeamHeader { index, .. } => {
                let idx = *index;
                self.teams[idx].collapsed = !self.teams[idx].collapsed;
                self.rebuild_sidebar();
                None
            }
            SidebarItem::Channel {
                team_id,
                channel_id,
                ..
            } => Some(ActiveConversation::Channel {
                team_id: team_id.clone(),
                channel_id: channel_id.clone(),
            }),
            SidebarItem::Chat { chat_id, .. } => Some(ActiveConversation::Chat {
                chat_id: chat_id.clone(),
            }),
            SidebarItem::ChatSection => None,
        }
    }

    /// Insert a character at the cursor position.
    pub fn input_insert(&mut self, c: char) {
        self.input_buffer.insert(self.input_cursor, c);
        self.input_cursor += c.len_utf8();
    }

    /// Delete character before cursor.
    pub fn input_backspace(&mut self) {
        if self.input_cursor > 0 {
            let prev = self.input_buffer[..self.input_cursor]
                .char_indices()
                .next_back()
                .map(|(i, _)| i)
                .unwrap_or(0);
            self.input_buffer.drain(prev..self.input_cursor);
            self.input_cursor = prev;
        }
    }

    /// Delete character at cursor.
    pub fn input_delete(&mut self) {
        if self.input_cursor < self.input_buffer.len() {
            let next = self.input_buffer[self.input_cursor..]
                .char_indices()
                .nth(1)
                .map(|(i, _)| self.input_cursor + i)
                .unwrap_or(self.input_buffer.len());
            self.input_buffer.drain(self.input_cursor..next);
        }
    }

    /// Move cursor left.
    pub fn input_left(&mut self) {
        if self.input_cursor > 0 {
            self.input_cursor = self.input_buffer[..self.input_cursor]
                .char_indices()
                .next_back()
                .map(|(i, _)| i)
                .unwrap_or(0);
        }
    }

    /// Move cursor right.
    pub fn input_right(&mut self) {
        if self.input_cursor < self.input_buffer.len() {
            self.input_cursor = self.input_buffer[self.input_cursor..]
                .char_indices()
                .nth(1)
                .map(|(i, _)| self.input_cursor + i)
                .unwrap_or(self.input_buffer.len());
        }
    }

    /// Take the current input buffer content and reset.
    pub fn take_input(&mut self) -> String {
        let text = self.input_buffer.clone();
        self.input_buffer.clear();
        self.input_cursor = 0;
        text
    }

    /// Get the name of the current active conversation.
    pub fn active_name(&self) -> String {
        match &self.active {
            ActiveConversation::Channel {
                team_id,
                channel_id,
            } => {
                for team_node in &self.teams {
                    if team_node.team.id == *team_id {
                        for ch in &team_node.channels {
                            if ch.id == *channel_id {
                                return format!(
                                    "#{} - {}",
                                    ch.display_name.as_deref().unwrap_or("unknown"),
                                    team_node
                                        .team
                                        .display_name
                                        .as_deref()
                                        .unwrap_or("unknown")
                                );
                            }
                        }
                    }
                }
                "Unknown Channel".into()
            }
            ActiveConversation::Chat { chat_id } => {
                for chat in &self.chats {
                    if chat.id == *chat_id {
                        return chat
                            .topic
                            .clone()
                            .unwrap_or_else(|| "Direct Chat".into());
                    }
                }
                "Unknown Chat".into()
            }
            ActiveConversation::None => "No conversation selected".into(),
        }
    }
}
