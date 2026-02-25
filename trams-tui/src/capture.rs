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
