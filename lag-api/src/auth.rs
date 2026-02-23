use std::path::PathBuf;

use chrono::Utc;
use tokio::sync::RwLock;
use tracing::{debug, info, warn};

use crate::error::{LagError, Result};
use crate::models::{DeviceCodeResponse, TokenResponse};

const GRAPH_SCOPES: &str = "User.Read Team.ReadBasic.All Channel.ReadBasic.All \
    ChannelMessage.Read.All ChannelMessage.Send Chat.ReadWrite \
    ChatMessage.Read ChatMessage.Send offline_access";

/// Manages OAuth2 authentication with Microsoft Entra ID.
pub struct AuthManager {
    client_id: String,
    tenant_id: String,
    http: reqwest::Client,
    token: RwLock<Option<TokenResponse>>,
    cache_path: PathBuf,
}

impl AuthManager {
    /// Create a new AuthManager.
    ///
    /// `tenant_id` is the Azure AD tenant ID (e.g. "contoso.onmicrosoft.com"
    /// or a GUID). The device code flow requires a tenant-specific authority,
    /// `/common` is not supported.
    pub fn new(client_id: impl Into<String>, tenant_id: impl Into<String>) -> Self {
        let cache_path = dirs::cache_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("lag")
            .join("token.json");

        Self {
            tenant_id: tenant_id.into(),
            client_id: client_id.into(),
            http: reqwest::Client::new(),
            token: RwLock::new(None),
            cache_path,
        }
    }

    fn authority(&self) -> String {
        format!(
            "https://login.microsoftonline.com/{}/oauth2/v2.0",
            self.tenant_id
        )
    }

    /// Try to load a cached token from disk.
    pub async fn load_cached_token(&self) -> Result<bool> {
        if !self.cache_path.exists() {
            return Ok(false);
        }

        let data = tokio::fs::read_to_string(&self.cache_path).await?;
        let token: TokenResponse = serde_json::from_str(&data)?;

        if token.is_expired() {
            if let Some(ref refresh) = token.refresh_token {
                info!("Cached token expired, attempting refresh");
                match self.refresh_token(refresh).await {
                    Ok(new_token) => {
                        *self.token.write().await = Some(new_token);
                        return Ok(true);
                    }
                    Err(e) => {
                        warn!("Token refresh failed: {e}");
                        return Ok(false);
                    }
                }
            }
            return Ok(false);
        }

        debug!("Loaded valid cached token");
        *self.token.write().await = Some(token);
        Ok(true)
    }

    /// Start device code flow. Returns the device code response so the caller
    /// can display the user code and verification URI to the user.
    pub async fn start_device_code_flow(&self) -> Result<DeviceCodeResponse> {
        let resp = self
            .http
            .post(format!("{}/devicecode", self.authority()))
            .form(&[
                ("client_id", self.client_id.as_str()),
                ("scope", GRAPH_SCOPES),
            ])
            .send()
            .await?;

        if !resp.status().is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(LagError::Auth(format!("Device code request failed: {body}")));
        }

        Ok(resp.json().await?)
    }

    /// Poll for token completion after user authorizes the device code.
    pub async fn poll_for_token(&self, device_code: &DeviceCodeResponse) -> Result<()> {
        let interval = std::time::Duration::from_secs(device_code.interval.max(5));
        let deadline = tokio::time::Instant::now()
            + std::time::Duration::from_secs(device_code.expires_in);

        loop {
            if tokio::time::Instant::now() >= deadline {
                return Err(LagError::Auth("Device code expired".into()));
            }

            tokio::time::sleep(interval).await;

            let resp = self
                .http
                .post(format!("{}/token", self.authority()))
                .form(&[
                    ("client_id", self.client_id.as_str()),
                    ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
                    ("device_code", device_code.device_code.as_str()),
                ])
                .send()
                .await?;

            let body = resp.text().await.unwrap_or_default();

            if body.contains("authorization_pending") {
                continue;
            }

            if body.contains("slow_down") {
                tokio::time::sleep(interval).await;
                continue;
            }

            let mut token: TokenResponse = serde_json::from_str(&body).map_err(|_| {
                LagError::Auth(format!("Unexpected token response: {body}"))
            })?;

            token.obtained_at = Utc::now();
            self.save_token(&token).await?;
            *self.token.write().await = Some(token);
            info!("Authentication successful");
            return Ok(());
        }
    }

    /// Get a valid access token, refreshing if necessary.
    pub async fn access_token(&self) -> Result<String> {
        // Scope the read lock so it's dropped before we potentially write.
        let refresh_needed = {
            let guard = self.token.read().await;
            let Some(token) = guard.as_ref() else {
                return Err(LagError::Auth("Not authenticated".into()));
            };

            if !token.is_expired() {
                return Ok(token.access_token.clone());
            }

            token
                .refresh_token
                .clone()
                .ok_or(LagError::TokenExpired)?
        };

        let new_token = self.refresh_token(&refresh_needed).await?;
        let access = new_token.access_token.clone();
        *self.token.write().await = Some(new_token);
        Ok(access)
    }

    async fn refresh_token(&self, refresh_token: &str) -> Result<TokenResponse> {
        let resp = self
            .http
            .post(format!("{}/token", self.authority()))
            .form(&[
                ("client_id", self.client_id.as_str()),
                ("grant_type", "refresh_token"),
                ("refresh_token", refresh_token),
                ("scope", GRAPH_SCOPES),
            ])
            .send()
            .await?;

        if !resp.status().is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(LagError::Auth(format!("Token refresh failed: {body}")));
        }

        let mut token: TokenResponse = resp.json().await?;
        token.obtained_at = Utc::now();
        self.save_token(&token).await?;
        Ok(token)
    }

    async fn save_token(&self, token: &TokenResponse) -> Result<()> {
        if let Some(parent) = self.cache_path.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        let data = serde_json::to_string_pretty(token)?;
        tokio::fs::write(&self.cache_path, data).await?;
        debug!("Token cached to {}", self.cache_path.display());
        Ok(())
    }

    pub async fn is_authenticated(&self) -> bool {
        self.token.read().await.is_some()
    }
}
