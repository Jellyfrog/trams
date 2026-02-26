use serde::{Deserialize, Serialize};

use crate::client::GraphClient;
use crate::error::Result;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Presence {
    pub availability: Option<String>,
    pub activity: Option<String>,
}

/// Presence operations.
impl GraphClient {
    /// Get the current user's presence.
    pub async fn get_presence(&self) -> Result<Presence> {
        self.get("/me/presence").await
    }

    /// Set the user's preferred presence status.
    pub async fn set_presence(&self, availability: &str, activity: &str) -> Result<()> {
        #[derive(Serialize)]
        struct Body {
            availability: String,
            activity: String,
        }

        self.post_no_content(
            "/me/presence/setUserPreferredPresence",
            &Body {
                availability: availability.to_string(),
                activity: activity.to_string(),
            },
        )
        .await
    }

    /// Clear the user's preferred presence (revert to automatic).
    pub async fn clear_presence(&self) -> Result<()> {
        self.post_no_content(
            "/me/presence/clearUserPreferredPresence",
            &serde_json::json!({}),
        )
        .await
    }
}
