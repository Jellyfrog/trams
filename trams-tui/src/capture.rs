use std::collections::HashMap;

use ratatui::backend::TestBackend;
use ratatui::Terminal;
use serde::{Deserialize, Serialize};
use trams_api::models::{Channel, Chat, Message, Team, User, UserIdentity};
use trams_api::ConversationRef;

use crate::app::{ActiveConversation, App, AppMode, Focus, TeamNode};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CapturedTeamNode {
    pub team: Team,
    pub channels: Vec<Channel>,
}

/// Which conversation a captured entry holds messages for.
///
/// Serialized in a typed form (`kind` plus the ids it actually needs). The
/// older shape, which packed a channel's two ids into `id: "{team}:{channel}"`,
/// still deserializes so fixtures captured before this change keep working.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum CapturedTarget {
    Channel { team_id: String, channel_id: String },
    Chat { chat_id: String },
}

impl CapturedTarget {
    pub fn from_conversation(conv: &ConversationRef) -> Self {
        match conv {
            ConversationRef::Channel {
                team_id,
                channel_id,
            } => Self::Channel {
                team_id: team_id.clone(),
                channel_id: channel_id.clone(),
            },
            ConversationRef::Chat { chat_id } => Self::Chat {
                chat_id: chat_id.clone(),
            },
        }
    }

    /// Short label for listings, e.g. "channel".
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Channel { .. } => "channel",
            Self::Chat { .. } => "chat",
        }
    }

    pub fn to_conversation(&self) -> ConversationRef {
        match self {
            Self::Channel {
                team_id,
                channel_id,
            } => ConversationRef::channel(team_id, channel_id),
            Self::Chat { chat_id } => ConversationRef::chat(chat_id),
        }
    }
}

impl<'de> Deserialize<'de> for CapturedTarget {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        /// Accepts both the typed fields and the legacy `id` field.
        #[derive(Deserialize)]
        struct Repr {
            kind: String,
            id: Option<String>,
            team_id: Option<String>,
            channel_id: Option<String>,
            chat_id: Option<String>,
        }

        let repr = Repr::deserialize(deserializer)?;
        match repr.kind.as_str() {
            "channel" => match (repr.team_id, repr.channel_id) {
                (Some(team_id), Some(channel_id)) => Ok(Self::Channel {
                    team_id,
                    channel_id,
                }),
                _ => {
                    // Legacy: both ids packed into "{team_id}:{channel_id}".
                    let packed = repr.id.ok_or_else(|| {
                        serde::de::Error::custom("channel needs team_id/channel_id or id")
                    })?;
                    let (team_id, channel_id) = packed.split_once(':').ok_or_else(|| {
                        serde::de::Error::custom(format!("malformed channel id {packed:?}"))
                    })?;
                    Ok(Self::Channel {
                        team_id: team_id.to_string(),
                        channel_id: channel_id.to_string(),
                    })
                }
            },
            "chat" => repr
                .chat_id
                .or(repr.id)
                .map(|chat_id| Self::Chat { chat_id })
                .ok_or_else(|| serde::de::Error::custom("chat needs chat_id or id")),
            other => Err(serde::de::Error::custom(format!(
                "unknown conversation kind {other:?}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CapturedConversation {
    #[serde(flatten)]
    pub target: CapturedTarget,
    pub name: String,
    pub messages: Vec<Message>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CapturedState {
    pub user: User,
    pub teams: Vec<CapturedTeamNode>,
    pub chats: Vec<Chat>,
    pub conversations: Vec<CapturedConversation>,
}

impl CapturedConversation {
    /// The conversation this entry points at.
    pub fn to_conversation(&self) -> ActiveConversation {
        match self.target.to_conversation() {
            ConversationRef::Channel {
                team_id,
                channel_id,
            } => ActiveConversation::Channel {
                team_id,
                channel_id,
            },
            ConversationRef::Chat { chat_id } => ActiveConversation::Chat { chat_id },
        }
    }
}

impl CapturedState {
    /// Rebuild the `App` this capture was taken from, opened on one conversation.
    ///
    /// An out-of-range `conversation_idx` leaves the app with no active conversation.
    pub fn into_app(self, conversation_idx: usize) -> App {
        let mut app = App::new();
        app.user = Some(self.user);
        app.mode = AppMode::Normal;
        app.focus = Focus::Sidebar;
        app.connected = true;
        app.enable_images = false;

        app.teams = self
            .teams
            .into_iter()
            .map(|node| {
                // `team_id` isn't part of the Graph payload, so restore it here.
                let mut channels = node.channels;
                for ch in &mut channels {
                    ch.team_id = node.team.id.clone();
                }
                TeamNode {
                    team: node.team,
                    channels,
                    collapsed: false,
                }
            })
            .collect();

        app.chats = self.chats;
        app.rebuild_sidebar();

        if let Some(conv) = self.conversations.get(conversation_idx) {
            app.set_messages(conv.messages.clone());
            app.active = conv.to_conversation();
        }

        app
    }
}

/// Draw `app` into an off-screen buffer and return its lines, right-trimmed.
pub fn render_to_lines(app: &mut App, width: u16, height: u16) -> Vec<String> {
    let backend = TestBackend::new(width, height);
    let mut terminal = Terminal::new(backend).expect("Failed to create terminal");

    terminal
        .draw(|frame| crate::ui::render(frame, app))
        .expect("Failed to render");

    let buffer = terminal.backend().buffer();
    (0..buffer.area.height)
        .map(|y| {
            let mut line = String::new();
            for x in 0..buffer.area.width {
                line.push_str(buffer[(x, y)].symbol());
            }
            line.trim_end().to_string()
        })
        .collect()
}

struct Anonymizer {
    map: HashMap<String, String>,
    counters: HashMap<String, usize>,
}

impl Anonymizer {
    fn new() -> Self {
        Self {
            map: HashMap::new(),
            counters: HashMap::new(),
        }
    }

    /// Return the replacement for `original`, minting one from `fmt` if unseen.
    /// `counter_key` selects which counter the new value is numbered from.
    fn mapped(
        &mut self,
        counter_key: &str,
        original: &str,
        fmt: impl Fn(usize) -> String,
    ) -> String {
        if let Some(mapped) = self.map.get(original) {
            return mapped.clone();
        }
        let counter = self.counters.entry(counter_key.to_string()).or_insert(0);
        *counter += 1;
        let replacement = fmt(*counter);
        self.map.insert(original.to_string(), replacement.clone());
        replacement
    }

    /// Return a mapped ID like `{prefix}-{NNNN}`, creating a new one if unseen.
    fn id(&mut self, prefix: &str, original: &str) -> String {
        self.mapped(prefix, original, |n| format!("{prefix}-{n:04}"))
    }

    /// Return a mapped name like `{Prefix} {N}`.
    fn name(&mut self, prefix: &str, original: &str) -> String {
        self.mapped(&format!("{prefix}_name"), original, |n| {
            format!("{prefix} {n}")
        })
    }

    /// Return a mapped email like `userN@example.com`.
    fn email(&mut self, original: &str) -> String {
        self.mapped("email", original, |n| format!("user{n}@example.com"))
    }

    fn anonymize_user(&mut self, user: &mut User) {
        user.id = self.id("user", &user.id);
        if let Some(ref name) = user.display_name {
            user.display_name = Some(self.name("User", name));
        }
        if let Some(ref upn) = user.user_principal_name {
            user.user_principal_name = Some(self.email(upn));
        }
        if let Some(ref mail) = user.mail {
            user.mail = Some(self.email(mail));
        }
    }

    /// Scrub a user identity in place, returning its new display name if it had one.
    ///
    /// The single place the user id/name mapping is applied, so every identity
    /// in a fixture scrambles consistently.
    fn anonymize_identity(&mut self, user: &mut UserIdentity) -> Option<String> {
        if let Some(ref id) = user.id {
            user.id = Some(self.id("user", id));
        }
        let anon = user.display_name.as_ref().map(|n| self.name("User", n));
        if let Some(ref name) = anon {
            user.display_name = Some(name.clone());
        }
        anon
    }

    fn anonymize_message(&mut self, msg: &mut Message, msg_counter: &mut usize) {
        msg.id = self.id("msg", &msg.id);
        if let Some(ref id) = msg.reply_to_id {
            msg.reply_to_id = Some(self.id("msg", id));
        }

        if let Some(ref mut from) = msg.from {
            if let Some(ref mut user) = from.user {
                self.anonymize_identity(user);
            }
            if let Some(ref mut app) = from.application {
                if let Some(ref id) = app.id {
                    app.id = Some(self.id("app", id));
                }
                if let Some(ref name) = app.display_name {
                    app.display_name = Some(self.name("App", name));
                }
            }
        }

        *msg_counter += 1;
        if let Some(ref mut body) = msg.body {
            body.content = Some(format!("Message {}", *msg_counter));
        }

        if msg.subject.is_some() {
            msg.subject = Some(format!("Subject {}", *msg_counter));
        }

        for mention in &mut msg.mentions {
            if let Some(ref mut entity) = mention.mentioned {
                if let Some(ref mut user) = entity.user {
                    if let Some(anon) = self.anonymize_identity(user) {
                        mention.mention_text = Some(anon);
                    }
                }
            }
        }

        for (i, att) in msg.attachments.iter_mut().enumerate() {
            if let Some(ref id) = att.id {
                att.id = Some(self.id("att", id));
            }
            let n = i + 1;
            att.name = Some(format!("file-{n}.dat"));
            att.content = None;
            att.content_url = Some(format!("https://example.com/file-{n}"));
        }

        for reaction in &mut msg.reactions {
            if let Some(ref mut identity_set) = reaction.user {
                if let Some(ref mut user) = identity_set.user {
                    self.anonymize_identity(user);
                }
            }
        }

        for reply in &mut msg.replies {
            self.anonymize_message(reply, msg_counter);
        }
    }
}

/// Anonymize all PII in a `CapturedState` in-place, using deterministic mappings
/// so cross-references stay consistent.
pub fn anonymize(state: &mut CapturedState) {
    let mut anon = Anonymizer::new();
    let mut msg_counter: usize = 0;

    // Anonymize the current user.
    anon.anonymize_user(&mut state.user);

    // Anonymize teams and channels.
    for node in &mut state.teams {
        node.team.id = anon.id("team", &node.team.id);
        if let Some(ref name) = node.team.display_name {
            node.team.display_name = Some(anon.name("Team", name));
        }
        node.team.description = None;

        for ch in &mut node.channels {
            ch.id = anon.id("channel", &ch.id);
            if let Some(ref name) = ch.display_name {
                ch.display_name = Some(anon.name("Channel", name));
            }
            ch.description = None;
        }
    }

    // Anonymize chats and their members.
    for chat in &mut state.chats {
        chat.id = anon.id("chat", &chat.id);
        if let Some(ref topic) = chat.topic {
            chat.topic = Some(anon.name("Chat", topic));
        }
        for member in &mut chat.members {
            if let Some(ref id) = member.id {
                member.id = Some(anon.id("user", id));
            }
            if let Some(ref name) = member.display_name {
                member.display_name = Some(anon.name("User", name));
            }
            if let Some(ref uid) = member.user_id {
                member.user_id = Some(anon.id("user", uid));
            }
            if let Some(ref email) = member.email {
                member.email = Some(anon.email(email));
            }
        }
    }

    // Anonymize conversations.
    for conv in &mut state.conversations {
        let prefix = match &mut conv.target {
            CapturedTarget::Channel {
                team_id,
                channel_id,
            } => {
                *team_id = anon.id("team", team_id);
                *channel_id = anon.id("channel", channel_id);
                "Channel"
            }
            CapturedTarget::Chat { chat_id } => {
                *chat_id = anon.id("chat", chat_id);
                "Chat"
            }
        };
        conv.name = anon.name(prefix, &conv.name);

        for msg in &mut conv.messages {
            anon.anonymize_message(msg, &mut msg_counter);
        }
    }
}
