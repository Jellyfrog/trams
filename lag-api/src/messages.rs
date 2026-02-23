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
    pub async fn list_channel_messages(
        &self,
        team_id: &str,
        channel_id: &str,
    ) -> Result<Vec<Message>> {
        let resp: GraphResponse<Message> = self
            .get(&format!(
                "/teams/{team_id}/channels/{channel_id}/messages?$top=50&$expand=replies"
            ))
            .await?;

        // Flatten: each top-level message followed by its replies sorted by time.
        let mut all_messages = Vec::with_capacity(resp.value.len());
        for mut msg in resp.value {
            let mut replies = std::mem::take(&mut msg.replies);
            all_messages.push(msg);
            if !replies.is_empty() {
                replies.sort_by_key(|r| r.created_date_time);
                all_messages.extend(replies);
            }
        }

        Ok(all_messages)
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
    pub async fn list_chat_messages(&self, chat_id: &str) -> Result<Vec<Message>> {
        let resp: GraphResponse<Message> = self
            .get(&format!("/chats/{chat_id}/messages?$top=50"))
            .await?;
        Ok(resp.value)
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
}
