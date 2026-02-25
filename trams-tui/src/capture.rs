use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use trams_api::models::{Channel, Chat, Message, Team, User};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CapturedTeamNode {
    pub team: Team,
    pub channels: Vec<Channel>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CapturedConversation {
    pub kind: String,
    pub id: String,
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

    /// Return a mapped ID like `{prefix}-{NNNN}`, creating a new one if unseen.
    fn id(&mut self, prefix: &str, original: &str) -> String {
        if let Some(mapped) = self.map.get(original) {
            return mapped.clone();
        }
        let counter = self.counters.entry(prefix.to_string()).or_insert(0);
        *counter += 1;
        let replacement = format!("{prefix}-{:04}", *counter);
        self.map.insert(original.to_string(), replacement.clone());
        replacement
    }

    /// Return a mapped name like `{Prefix} {N}`.
    fn name(&mut self, prefix: &str, original: &str) -> String {
        if let Some(mapped) = self.map.get(original) {
            return mapped.clone();
        }
        let counter_key = format!("{prefix}_name");
        let counter = self.counters.entry(counter_key).or_insert(0);
        *counter += 1;
        let replacement = format!("{prefix} {}", *counter);
        self.map.insert(original.to_string(), replacement.clone());
        replacement
    }

    /// Return a mapped email like `userN@example.com`.
    fn email(&mut self, original: &str) -> String {
        if let Some(mapped) = self.map.get(original) {
            return mapped.clone();
        }
        let counter = self.counters.entry("email".to_string()).or_insert(0);
        *counter += 1;
        let replacement = format!("user{}@example.com", *counter);
        self.map.insert(original.to_string(), replacement.clone());
        replacement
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

    fn anonymize_message(&mut self, msg: &mut Message, msg_counter: &mut usize) {
        msg.id = self.id("msg", &msg.id);
        if let Some(ref id) = msg.reply_to_id {
            msg.reply_to_id = Some(self.id("msg", id));
        }

        if let Some(ref mut from) = msg.from {
            if let Some(ref mut user) = from.user {
                if let Some(ref id) = user.id {
                    user.id = Some(self.id("user", id));
                }
                if let Some(ref name) = user.display_name {
                    user.display_name = Some(self.name("User", name));
                }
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
                    if let Some(ref id) = user.id {
                        user.id = Some(self.id("user", id));
                    }
                    if let Some(ref name) = user.display_name {
                        let anon = self.name("User", name);
                        user.display_name = Some(anon.clone());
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
                    if let Some(ref id) = user.id {
                        user.id = Some(self.id("user", id));
                    }
                    if let Some(ref name) = user.display_name {
                        user.display_name = Some(self.name("User", name));
                    }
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
        // Remap the conversation ID (which may be "team_id:channel_id" or a chat ID).
        match conv.kind.as_str() {
            "channel" => {
                if let Some((team_id, channel_id)) = conv.id.split_once(':') {
                    let anon_team = anon.id("team", team_id);
                    let anon_channel = anon.id("channel", channel_id);
                    conv.id = format!("{anon_team}:{anon_channel}");
                }
            }
            "chat" => {
                conv.id = anon.id("chat", &conv.id);
            }
            _ => {}
        }

        // Anonymize conversation name using the appropriate prefix.
        let prefix = match conv.kind.as_str() {
            "channel" => "Channel",
            "chat" => "Chat",
            _ => "Conv",
        };
        conv.name = anon.name(prefix, &conv.name);

        for msg in &mut conv.messages {
            anon.anonymize_message(msg, &mut msg_counter);
        }
    }
}
