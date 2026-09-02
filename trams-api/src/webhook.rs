use std::sync::Arc;

use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::routing::post;
use axum::Router;
use serde::Deserialize;
use tracing::{debug, error, info};

use crate::models::{ChangeNotificationCollection, LifecycleNotificationCollection};
use crate::subscriptions::SubscriptionManager;

#[derive(Deserialize)]
struct ValidationParams {
    #[serde(rename = "validationToken")]
    validation_token: Option<String>,
}

struct WebhookState {
    subscription_manager: Arc<SubscriptionManager>,
}

/// Start the webhook HTTP server for receiving Graph API change notifications.
///
/// Returns the local address the server is listening on.
/// Route the Graph API posts change notifications to.
pub const WEBHOOK_PATH: &str = "/webhook";
/// Route the Graph API posts subscription lifecycle events to.
pub const LIFECYCLE_PATH: &str = "/lifecycle";

pub async fn start_webhook_server(
    port: u16,
    subscription_manager: Arc<SubscriptionManager>,
) -> crate::error::Result<std::net::SocketAddr> {
    let state = Arc::new(WebhookState {
        subscription_manager,
    });

    let app = Router::new()
        .route(
            WEBHOOK_PATH,
            post(handle_notification).get(handle_validation),
        )
        .route(
            LIFECYCLE_PATH,
            post(handle_lifecycle).get(handle_validation),
        )
        .with_state(state);

    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port)).await?;
    let addr = listener.local_addr()?;
    info!("Webhook server listening on {addr}");

    tokio::spawn(async move {
        if let Err(e) = axum::serve(listener, app).await {
            error!("Webhook server error: {e}");
        }
    });

    Ok(addr)
}

async fn handle_validation(Query(params): Query<ValidationParams>) -> impl IntoResponse {
    match params.validation_token {
        Some(token) => {
            debug!("Responding to subscription validation");
            (StatusCode::OK, token).into_response()
        }
        None => StatusCode::BAD_REQUEST.into_response(),
    }
}

async fn handle_notification(
    State(state): State<Arc<WebhookState>>,
    Query(params): Query<ValidationParams>,
    body: String,
) -> impl IntoResponse {
    // Handle validation token if present (POST validation).
    if let Some(token) = params.validation_token {
        debug!("Responding to subscription validation (POST)");
        return (StatusCode::OK, token).into_response();
    }

    let notifications: ChangeNotificationCollection = match serde_json::from_str(&body) {
        Ok(n) => n,
        Err(e) => {
            debug!("Failed to parse notification body: {e}");
            return StatusCode::BAD_REQUEST.into_response();
        }
    };

    debug!("Received {} notifications", notifications.value.len());

    for notification in notifications.value {
        state.subscription_manager.handle_notification(notification);
    }

    StatusCode::ACCEPTED.into_response()
}

/// Handle lifecycle notifications (subscriptionRemoved, reauthorizationRequired, missed).
async fn handle_lifecycle(
    State(state): State<Arc<WebhookState>>,
    Query(params): Query<ValidationParams>,
    body: String,
) -> impl IntoResponse {
    // Lifecycle endpoint also needs to handle validation.
    if let Some(token) = params.validation_token {
        debug!("Responding to lifecycle validation (POST)");
        return (StatusCode::OK, token).into_response();
    }

    if body.is_empty() {
        return StatusCode::ACCEPTED.into_response();
    }

    info!("Lifecycle notification: {body}");

    match serde_json::from_str::<LifecycleNotificationCollection>(&body) {
        Ok(collection) => {
            for notif in collection.value {
                if let (Some(ref lifecycle_event), Some(ref sub_id)) =
                    (notif.lifecycle_event, notif.subscription_id)
                {
                    state
                        .subscription_manager
                        .handle_lifecycle_event(lifecycle_event, sub_id);
                }
            }
        }
        Err(e) => {
            debug!("Failed to parse lifecycle notification: {e}");
        }
    }

    StatusCode::ACCEPTED.into_response()
}
