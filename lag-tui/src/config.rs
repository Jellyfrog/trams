use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct Config {
    /// Azure AD application (client) ID. Users must register their own.
    pub client_id: String,
    /// Azure AD tenant ID (GUID or domain like "contoso.onmicrosoft.com").
    /// Required for device code flow authentication.
    pub tenant_id: String,
    /// Local port for the webhook receiver.
    pub webhook_port: u16,
    /// Whether to enable the cloudflare tunnel for webhooks.
    pub enable_tunnel: bool,
    /// Log level (trace, debug, info, warn, error).
    pub log_level: String,
    /// Sidebar width in columns.
    pub sidebar_width: u16,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            client_id: String::new(),
            tenant_id: String::new(),
            webhook_port: 43891,
            enable_tunnel: true,
            log_level: "info".into(),
            sidebar_width: 24,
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
            .join("lag")
            .join("config.toml")
    }
}
