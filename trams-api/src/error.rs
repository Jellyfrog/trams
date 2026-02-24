use thiserror::Error;

#[derive(Error, Debug)]
pub enum TramsError {
    #[error("HTTP request failed: {0}")]
    Http(#[from] reqwest::Error),

    #[error("JSON parsing failed: {0}")]
    Json(#[from] serde_json::Error),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Authentication failed: {0}")]
    Auth(String),

    #[error("Token expired and refresh failed")]
    TokenExpired,

    #[error("Graph API error: {status} - {message}")]
    GraphApi { status: u16, message: String },

    #[error("Subscription error: {0}")]
    Subscription(String),

    #[error("Tunnel error: {0}")]
    Tunnel(String),

    #[error("URL parse error: {0}")]
    UrlParse(#[from] url::ParseError),

    #[error("{0}")]
    Other(String),
}

pub type Result<T> = std::result::Result<T, TramsError>;
