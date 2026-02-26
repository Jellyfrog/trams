use serde::Serialize;

use crate::client::GraphClient;
use crate::error::Result;
use crate::models::{GraphResponse, Message};

#[derive(Serialize)]
struct SendMessage {
    body: SendMessageBody,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SendMessageBody {
    content_type: &'static str,
    content: String,
}

/// Message operations for channels and chats.
impl GraphClient {
    /// List recent messages in a team channel, including thread replies.
    /// Returns `(messages, next_link)` for pagination.
    pub async fn list_channel_messages(
        &self,
        team_id: &str,
        channel_id: &str,
    ) -> Result<(Vec<Message>, Option<String>)> {
        let resp: GraphResponse<Message> = self
            .get(&format!(
                "/teams/{team_id}/channels/{channel_id}/messages?$top=50&$expand=replies"
            ))
            .await?;

        let next_link = resp.next_link;
        Ok((Self::flatten_channel_messages(resp.value), next_link))
    }

    /// Load the next page of channel messages using a pagination link.
    pub async fn load_more_channel_messages(
        &self,
        next_link: &str,
    ) -> Result<(Vec<Message>, Option<String>)> {
        let resp: GraphResponse<Message> = self.get(next_link).await?;
        let next_link = resp.next_link;
        Ok((Self::flatten_channel_messages(resp.value), next_link))
    }

    /// Flatten: each top-level message followed by its replies sorted by time.
    fn flatten_channel_messages(messages: Vec<Message>) -> Vec<Message> {
        let mut all_messages = Vec::with_capacity(messages.len());
        for mut msg in messages {
            let mut replies = std::mem::take(&mut msg.replies);
            all_messages.push(msg);
            if !replies.is_empty() {
                replies.sort_by_key(|r| r.created_date_time);
                all_messages.extend(replies);
            }
        }
        all_messages
    }

    /// List replies to a specific channel message.
    pub async fn list_message_replies(
        &self,
        team_id: &str,
        channel_id: &str,
        message_id: &str,
    ) -> Result<Vec<Message>> {
        self.get_all_pages(&format!(
            "/teams/{team_id}/channels/{channel_id}/messages/{message_id}/replies"
        ))
        .await
    }

    /// Send a reply to a channel message thread.
    pub async fn send_channel_reply(
        &self,
        team_id: &str,
        channel_id: &str,
        message_id: &str,
        content: &str,
    ) -> Result<Message> {
        let body = SendMessage {
            body: SendMessageBody {
                content_type: "text",
                content: content.to_string(),
            },
        };

        self.post(
            &format!("/teams/{team_id}/channels/{channel_id}/messages/{message_id}/replies"),
            &body,
        )
        .await
    }

    /// Send a message to a team channel.
    pub async fn send_channel_message(
        &self,
        team_id: &str,
        channel_id: &str,
        content: &str,
    ) -> Result<Message> {
        let body = SendMessage {
            body: SendMessageBody {
                content_type: "text",
                content: content.to_string(),
            },
        };

        self.post(
            &format!("/teams/{team_id}/channels/{channel_id}/messages"),
            &body,
        )
        .await
    }

    /// List recent messages in a chat.
    /// Returns `(messages, next_link)` for pagination.
    pub async fn list_chat_messages(
        &self,
        chat_id: &str,
    ) -> Result<(Vec<Message>, Option<String>)> {
        let resp: GraphResponse<Message> = self
            .get(&format!("/chats/{chat_id}/messages?$top=50"))
            .await?;
        Ok((resp.value, resp.next_link))
    }

    /// Load the next page of chat messages using a pagination link.
    pub async fn load_more_chat_messages(
        &self,
        next_link: &str,
    ) -> Result<(Vec<Message>, Option<String>)> {
        let resp: GraphResponse<Message> = self.get(next_link).await?;
        Ok((resp.value, resp.next_link))
    }

    /// Send a message to a chat.
    pub async fn send_chat_message(&self, chat_id: &str, content: &str) -> Result<Message> {
        let body = SendMessage {
            body: SendMessageBody {
                content_type: "text",
                content: content.to_string(),
            },
        };

        self.post(&format!("/chats/{chat_id}/messages"), &body)
            .await
    }

    /// Set a reaction on a message. `resource_path` is the full path to the message
    /// (e.g. `/teams/{id}/channels/{id}/messages/{id}` or `/chats/{id}/messages/{id}`).
    pub async fn set_reaction(&self, resource_path: &str, reaction_type: &str) -> Result<()> {
        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        struct ReactionBody {
            reaction_type: String,
        }

        self.post_no_content(
            &format!("{resource_path}/setReaction"),
            &ReactionBody {
                reaction_type: reaction_type.to_string(),
            },
        )
        .await
    }

    /// Remove a reaction from a message.
    pub async fn unset_reaction(&self, resource_path: &str, reaction_type: &str) -> Result<()> {
        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        struct ReactionBody {
            reaction_type: String,
        }

        self.post_no_content(
            &format!("{resource_path}/unsetReaction"),
            &ReactionBody {
                reaction_type: reaction_type.to_string(),
            },
        )
        .await
    }

    /// Edit a message. `resource_path` is the full path to the message
    /// (e.g. `/teams/{id}/channels/{id}/messages/{id}` or `/chats/{id}/messages/{id}`).
    pub async fn edit_message(&self, resource_path: &str, content: &str) -> Result<()> {
        let body = SendMessage {
            body: SendMessageBody {
                content_type: "text",
                content: content.to_string(),
            },
        };

        self.patch_no_content(resource_path, &body).await
    }

    /// Soft-delete a message. `resource_path` is the full path to the message.
    pub async fn delete_message(&self, resource_path: &str) -> Result<()> {
        self.delete(resource_path).await
    }
}
