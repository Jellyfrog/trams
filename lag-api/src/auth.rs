use std::path::PathBuf;

use axum::extract::Query;
use axum::response::Html;
use axum::routing::get;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use chrono::Utc;
use rand::Rng;
use sha2::{Digest, Sha256};
use tokio::net::TcpListener;
use tokio::sync::RwLock;
use tracing::{debug, info, warn};

use crate::error::{LagError, Result};
use crate::models::TokenResponse;

const GRAPH_SCOPES: &str = "User.Read Team.ReadBasic.All Channel.ReadBasic.All \
    ChannelMessage.Read.All ChannelMessage.Send Chat.ReadWrite \
    ChatMessage.Read ChatMessage.Send offline_access";

/// Manages OAuth2 authentication with Microsoft Entra ID.
pub struct AuthManager {
    client_id: String,
    authority: String,
    http: reqwest::Client,
    token: RwLock<Option<TokenResponse>>,
    cache_path: PathBuf,
}

impl AuthManager {
    pub fn new(client_id: impl Into<String>, tenant_id: impl Into<String>) -> Self {
        let cache_path = dirs::cache_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("lag")
            .join("token.json");

        let tenant = tenant_id.into();
        let tenant = if tenant.is_empty() {
            "common".to_string()
        } else {
            tenant
        };
        let authority = format!("https://login.microsoftonline.com/{tenant}/oauth2/v2.0");

        Self {
            client_id: client_id.into(),
            authority,
            http: reqwest::Client::new(),
            token: RwLock::new(None),
            cache_path,
        }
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

    /// Start interactive browser-based login using Authorization Code + PKCE.
    ///
    /// Opens the user's browser to the Microsoft login page. A temporary local
    /// HTTP server receives the callback with the authorization code, which is
    /// then exchanged for tokens.
    pub async fn start_interactive_login(&self) -> Result<()> {
        // Generate PKCE code verifier (128 random bytes, base64url-encoded).
        let verifier_bytes: Vec<u8> = (0..128).map(|_| rand::rng().random::<u8>()).collect();
        let code_verifier = URL_SAFE_NO_PAD.encode(&verifier_bytes);

        // Compute S256 code challenge.
        let mut hasher = Sha256::new();
        hasher.update(code_verifier.as_bytes());
        let code_challenge = URL_SAFE_NO_PAD.encode(hasher.finalize());

        // Random state parameter.
        let state_bytes: Vec<u8> = (0..32).map(|_| rand::rng().random::<u8>()).collect();
        let state = URL_SAFE_NO_PAD.encode(&state_bytes);

        // Bind a temporary server on a random port.
        let listener = TcpListener::bind("127.0.0.1:0").await.map_err(|e| {
            LagError::Auth(format!("Failed to bind callback server: {e}"))
        })?;
        let port = listener.local_addr().map_err(|e| {
            LagError::Auth(format!("Failed to get callback port: {e}"))
        })?.port();
        let redirect_uri = format!("http://localhost:{port}/callback");

        // Build the authorize URL.
        let authorize_url = format!(
            "{}/authorize?client_id={}&response_type=code&redirect_uri={}&scope={}&\
             code_challenge={}&code_challenge_method=S256&state={}",
            self.authority,
            urlencoding::encode(&self.client_id),
            urlencoding::encode(&redirect_uri),
            urlencoding::encode(GRAPH_SCOPES),
            urlencoding::encode(&code_challenge),
            urlencoding::encode(&state),
        );

        // Channel to receive the callback result.
        let (tx, rx) = tokio::sync::oneshot::channel::<CallbackResult>();
        let tx = std::sync::Arc::new(tokio::sync::Mutex::new(Some(tx)));

        // Build the callback handler.
        let app = axum::Router::new().route(
            "/callback",
            get({
                let tx = tx.clone();
                move |query: Query<CallbackQuery>| async move {
                    let result = if let Some(error) = &query.error {
                        let desc = query.error_description.as_deref().unwrap_or("Unknown error");
                        CallbackResult::Error(format!("{error}: {desc}"))
                    } else if let (Some(code), Some(st)) = (&query.code, &query.state) {
                        CallbackResult::Success {
                            code: code.clone(),
                            state: st.clone(),
                        }
                    } else {
                        CallbackResult::Error("Missing code or state in callback".into())
                    };

                    let is_success = matches!(result, CallbackResult::Success { .. });
                    if let Some(tx) = tx.lock().await.take() {
                        let _ = tx.send(result);
                    }

                    if is_success {
                        Html(
                            "<html><body style=\"font-family: sans-serif; text-align: center; \
                             padding: 40px;\"><h2>Authentication successful!</h2>\
                             <p>You can close this tab and return to the terminal.</p></body></html>"
                                .to_string(),
                        )
                    } else {
                        Html(
                            "<html><body style=\"font-family: sans-serif; text-align: center; \
                             padding: 40px;\"><h2>Authentication failed</h2>\
                             <p>Please check the terminal for details.</p></body></html>"
                                .to_string(),
                        )
                    }
                }
            }),
        );

        // Spawn the callback server.
        let server_handle = tokio::spawn(async move {
            axum::serve(listener, app)
                .await
                .ok();
        });

        // Open browser.
        if let Err(e) = open::that(&authorize_url) {
            return Err(LagError::Auth(format!(
                "Failed to open browser: {e}\nPlease open this URL manually:\n{authorize_url}"
            )));
        }

        // Wait for callback.
        let result = rx.await.map_err(|_| {
            LagError::Auth("Callback channel closed unexpectedly".into())
        })?;

        // Shut down the callback server.
        server_handle.abort();

        match result {
            CallbackResult::Success { code, state: received_state } => {
                if received_state != state {
                    return Err(LagError::Auth(
                        "State mismatch — possible CSRF attack".into(),
                    ));
                }

                // Exchange authorization code for tokens.
                let resp = self
                    .http
                    .post(format!("{}/token", self.authority))
                    .form(&[
                        ("client_id", self.client_id.as_str()),
                        ("grant_type", "authorization_code"),
                        ("code", &code),
                        ("redirect_uri", &redirect_uri),
                        ("code_verifier", &code_verifier),
                        ("scope", GRAPH_SCOPES),
                    ])
                    .send()
                    .await?;

                if !resp.status().is_success() {
                    let body = resp.text().await.unwrap_or_default();
                    return Err(LagError::Auth(format!("Token exchange failed: {body}")));
                }

                let mut token: TokenResponse = resp.json().await?;
                token.obtained_at = Utc::now();
                self.save_token(&token).await?;
                *self.token.write().await = Some(token);
                info!("Authentication successful");
                Ok(())
            }
            CallbackResult::Error(msg) => Err(LagError::Auth(msg)),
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

            token.refresh_token.clone().ok_or(LagError::TokenExpired)?
        };

        let new_token = self.refresh_token(&refresh_needed).await?;
        let access = new_token.access_token.clone();
        *self.token.write().await = Some(new_token);
        Ok(access)
    }

    async fn refresh_token(&self, refresh_token: &str) -> Result<TokenResponse> {
        let resp = self
            .http
            .post(format!("{}/token", self.authority))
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

#[derive(Debug, serde::Deserialize)]
struct CallbackQuery {
    code: Option<String>,
    state: Option<String>,
    error: Option<String>,
    error_description: Option<String>,
}

enum CallbackResult {
    Success { code: String, state: String },
    Error(String),
}
