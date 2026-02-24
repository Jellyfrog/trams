use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct Config {
    /// Azure AD application (client) ID.
    /// Must be set — register your own app in the Azure portal.
    pub client_id: String,
    /// Azure AD tenant ID.
    /// Defaults to "common" which works for any account type.
    pub tenant_id: String,
    /// Local port for the webhook receiver.
    pub webhook_port: u16,
    /// Whether to enable the cloudflare tunnel for webhooks.
    pub enable_tunnel: bool,
    /// Log level (trace, debug, info, warn, error).
    pub log_level: String,
    /// Sidebar width in columns.
    pub sidebar_width: u16,
    /// Show newest messages at the bottom (like a chat app).
    pub newest_bottom: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            client_id: String::new(),
            tenant_id: "common".into(),
            webhook_port: 43891,
            enable_tunnel: true,
            log_level: "info".into(),
            sidebar_width: 24,
            newest_bottom: true,
        }
    }
}

impl Config {
    pub fn load() -> Self {
        let path = Self::config_path();
        if path.exists() {
            let content = std::fs::read_to_string(&path).unwrap_or_default();
            toml::from_str(&content).unwrap_or_default()
        } else {
            Self::default()
        }
    }

    pub fn config_path() -> PathBuf {
        dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("trams")
            .join("config.toml")
    }
}
