//! A reference to a conversation, and the Graph paths derived from it.
//!
//! Channels and chats differ only in how their resources are addressed. Keeping
//! that difference here means callers ask for "this conversation's messages"
//! rather than assembling `/teams/{id}/channels/{id}/messages` themselves.

use crate::models::Message;
use crate::subscriptions::SubscriptionTarget;

/// Which conversation an operation applies to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConversationRef {
    Channel { team_id: String, channel_id: String },
    Chat { chat_id: String },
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

    /// The webhook subscription that delivers this conversation's messages.
    pub fn subscription_target(&self) -> SubscriptionTarget {
        match self {
            Self::Channel {
                team_id,
                channel_id,
            } => SubscriptionTarget::ChannelMessages {
                team_id: team_id.clone(),
                channel_id: channel_id.clone(),
            },
            Self::Chat { chat_id } => SubscriptionTarget::ChatMessages {
                chat_id: chat_id.clone(),
            },
        }
    }
}

impl crate::GraphClient {
    /// Fetch the newest page of a conversation's messages.
    pub async fn list_messages(
        &self,
        conv: &ConversationRef,
    ) -> crate::Result<(Vec<Message>, Option<String>)> {
        match conv {
            ConversationRef::Channel {
                team_id,
                channel_id,
            } => self.list_channel_messages(team_id, channel_id).await,
            ConversationRef::Chat { chat_id } => self.list_chat_messages(chat_id).await,
        }
    }

    /// Post a new message to a conversation.
    pub async fn send_message(
        &self,
        conv: &ConversationRef,
        content: &str,
    ) -> crate::Result<Message> {
        match conv {
            ConversationRef::Channel {
                team_id,
                channel_id,
            } => {
                self.send_channel_message(team_id, channel_id, content)
                    .await
            }
            ConversationRef::Chat { chat_id } => self.send_chat_message(chat_id, content).await,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ConversationRef;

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
        assert_eq!(c.id(), "c1");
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
    }
}
