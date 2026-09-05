//! A reference to a conversation, and the Graph paths derived from it.
//!
//! Channels and chats differ only in how their resources are addressed. Keeping
//! that difference here means callers ask for "this conversation's messages"
//! rather than assembling `/teams/{id}/channels/{id}/messages` themselves.

use serde::{Deserialize, Serialize};

use crate::models::Message;
use crate::subscriptions::SubscriptionTarget;

/// Which conversation an operation applies to.
///
/// Serialized in a typed form (`kind` plus the ids it actually needs) so
/// captured fixtures round-trip through the same type the app addresses Graph
/// with.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum ConversationRef {
    Channel { team_id: String, channel_id: String },
    Chat { chat_id: String },
}

/// A change notification resolved to the message it actually names.
///
/// Parsing rather than string-rewriting is what lets the caller check that a
/// notification belongs to the conversation on screen before fetching it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotificationTarget {
    pub conv: ConversationRef,
    pub message_id: String,
    /// Parent message, for a channel reply.
    pub reply_to: Option<String>,
}

impl ConversationRef {
    pub fn channel(team_id: impl Into<String>, channel_id: impl Into<String>) -> Self {
        Self::Channel {
            team_id: team_id.into(),
            channel_id: channel_id.into(),
        }
    }

    pub fn chat(chat_id: impl Into<String>) -> Self {
        Self::Chat {
            chat_id: chat_id.into(),
        }
    }

    /// The id that keys unread counts and read state.
    pub fn id(&self) -> &str {
        match self {
            Self::Channel { channel_id, .. } => channel_id,
            Self::Chat { chat_id } => chat_id,
        }
    }

    /// Short label for listings and logs, e.g. "channel".
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Channel { .. } => "channel",
            Self::Chat { .. } => "chat",
        }
    }

    /// Path of this conversation's message collection.
    pub fn messages_path(&self) -> String {
        match self {
            Self::Channel {
                team_id,
                channel_id,
            } => format!("/teams/{team_id}/channels/{channel_id}/messages"),
            Self::Chat { chat_id } => format!("/chats/{chat_id}/messages"),
        }
    }

    /// Path of a single message, addressing it as a reply when `reply_to` is set.
    ///
    /// Channel replies live under their parent; chats have no reply resource.
    pub fn message_path(&self, message_id: &str, reply_to: Option<&str>) -> String {
        let base = self.messages_path();
        match (self, reply_to) {
            (Self::Channel { .. }, Some(parent)) => {
                format!("{base}/{parent}/replies/{message_id}")
            }
            _ => format!("{base}/{message_id}"),
        }
    }

    /// Path of a channel message's reply collection.
    pub fn replies_path(&self, message_id: &str) -> String {
        format!("{}/{message_id}/replies", self.messages_path())
    }

    /// The webhook subscription that delivers this conversation's messages.
    pub fn subscription_target(&self) -> SubscriptionTarget {
        SubscriptionTarget::Conversation(self.clone())
    }
}

impl NotificationTarget {
    /// Parse a change notification's `resource` into the message it names.
    ///
    /// Notifications address resources in OData form —
    /// `chats('19:x')/messages('42')` — so the conversation and the message id
    /// are both recoverable. Returns `None` for anything that is not a single
    /// message: a `/me/chats` notification names a *chat*, not a message, and
    /// fetching it as one yields a `Message` that deserializes from the chat's
    /// own JSON. Callers fall back to a full reload instead.
    pub fn parse(resource: &str) -> Option<Self> {
        let segments: Vec<(&str, Option<String>)> = resource
            .trim_matches('/')
            .split('/')
            .map(parse_segment)
            .collect();

        let named = |i: usize, name: &str| -> Option<String> {
            let (seg_name, key) = segments.get(i)?;
            (*seg_name == name).then_some(key.clone()).flatten()
        };

        match segments.len() {
            // chats('c')/messages('m')
            2 => Some(Self {
                conv: ConversationRef::chat(named(0, "chats")?),
                message_id: named(1, "messages")?,
                reply_to: None,
            }),
            // teams('t')/channels('c')/messages('m')
            3 => Some(Self {
                conv: ConversationRef::channel(named(0, "teams")?, named(1, "channels")?),
                message_id: named(2, "messages")?,
                reply_to: None,
            }),
            // teams('t')/channels('c')/messages('p')/replies('m')
            4 => Some(Self {
                conv: ConversationRef::channel(named(0, "teams")?, named(1, "channels")?),
                message_id: named(3, "replies")?,
                reply_to: Some(named(2, "messages")?),
            }),
            _ => None,
        }
    }

    /// REST path of the message this notification names.
    pub fn message_path(&self) -> String {
        self.conv
            .message_path(&self.message_id, self.reply_to.as_deref())
    }
}

/// Split one OData path segment into its name and unescaped key.
///
/// `messages('1:2')` -> `("messages", Some("1:2"))`, and OData's doubled
/// apostrophe escape (`'it''s'`) collapses back to a single quote.
fn parse_segment(segment: &str) -> (&str, Option<String>) {
    let Some((name, rest)) = segment.split_once('(') else {
        return (segment, None);
    };
    let Some(key) = rest.strip_suffix(')') else {
        return (segment, None);
    };
    let key = key
        .strip_prefix('\'')
        .and_then(|k| k.strip_suffix('\''))
        .unwrap_or(key);
    (name, Some(key.replace("''", "'")))
}

impl crate::GraphClient {
    /// Fetch the newest page of a conversation's messages.
    ///
    /// Returns `(messages, next_link)` for pagination. Channel messages are
    /// flattened so replies follow their parent; that is the identity for chat
    /// messages, which carry no replies.
    pub async fn list_messages(
        &self,
        conv: &ConversationRef,
    ) -> crate::Result<(Vec<Message>, Option<String>)> {
        let query = match conv {
            ConversationRef::Channel { .. } => "?$top=50&$expand=replies",
            ConversationRef::Chat { .. } => "?$top=50",
        };
        let resp: crate::models::GraphResponse<Message> = self
            .get(&format!("{}{query}", conv.messages_path()))
            .await?;
        let next_link = resp.next_link;
        Ok((Self::flatten_channel_messages(resp.value), next_link))
    }

    /// Post a new message to a conversation.
    pub async fn send_message(
        &self,
        conv: &ConversationRef,
        content: &str,
    ) -> crate::Result<Message> {
        self.post_text_message(&conv.messages_path(), content).await
    }

    /// Post a reply to a channel message's thread.
    pub async fn send_reply(
        &self,
        conv: &ConversationRef,
        message_id: &str,
        content: &str,
    ) -> crate::Result<Message> {
        self.post_text_message(&conv.replies_path(message_id), content)
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::{ConversationRef, NotificationTarget};

    #[test]
    fn channel_paths() {
        let c = ConversationRef::channel("t1", "c1");
        assert_eq!(c.messages_path(), "/teams/t1/channels/c1/messages");
        assert_eq!(
            c.message_path("m1", None),
            "/teams/t1/channels/c1/messages/m1"
        );
        assert_eq!(
            c.message_path("m2", Some("m1")),
            "/teams/t1/channels/c1/messages/m1/replies/m2"
        );
        assert_eq!(
            c.replies_path("m1"),
            "/teams/t1/channels/c1/messages/m1/replies"
        );
        assert_eq!(c.id(), "c1");
        assert_eq!(c.kind(), "channel");
    }

    #[test]
    fn chat_paths() {
        let c = ConversationRef::chat("19:abc@thread.v2");
        assert_eq!(c.messages_path(), "/chats/19:abc@thread.v2/messages");
        assert_eq!(
            c.message_path("m1", None),
            "/chats/19:abc@thread.v2/messages/m1"
        );
        // Chats have no reply resource: a reply is addressed like any message.
        assert_eq!(
            c.message_path("m2", Some("m1")),
            "/chats/19:abc@thread.v2/messages/m2"
        );
        assert_eq!(c.id(), "19:abc@thread.v2");
        assert_eq!(c.kind(), "chat");
    }

    #[test]
    fn parses_a_chat_message_notification() {
        let t = NotificationTarget::parse("chats('19:abc@thread.v2')/messages('17')").unwrap();
        assert_eq!(t.conv, ConversationRef::chat("19:abc@thread.v2"));
        assert_eq!(t.message_id, "17");
        assert_eq!(t.reply_to, None);
        assert_eq!(t.message_path(), "/chats/19:abc@thread.v2/messages/17");
    }

    #[test]
    fn parses_a_channel_message_and_reply_notification() {
        let t = NotificationTarget::parse("teams('t1')/channels('c1')/messages('m1')").unwrap();
        assert_eq!(t.conv, ConversationRef::channel("t1", "c1"));
        assert_eq!(t.message_id, "m1");

        let r =
            NotificationTarget::parse("teams('t1')/channels('c1')/messages('m1')/replies('m2')")
                .unwrap();
        assert_eq!(r.message_id, "m2");
        assert_eq!(r.reply_to.as_deref(), Some("m1"));
        assert_eq!(
            r.message_path(),
            "/teams/t1/channels/c1/messages/m1/replies/m2"
        );
    }

    #[test]
    fn rejects_resources_that_are_not_a_single_message() {
        // A /me/chats notification names the chat itself, not a message. Fetching
        // it as a Message would succeed (Message needs only `id`) and splice a
        // phantom entry, so it must not parse.
        assert_eq!(NotificationTarget::parse("chats('19:abc@thread.v2')"), None);
        assert_eq!(
            NotificationTarget::parse("teams('t1')/channels('c1')"),
            None
        );
        assert_eq!(NotificationTarget::parse("me/chats"), None);
        assert_eq!(NotificationTarget::parse(""), None);
        assert_eq!(NotificationTarget::parse("chats('c')/members('m')"), None);
    }

    #[test]
    fn unescapes_odata_keys() {
        // A doubled apostrophe is OData's escape for one apostrophe, and only a
        // matched pair of wrapping quotes is stripped.
        let t = NotificationTarget::parse("chats('it''s')/messages('m')").unwrap();
        assert_eq!(t.conv, ConversationRef::chat("it's"));

        // A key containing a paren must not be truncated at it.
        let t = NotificationTarget::parse("chats('c')/messages('m)x')").unwrap();
        assert_eq!(t.message_id, "m)x");
    }

    #[test]
    fn conversation_ref_round_trips_through_serde() {
        for conv in [
            ConversationRef::channel("t1", "c1"),
            ConversationRef::chat("19:abc@thread.v2"),
        ] {
            let json = serde_json::to_string(&conv).unwrap();
            assert_eq!(
                serde_json::from_str::<ConversationRef>(&json).unwrap(),
                conv
            );
        }
    }
}
