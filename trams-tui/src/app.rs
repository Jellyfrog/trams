use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;

use chrono::{DateTime, Utc};
use ratatui::layout::Rect;
use ratatui_image::protocol::StatefulProtocol;
use trams_api::models::{Channel, Chat, Message, Team, User};
use trams_api::{ConversationRef, GraphClient};

/// Cached image state for async loading.
pub enum CachedImage {
    Loading,
    Ready {
        protocol: Box<StatefulProtocol>,
        img_width: u32,
        img_height: u32,
    },
    Failed,
}

/// Which panel has focus.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Focus {
    Sidebar,
    Messages,
}

/// Current app mode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppMode {
    Setup,
    Authenticating,
    Normal,
    Input,
    ChannelSwitcher,
    MessageSelect,
    ReactionPicker,
    PresencePicker,
    Help,
    Debug,
}

/// Context for replying to a thread.
pub struct ReplyContext {
    /// The conversation the reply is addressed to, snapshotted when the reply
    /// was started so switching away mid-compose still sends it to the right
    /// place. Holding the ref rather than loose ids keeps the reply addressed
    /// by the same type as everything else.
    pub conv: ConversationRef,
    pub message_id: String,
}

/// Context for editing an existing message.
pub struct EditContext {
    /// Full Graph API resource path to the message being edited.
    pub resource_path: String,
}

/// Available reaction types (display emoji, API type name).
pub const REACTION_TYPES: [(&str, &str); 6] = [
    ("\u{1f44d}", "like"),
    ("\u{2764}\u{fe0f}", "heart"),
    ("\u{1f602}", "laugh"),
    ("\u{1f62e}", "surprised"),
    ("\u{1f622}", "sad"),
    ("\u{1f621}", "angry"),
];

/// Available presence statuses: (label, availability, activity).
pub const PRESENCE_TYPES: [(&str, &str, &str); 7] = [
    ("Available", "Available", "Available"),
    ("Busy", "Busy", "Busy"),
    ("Do Not Disturb", "DoNotDisturb", "DoNotDisturb"),
    ("Be Right Back", "BeRightBack", "BeRightBack"),
    ("Away", "Away", "Away"),
    ("Offline", "Offline", "OffWork"),
    ("Reset", "", ""),
];

/// A team with its channels in the sidebar tree.
/// A message body's derived render inputs.
///
/// These are pure functions of the message body, so they are computed once when
/// messages are assigned rather than re-derived on every frame.
#[derive(Debug, Clone, Default)]
pub struct RenderedBody {
    /// The body as the message pane displays it.
    pub text: String,
    /// `src` URLs of inline images/GIFs.
    pub img_srcs: Vec<String>,
    /// Duration labels for inline videos.
    pub video_infos: Vec<String>,
}

impl RenderedBody {
    pub fn build(msg: &Message) -> Self {
        let raw = msg
            .body
            .as_ref()
            .and_then(|b| b.content.as_deref())
            .unwrap_or_default();
        Self {
            text: crate::html::to_display_text(raw),
            img_srcs: crate::html::img_srcs(raw),
            video_infos: crate::html::video_infos(raw),
        }
    }
}

/// The signed-in user, their teams with channels, and their chats.
pub type Workspace = (User, Vec<(Team, Vec<Channel>)>, Vec<Chat>);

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

    // Data.
    pub user: Option<User>,
    pub teams: Vec<TeamNode>,
    pub chats: Vec<Chat>,
    pub messages: Vec<Message>,
    /// Per-message derived render inputs, index-aligned with `messages`.
    /// Maintained only via `set_messages`/`extend_messages`/`remove_message`/`clear_messages`.
    pub rendered: Vec<RenderedBody>,
    /// The conversation on screen. Everything that addresses Graph
    /// resources goes through this, so the UI never assembles paths itself.
    pub active: Option<ConversationRef>,

    // Sidebar state.
    pub sidebar_index: usize,
    pub sidebar_items: Vec<SidebarItem>,

    // Message view state.
    pub message_scroll: usize,
    pub selected_message: Option<usize>,
    pub messages_next_link: Option<String>,
    pub loading_more: bool,
    pub at_oldest_message: bool,

    // Input state.
    pub input_buffer: String,
    pub input_cursor: usize,

    // Channel switcher state.
    pub switcher_query: String,
    pub switcher_index: usize,
    pub switcher_results: Vec<SidebarItem>,

    // Status.
    pub status_message: Option<String>,
    pub loading: bool,
    pub connected: bool,
    pub shutting_down: bool,
    pub startup_status: Option<String>,

    // Reply context.
    pub reply_context: Option<ReplyContext>,

    // Edit context.
    pub edit_context: Option<EditContext>,

    // Input history.
    pub input_history: Vec<String>,
    pub history_index: Option<usize>,
    pub history_stash: String,

    // Collapsible threads.
    pub collapsed_threads: HashSet<String>,

    // Reaction picker state.
    pub reaction_index: usize,

    // Presence picker state.
    pub presence_index: usize,
    pub current_presence: Option<String>,

    // Unread tracking (conversation id -> unread count).
    pub unread: HashMap<String, usize>,

    // Last-read timestamps per conversation for persistent read state.
    pub last_read: HashMap<String, DateTime<Utc>>,

    // Stats.
    pub last_event_time: Option<DateTime<Utc>>,

    /// Screen row (0 = first row inside the message pane's border) to the
    /// index of the message drawn there. Rebuilt by the renderer each frame so
    /// clicks resolve against real item heights instead of an estimate.
    pub message_rows: Vec<Option<usize>>,

    /// Set whenever state changes in a way the next frame should show.
    /// The main loop only redraws when this is set (or once a second, to keep
    /// the header's relative timestamp moving).
    pub dirty: bool,
    pub event_count: usize,
    pub total_messages_sent: usize,

    // Debug overlay data.
    pub debug_lines: Vec<String>,
    /// Subscriptions shown in debug overlay: (id, resource, expiry).
    pub debug_subs: Vec<(String, String, chrono::DateTime<Utc>)>,
    pub debug_sub_index: usize,

    // Help/Debug mode: remember previous mode to restore on close.
    pub previous_mode: Option<AppMode>,

    // Layout areas for mouse hit-testing.
    pub area_sidebar: Rect,
    pub area_messages: Rect,
    pub area_input: Rect,

    // API client (set after auth).
    pub graph_client: Option<Arc<GraphClient>>,

    // Display settings.
    pub newest_bottom: bool,
    pub enable_images: bool,
    /// Preferred sidebar width in columns, from config.
    pub sidebar_width: u16,

    // Image rendering.
    pub image_picker: Option<ratatui_image::picker::Picker>,

    // Image cache for inline GIF/image display.
    pub image_cache: HashMap<String, CachedImage>,

    // Config / auth state for startup flow.
    pub config_path: String,
    pub auth_user_code: Option<String>,
    pub auth_verification_uri: Option<String>,
    pub auth_error: Option<String>,
}

/// Items that appear in the sidebar.
#[derive(Debug, Clone)]
pub enum SidebarItem {
    TeamHeader {
        index: usize,
        name: String,
    },
    Channel {
        team_id: String,
        channel_id: String,
        name: String,
    },
    ChatSection,
    Chat {
        chat_id: String,
        name: String,
    },
}

impl SidebarItem {
    /// The conversation this item opens, if it is one.
    pub fn to_conversation(&self) -> Option<ConversationRef> {
        match self {
            Self::Channel {
                team_id,
                channel_id,
                ..
            } => Some(ConversationRef::channel(team_id, channel_id)),
            Self::Chat { chat_id, .. } => Some(ConversationRef::chat(chat_id)),
            Self::TeamHeader { .. } | Self::ChatSection => None,
        }
    }
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}

impl App {
    pub fn new() -> Self {
        Self {
            running: true,
            mode: AppMode::Normal,
            focus: Focus::Sidebar,
            user: None,
            teams: Vec::new(),
            chats: Vec::new(),
            messages: Vec::new(),
            rendered: Vec::new(),
            active: None,
            sidebar_index: 0,
            sidebar_items: Vec::new(),
            message_scroll: 0,
            selected_message: None,
            messages_next_link: None,
            loading_more: false,
            at_oldest_message: false,
            input_buffer: String::new(),
            input_cursor: 0,
            switcher_query: String::new(),
            switcher_index: 0,
            switcher_results: Vec::new(),
            status_message: None,
            loading: false,
            connected: false,
            shutting_down: false,
            startup_status: None,
            reply_context: None,
            edit_context: None,
            input_history: Vec::new(),
            history_index: None,
            history_stash: String::new(),
            collapsed_threads: HashSet::new(),
            reaction_index: 0,
            presence_index: 0,
            current_presence: None,
            unread: HashMap::new(),
            last_read: HashMap::new(),
            last_event_time: None,
            message_rows: Vec::new(),
            dirty: true,
            event_count: 0,
            total_messages_sent: 0,
            debug_lines: Vec::new(),
            debug_subs: Vec::new(),
            debug_sub_index: 0,
            previous_mode: None,
            area_sidebar: Rect::default(),
            area_messages: Rect::default(),
            area_input: Rect::default(),
            graph_client: None,
            newest_bottom: true,
            enable_images: true,
            sidebar_width: 24,
            image_picker: None,
            image_cache: HashMap::new(),
            config_path: String::new(),
            auth_user_code: None,
            auth_verification_uri: None,
            auth_error: None,
        }
    }

    /// Replace the loaded messages, rebuilding their derived bodies.
    pub fn set_messages(&mut self, msgs: Vec<Message>) {
        self.rendered = msgs.iter().map(RenderedBody::build).collect();
        self.messages = msgs;
        self.invalidate_message_indices();
    }

    /// Append a newly loaded page of messages.
    pub fn extend_messages(&mut self, msgs: Vec<Message>) {
        self.rendered.extend(msgs.iter().map(RenderedBody::build));
        self.messages.extend(msgs);
        self.invalidate_message_indices();
    }

    /// Replace the message with the same id, or insert a new one as the newest.
    ///
    /// Returns `false` when the message cannot be placed from its own content
    /// alone, so the caller can fall back to refetching the conversation. That
    /// covers a reply, which needs the thread ordering only a full page gives,
    /// and any message that is not newer than the newest one loaded — an edit
    /// or reaction on older history, which must not be hoisted to the top.
    #[must_use]
    pub fn upsert_message(&mut self, msg: Message) -> bool {
        if let Some(i) = self.messages.iter().position(|m| m.id == msg.id) {
            self.rendered[i] = RenderedBody::build(&msg);
            self.messages[i] = msg;
            return true;
        }
        if msg.reply_to_id.is_some() || !self.is_newest(&msg) {
            return false;
        }
        // The list is newest-first; the renderer flips it when newest_bottom.
        self.rendered.insert(0, RenderedBody::build(&msg));
        self.messages.insert(0, msg);
        // Every index at or after 0 just shifted by one. `selected_message`
        // names a message, not a slot, so follow it rather than letting the
        // user's next edit or delete land on its neighbour.
        if let Some(sel) = self.selected_message.as_mut() {
            *sel += 1;
        }
        self.invalidate_message_indices();
        true
    }

    /// Whether an unseen message belongs at the newest end of the loaded page.
    ///
    /// Without a timestamp on either side there is nothing to order by, so the
    /// message is treated as unplaceable rather than assumed newest.
    fn is_newest(&self, msg: &Message) -> bool {
        let Some(newest) = self.messages.first() else {
            return true; // nothing loaded yet, so anything is the newest
        };
        match (msg.created_date_time, newest.created_date_time) {
            (Some(new), Some(cur)) => new >= cur,
            _ => false,
        }
    }

    /// Drop the message at `index`, keeping the derived bodies aligned.
    pub fn remove_message(&mut self, index: usize) {
        self.messages.remove(index);
        self.rendered.remove(index);
        self.invalidate_message_indices();
    }

    /// Drop all loaded messages.
    pub fn clear_messages(&mut self) {
        self.messages.clear();
        self.rendered.clear();
        self.invalidate_message_indices();
    }

    /// Re-establish the invariants that indices into `messages` depend on.
    ///
    /// `message_rows` describes the frame last drawn, so it is stale the moment
    /// the list changes and must not resolve a click until the next render;
    /// `selected_message` must stay in range, or the next key press indexes past
    /// the end of a list that shrank under it.
    fn invalidate_message_indices(&mut self) {
        self.message_rows.clear();
        if let Some(sel) = self.selected_message {
            // No last slot means no list left to select in.
            self.selected_message = self.messages.len().checked_sub(1).map(|last| sel.min(last));
        }
    }

    /// The selected message's index, if one is selected and still in range.
    ///
    /// Every caller that indexes `messages` from the selection goes through
    /// this, so a selection that outlived the list it points into resolves to
    /// `None` rather than an out-of-bounds index.
    pub fn selected_index(&self) -> Option<usize> {
        self.selected_message.filter(|i| *i < self.messages.len())
    }

    /// Install a freshly fetched workspace and rebuild the sidebar.
    pub fn populate_workspace(&mut self, workspace: Workspace) {
        let (user, teams, chats) = workspace;
        self.user = Some(user);
        self.chats = chats;
        self.teams = teams
            .into_iter()
            .map(|(team, channels)| TeamNode {
                team,
                channels,
                collapsed: false,
            })
            .collect();
        self.rebuild_sidebar();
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

            self.sidebar_items
                .push(SidebarItem::TeamHeader { index: ti, name });

            if !team_node.collapsed {
                for channel in &team_node.channels {
                    let ch_name = channel
                        .display_name
                        .clone()
                        .unwrap_or_else(|| "unknown".into());

                    self.sidebar_items.push(SidebarItem::Channel {
                        team_id: team_node.team.id.clone(),
                        channel_id: channel.id.clone(),
                        name: ch_name,
                    });
                }
            }
        }

        if !self.chats.is_empty() {
            self.sidebar_items.push(SidebarItem::ChatSection);

            let names: Vec<String> = self
                .chats
                .iter()
                .enumerate()
                .map(|(ci, chat)| self.chat_name(chat, ci))
                .collect();

            for (chat, name) in self.chats.iter().zip(names) {
                self.sidebar_items.push(SidebarItem::Chat {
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
    pub fn select_sidebar_item(&mut self) -> Option<ConversationRef> {
        match self.sidebar_items.get(self.sidebar_index)? {
            SidebarItem::TeamHeader { .. } => {
                self.toggle_collapse();
                None
            }
            item => item.to_conversation(),
        }
    }

    /// Enter an overlay mode, remembering the mode to return to.
    pub fn open_overlay(&mut self, overlay: AppMode) {
        self.previous_mode = Some(self.mode.clone());
        self.mode = overlay;
    }

    /// Leave the current overlay, returning to whatever was underneath it.
    pub fn close_overlay(&mut self) {
        self.mode = self.previous_mode.take().unwrap_or(AppMode::Normal);
    }

    /// Insert a character at the cursor position.
    pub fn input_insert(&mut self, c: char) {
        self.input_buffer.insert(self.input_cursor, c);
        self.input_cursor += c.len_utf8();
    }

    /// Byte index of the char boundary before the cursor (or 0 at the start).
    fn prev_boundary(&self) -> usize {
        self.input_buffer[..self.input_cursor]
            .char_indices()
            .next_back()
            .map_or(0, |(i, _)| i)
    }

    /// Byte index of the char boundary after the cursor (or the end).
    fn next_boundary(&self) -> usize {
        self.input_buffer[self.input_cursor..]
            .char_indices()
            .nth(1)
            .map_or(self.input_buffer.len(), |(i, _)| self.input_cursor + i)
    }

    /// Delete character before cursor.
    pub fn input_backspace(&mut self) {
        let prev = self.prev_boundary();
        self.input_buffer.drain(prev..self.input_cursor);
        self.input_cursor = prev;
    }

    /// Delete character at cursor.
    pub fn input_delete(&mut self) {
        let next = self.next_boundary();
        self.input_buffer.drain(self.input_cursor..next);
    }

    /// Move cursor left.
    pub fn input_left(&mut self) {
        self.input_cursor = self.prev_boundary();
    }

    /// Move cursor right.
    pub fn input_right(&mut self) {
        self.input_cursor = self.next_boundary();
    }

    /// Move cursor one word left.
    pub fn input_word_left(&mut self) {
        if self.input_cursor == 0 {
            return;
        }
        let bytes = self.input_buffer.as_bytes();
        let mut pos = self.input_cursor;
        // Skip whitespace to the left.
        while pos > 0 && bytes[pos - 1].is_ascii_whitespace() {
            pos -= 1;
        }
        // Skip non-whitespace to the left.
        while pos > 0 && !bytes[pos - 1].is_ascii_whitespace() {
            pos -= 1;
        }
        self.input_cursor = pos;
    }

    /// Move cursor one word right.
    pub fn input_word_right(&mut self) {
        let len = self.input_buffer.len();
        if self.input_cursor >= len {
            return;
        }
        let bytes = self.input_buffer.as_bytes();
        let mut pos = self.input_cursor;
        // Skip non-whitespace to the right.
        while pos < len && !bytes[pos].is_ascii_whitespace() {
            pos += 1;
        }
        // Skip whitespace to the right.
        while pos < len && bytes[pos].is_ascii_whitespace() {
            pos += 1;
        }
        self.input_cursor = pos;
    }

    /// Navigate to previous entry in input history.
    pub fn history_prev(&mut self) {
        if self.input_history.is_empty() {
            return;
        }
        match self.history_index {
            None => {
                // Save current input as stash.
                self.history_stash = self.input_buffer.clone();
                let idx = self.input_history.len() - 1;
                self.history_index = Some(idx);
                self.input_buffer = self.input_history[idx].clone();
            }
            Some(idx) if idx > 0 => {
                let new_idx = idx - 1;
                self.history_index = Some(new_idx);
                self.input_buffer = self.input_history[new_idx].clone();
            }
            _ => {}
        }
        self.input_cursor = self.input_buffer.len();
    }

    /// Navigate to next entry in input history.
    pub fn history_next(&mut self) {
        if let Some(idx) = self.history_index {
            if idx + 1 < self.input_history.len() {
                let new_idx = idx + 1;
                self.history_index = Some(new_idx);
                self.input_buffer = self.input_history[new_idx].clone();
            } else {
                // Restore stashed input.
                self.history_index = None;
                self.input_buffer = std::mem::take(&mut self.history_stash);
            }
            self.input_cursor = self.input_buffer.len();
        }
    }

    /// Take the current input buffer content, add to history, and reset.
    pub fn take_input(&mut self) -> String {
        let text = self.input_buffer.clone();
        self.input_buffer.clear();
        self.input_cursor = 0;
        self.history_index = None;
        self.history_stash.clear();
        if !text.is_empty() {
            self.input_history.push(text.clone());
        }
        text
    }

    /// Display name for a chat: its topic, else the other members' names,
    /// else a positional fallback. `index` is the chat's position in `chats`.
    pub fn chat_name(&self, chat: &Chat, index: usize) -> String {
        if let Some(topic) = &chat.topic {
            return topic.clone();
        }
        let current_user_id = self.user.as_ref().map(|u| u.id.as_str());
        let names: Vec<_> = chat
            .members
            .iter()
            // Leave out the current user; a 1:1 chat should read as the other person.
            .filter(|m| match (current_user_id, m.user_id.as_deref()) {
                (Some(uid), Some(mid)) => uid != mid,
                _ => true,
            })
            .filter_map(|m| m.display_name.clone())
            .collect();

        if names.is_empty() {
            format!("Chat {}", index + 1)
        } else {
            names.join(", ")
        }
    }

    /// Display name for the conversation with `id` (a channel id or a chat id).
    ///
    /// The single source of truth for how a conversation is named, so the
    /// sidebar, the message-pane title and desktop notifications agree.
    pub fn conversation_name(&self, id: &str) -> Option<String> {
        for team_node in &self.teams {
            for ch in &team_node.channels {
                if ch.id == id {
                    return Some(format!(
                        "#{} - {}",
                        ch.display_name.as_deref().unwrap_or("unknown"),
                        team_node.team.display_name.as_deref().unwrap_or("unknown")
                    ));
                }
            }
        }
        self.chats
            .iter()
            .position(|c| c.id == id)
            .map(|i| self.chat_name(&self.chats[i], i))
    }

    /// Get the name of the current active conversation.
    pub fn active_name(&self) -> String {
        let Some(conv) = &self.active else {
            return "No conversation selected".into();
        };
        self.conversation_name(conv.id())
            .unwrap_or_else(|| match conv {
                ConversationRef::Channel { .. } => "Unknown Channel".into(),
                ConversationRef::Chat { .. } => "Unknown Chat".into(),
            })
    }

    /// Resolve the parent message ID for a given message index.
    /// If the message is a reply, returns its reply_to_id; otherwise returns its own id.
    pub fn resolve_parent_message_id(&self, index: usize) -> Option<String> {
        let msg = self.messages.get(index)?;
        Some(msg.reply_to_id.clone().unwrap_or_else(|| msg.id.clone()))
    }

    /// Toggle thread collapse for the message at the given index.
    pub fn toggle_thread_collapse(&mut self, msg_index: usize) {
        if let Some(parent_id) = self.resolve_parent_message_id(msg_index) {
            if !self.collapsed_threads.remove(&parent_id) {
                self.collapsed_threads.insert(parent_id);
            }
        }
    }

    /// Returns visible messages after applying thread collapse.
    /// Each item is (original_index, &Message, hidden_reply_count).
    pub fn visible_messages(&self) -> Vec<(usize, &Message, Option<usize>)> {
        let mut result = Vec::new();
        let mut i = 0;
        while i < self.messages.len() {
            let msg = &self.messages[i];

            if msg.reply_to_id.is_none() {
                // Top-level message — check if its thread is collapsed.
                let parent_id = &msg.id;
                if self.collapsed_threads.contains(parent_id) {
                    result.push((i, msg, None)); // parent message

                    // Collect all replies to this parent.
                    let mut reply_count: usize = 0;
                    let mut first_reply_idx = None;
                    let mut j = i + 1;
                    while j < self.messages.len() {
                        if self.messages[j].reply_to_id.as_deref() == Some(parent_id) {
                            if first_reply_idx.is_none() {
                                first_reply_idx = Some(j);
                            }
                            reply_count += 1;
                        } else if self.messages[j].reply_to_id.is_none() {
                            break;
                        }
                        j += 1;
                    }

                    if let Some(first_idx) = first_reply_idx {
                        let hidden = reply_count.saturating_sub(1);
                        result.push((
                            first_idx,
                            &self.messages[first_idx],
                            if hidden > 0 { Some(hidden) } else { None },
                        ));
                    }

                    i = j;
                    continue;
                }
            }

            result.push((i, msg, None));
            i += 1;
        }
        result
    }

    /// Scroll up (toward older messages) by the given number of lines.
    pub fn scroll_up(&mut self, lines: usize) {
        if self.newest_bottom {
            self.message_scroll = self.message_scroll.saturating_add(lines);
        } else {
            self.message_scroll = self.message_scroll.saturating_sub(lines);
        }
    }

    /// Scroll down (toward newer messages) by the given number of lines.
    pub fn scroll_down(&mut self, lines: usize) {
        if self.newest_bottom {
            self.message_scroll = self.message_scroll.saturating_sub(lines);
        } else {
            self.message_scroll = self.message_scroll.saturating_add(lines);
        }
    }

    /// Increment the unread count for a conversation and bump it to the top.
    pub fn mark_unread(&mut self, id: &str) {
        *self.unread.entry(id.to_string()).or_insert(0) += 1;
        self.bump_chat(id);
    }

    /// Move a chat to the front of the list (most recent activity) and rebuild sidebar.
    pub fn bump_chat(&mut self, chat_id: &str) {
        if let Some(pos) = self.chats.iter().position(|c| c.id == chat_id) {
            if pos != 0 {
                let chat = self.chats.remove(pos);
                self.chats.insert(0, chat);
                self.rebuild_sidebar();
            }
        }
    }

    /// Clear unread status for a conversation.
    pub fn clear_unread(&mut self, id: &str) {
        self.unread.remove(id);
    }

    /// Get the unread count for a conversation.
    pub fn unread_count(&self, id: &str) -> usize {
        self.unread.get(id).copied().unwrap_or(0)
    }

    /// Filter sidebar items by the current switcher query.
    pub fn update_switcher_results(&mut self) {
        let query = self.switcher_query.to_lowercase();
        self.switcher_results = self
            .sidebar_items
            .iter()
            .filter(|item| match item {
                SidebarItem::Channel { name, .. } | SidebarItem::Chat { name, .. } => {
                    query.is_empty() || name.to_lowercase().contains(&query)
                }
                _ => false,
            })
            .cloned()
            .collect();

        if self.switcher_results.is_empty() {
            self.switcher_index = 0;
        } else {
            self.switcher_index = self.switcher_index.min(self.switcher_results.len() - 1);
        }
    }

    /// Reset the switcher state and populate with all channels/chats.
    pub fn reset_switcher(&mut self) {
        self.switcher_query.clear();
        self.switcher_index = 0;
    }

    /// Graph resource path for the message at `index` in the open conversation.
    pub fn message_resource_path(&self, index: usize) -> Option<String> {
        let msg = self.messages.get(index)?;
        Some(
            self.active
                .as_ref()?
                .message_path(&msg.id, msg.reply_to_id.as_deref()),
        )
    }

    /// The message's body exactly as the message pane shows it.
    ///
    /// Yank uses this so what you copy is what you saw. It is a lossy rendering
    /// — block tags become newlines, list items gain bullets — so anything that
    /// writes the body back to Graph wants `message_text` instead.
    ///
    /// `Some("")` for a message with no body, which callers that treat empty as
    /// "nothing to do" must check for themselves.
    pub fn displayed_text(&self, index: usize) -> Option<&str> {
        self.rendered.get(index).map(|r| r.text.as_str())
    }

    /// The message's raw HTML body, for callers that need the markup: URL
    /// extraction, and editing, which sends what it is given straight back.
    pub fn message_text(&self, index: usize) -> Option<String> {
        let msg = self.messages.get(index)?;
        msg.body.as_ref().and_then(|b| b.content.clone())
    }

    /// Check if the current user sent the message at the given index.
    pub fn is_own_message(&self, msg: &trams_api::models::Message) -> bool {
        let (Some(user), Some(from)) = (&self.user, &msg.from) else {
            return false;
        };
        from.user.as_ref().and_then(|u| u.id.as_deref()) == Some(user.id.as_str())
    }

    /// Return the conversation for the currently selected switcher result.
    pub fn select_switcher_item(&self) -> Option<ConversationRef> {
        self.switcher_results
            .get(self.switcher_index)?
            .to_conversation()
    }

    /// Update the last-read timestamp for a conversation to the latest message time.
    pub fn update_last_read(&mut self, conversation_id: &str) {
        let latest = self
            .messages
            .iter()
            .filter_map(|m| m.created_date_time)
            .max();
        if let Some(ts) = latest {
            self.last_read.insert(conversation_id.to_string(), ts);
        }
    }

    /// Get the path for persisting read state.
    fn read_state_path() -> Option<PathBuf> {
        dirs::cache_dir().map(|d| d.join("trams").join("read_state.json"))
    }

    /// Load persisted read state from disk.
    pub fn load_read_state(&mut self) {
        let Some(path) = Self::read_state_path() else {
            return;
        };
        if let Ok(data) = std::fs::read_to_string(&path) {
            if let Ok(state) = serde_json::from_str::<HashMap<String, DateTime<Utc>>>(&data) {
                self.last_read = state;
            }
        }
    }

    /// Persist read state to disk.
    pub fn save_read_state(&self) {
        let Some(path) = Self::read_state_path() else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(data) = serde_json::to_string(&self.last_read) {
            let _ = std::fs::write(&path, data);
        }
    }
}
