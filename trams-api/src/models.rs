use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Wrapper for paginated Graph API responses.
#[derive(Debug, Deserialize)]
pub struct GraphResponse<T> {
    pub value: Vec<T>,
    #[serde(rename = "@odata.nextLink")]
    pub next_link: Option<String>,
}

/// Current user profile.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct User {
    pub id: String,
    pub display_name: Option<String>,
    pub user_principal_name: Option<String>,
    pub mail: Option<String>,
}

/// A Microsoft Teams team.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Team {
    pub id: String,
    pub display_name: Option<String>,
    pub description: Option<String>,
}

/// A channel within a team.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Channel {
    pub id: String,
    pub display_name: Option<String>,
    pub description: Option<String>,
    pub membership_type: Option<String>,
    /// The parent team ID (not from API, populated by us).
    #[serde(skip)]
    pub team_id: String,
}

/// A 1:1 or group chat.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Chat {
    pub id: String,
    pub topic: Option<String>,
    pub chat_type: Option<ChatType>,
    pub created_date_time: Option<DateTime<Utc>>,
    pub last_updated_date_time: Option<DateTime<Utc>>,
    #[serde(default)]
    pub members: Vec<ChatMember>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum ChatType {
    OneOnOne,
    Group,
    Meeting,
    #[serde(other)]
    Unknown,
}

/// A member of a chat.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatMember {
    pub id: Option<String>,
    pub display_name: Option<String>,
    pub user_id: Option<String>,
    pub email: Option<String>,
    #[serde(default)]
    pub roles: Vec<String>,
}

/// A message in a channel or chat.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Message {
    pub id: String,
    #[serde(rename = "replyToId")]
    pub reply_to_id: Option<String>,
    pub from: Option<MessageFrom>,
    pub body: Option<MessageBody>,
    pub created_date_time: Option<DateTime<Utc>>,
    pub last_modified_date_time: Option<DateTime<Utc>>,
    pub message_type: Option<String>,
    pub subject: Option<String>,
    pub importance: Option<String>,
    #[serde(default)]
    pub mentions: Vec<Mention>,
    #[serde(default)]
    pub attachments: Vec<Attachment>,
    #[serde(default)]
    pub replies: Vec<Message>,
    #[serde(default)]
    pub reactions: Vec<ChatMessageReaction>,
}

impl Message {
    /// Display name of whoever sent the message — a user, or the app that posted it.
    pub fn sender_name(&self) -> Option<&str> {
        let from = self.from.as_ref()?;
        from.user
            .as_ref()
            .and_then(|u| u.display_name.as_deref())
            .or_else(|| from.application.as_ref()?.display_name.as_deref())
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct MessageFrom {
    pub user: Option<UserIdentity>,
    pub application: Option<ApplicationIdentity>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserIdentity {
    pub id: Option<String>,
    pub display_name: Option<String>,
    pub user_identity_type: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplicationIdentity {
    pub id: Option<String>,
    pub display_name: Option<String>,
    pub application_identity_type: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageBody {
    pub content_type: Option<String>,
    pub content: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Mention {
    pub id: Option<i32>,
    pub mention_text: Option<String>,
    pub mentioned: Option<MentionedEntity>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct MentionedEntity {
    pub user: Option<UserIdentity>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Attachment {
    pub id: Option<String>,
    pub content_type: Option<String>,
    pub content: Option<String>,
    pub name: Option<String>,
    pub content_url: Option<String>,
}

/// A reaction on a chat message.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatMessageReaction {
    pub reaction_type: Option<String>,
    pub user: Option<ChatMessageReactionIdentitySet>,
    pub created_date_time: Option<DateTime<Utc>>,
}

/// Identity set for a reaction.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ChatMessageReactionIdentitySet {
    pub user: Option<UserIdentity>,
}

/// Graph API subscription for change notifications.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Subscription {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub resource: String,
    pub change_type: String,
    pub notification_url: String,
    pub expiration_date_time: DateTime<Utc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub client_state: Option<String>,
    /// Required when expirationDateTime is more than 1 hour in the future.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lifecycle_notification_url: Option<String>,
}

/// Incoming change notification from Graph API.
#[derive(Debug, Clone, Deserialize)]
pub struct ChangeNotificationCollection {
    pub value: Vec<ChangeNotification>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeNotification {
    pub subscription_id: Option<String>,
    pub change_type: Option<String>,
    pub resource: Option<String>,
    pub resource_data: Option<ResourceData>,
    pub client_state: Option<String>,
    pub tenant_id: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceData {
    pub id: Option<String>,
    #[serde(rename = "@odata.type")]
    pub odata_type: Option<String>,
    #[serde(rename = "@odata.id")]
    pub odata_id: Option<String>,
}

impl ChangeNotification {
    /// The changed resource as a REST path, e.g. `/chats/19:x/messages/42`.
    ///
    /// Notifications address resources in OData form — `chats('19:x')/messages('42')`
    /// — which the REST endpoints do not accept.
    pub fn resource_path(&self) -> Option<String> {
        let resource = self.resource.as_deref()?.trim_matches('/');
        if resource.is_empty() {
            return None;
        }
        let mut out = String::with_capacity(resource.len() + 1);
        for segment in resource.split('/') {
            out.push('/');
            match segment.split_once('(') {
                Some((name, key)) => {
                    out.push_str(name);
                    out.push('/');
                    out.push_str(key.trim_end_matches(')').trim_matches('\''));
                }
                None => out.push_str(segment),
            }
        }
        Some(out)
    }

    /// Whether this notification reports a deletion, which cannot be fetched.
    pub fn is_deleted(&self) -> bool {
        self.change_type
            .as_deref()
            .is_some_and(|c| c.eq_ignore_ascii_case("deleted"))
    }
}

/// Lifecycle notification from Graph API (subscriptionRemoved, reauthorizationRequired, missed).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LifecycleNotification {
    pub subscription_id: Option<String>,
    pub lifecycle_event: Option<String>,
    pub client_state: Option<String>,
    pub resource: Option<String>,
}

/// Collection of lifecycle notifications.
#[derive(Debug, Clone, Deserialize)]
pub struct LifecycleNotificationCollection {
    pub value: Vec<LifecycleNotification>,
}

/// Device code flow response from the `/devicecode` endpoint.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct DeviceCodeResponse {
    pub device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    pub expires_in: u64,
    pub interval: u64,
    pub message: String,
}

/// Token response from OAuth2 endpoints.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct TokenResponse {
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub token_type: String,
    pub expires_in: u64,
    pub scope: Option<String>,
    /// Timestamp when this token was obtained (set by us, not from API).
    #[serde(default = "Utc::now")]
    pub obtained_at: DateTime<Utc>,
}

impl TokenResponse {
    pub fn is_expired(&self) -> bool {
        let expiry = self.obtained_at + chrono::Duration::seconds(self.expires_in as i64 - 60);
        Utc::now() >= expiry
    }
}
