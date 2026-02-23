use crate::client::GraphClient;
use crate::error::Result;
use crate::models::{Chat, ChatMember};

/// Chat operations (1:1 and group chats).
impl GraphClient {
    /// List all chats the current user is part of.
    pub async fn list_chats(&self) -> Result<Vec<Chat>> {
        self.get_all_pages("/me/chats").await
    }

    /// List members of a specific chat.
    pub async fn list_chat_members(&self, chat_id: &str) -> Result<Vec<ChatMember>> {
        self.get_all_pages(&format!("/chats/{chat_id}/members"))
            .await
    }
}
