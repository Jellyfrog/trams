use crate::client::GraphClient;
use crate::error::Result;
use crate::models::{Channel, Team, User};

/// Teams and channels operations.
impl GraphClient {
    /// Get the current authenticated user's profile.
    pub async fn me(&self) -> Result<User> {
        self.get("/me").await
    }

    /// List all teams the current user is a member of.
    pub async fn list_joined_teams(&self) -> Result<Vec<Team>> {
        self.get_all_pages("/me/joinedTeams").await
    }

    /// List all channels in a team.
    pub async fn list_channels(&self, team_id: &str) -> Result<Vec<Channel>> {
        let mut channels: Vec<Channel> = self
            .get_all_pages(&format!("/teams/{team_id}/channels"))
            .await?;

        for ch in &mut channels {
            ch.team_id = team_id.to_string();
        }

        Ok(channels)
    }
}
