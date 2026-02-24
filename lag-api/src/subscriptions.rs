use chrono::{Duration, Utc};
use tokio::sync::broadcast;
use tracing::{debug, info, warn};

use crate::client::GraphClient;
use crate::error::Result;
use crate::models::{ChangeNotification, Subscription};

/// Identifies what resource a subscription is for.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum SubscriptionTarget {
    ChannelMessages { team_id: String, channel_id: String },
    /// Per-chat subscription for messages in a specific chat.
    ChatMessages { chat_id: String },
    /// User-level subscription for all chats the authenticated user is part of.
    UserChats,
}

impl SubscriptionTarget {
    fn resource(&self) -> String {
        match self {
            Self::ChannelMessages {
                team_id,
                channel_id,
            } => format!("/teams/{team_id}/channels/{channel_id}/messages"),
            Self::ChatMessages { chat_id } => format!("/chats/{chat_id}/messages"),
            Self::UserChats => "/me/chats".to_string(),
        }
    }

    fn change_type(&self) -> &str {
        match self {
            Self::ChannelMessages { .. } | Self::ChatMessages { .. } => "created,updated",
            Self::UserChats => "created,updated,deleted",
        }
    }

    fn expiration_duration(&self) -> Duration {
        match self {
            // Max for chatMessage basic notifications is 4320 min (3 days).
            Self::ChannelMessages { .. } => Duration::hours(3),
            // Per-chat message subscriptions also max at 60 min.
            Self::ChatMessages { .. } => Duration::minutes(55),
            // Max for chat resources is 60 minutes.
            Self::UserChats => Duration::minutes(55),
        }
    }
}

/// Manages Graph API subscriptions and their lifecycle.
pub struct SubscriptionManager {
    notification_url: String,
    client_state: String,
    active: tokio::sync::RwLock<Vec<(SubscriptionTarget, Subscription)>>,
    event_tx: broadcast::Sender<ChangeNotification>,
}

impl SubscriptionManager {
    pub fn new(notification_url: String) -> (Self, broadcast::Receiver<ChangeNotification>) {
        let (event_tx, event_rx) = broadcast::channel(256);
        let client_state = format!("lag-{}", Utc::now().timestamp());

        (
            Self {
                notification_url,
                client_state,
                active: tokio::sync::RwLock::new(Vec::new()),
                event_tx,
            },
            event_rx,
        )
    }

    /// Subscribe to change notifications for a target resource.
    /// Skips if a subscription for this target already exists.
    pub async fn subscribe(&self, client: &GraphClient, target: SubscriptionTarget) -> Result<()> {
        // Check for existing subscription to avoid duplicates.
        {
            let subs = self.active.read().await;
            if subs.iter().any(|(t, _)| t == &target) {
                debug!("Subscription already exists for {}, skipping", target.resource());
                return Ok(());
            }
        }

        let expiration = target.expiration_duration();

        // lifecycleNotificationUrl is required when expiration > 1 hour.
        let lifecycle_url = if expiration > Duration::hours(1) {
            Some(self.notification_url.replace("/webhook", "/lifecycle"))
        } else {
            None
        };

        let subscription = Subscription {
            id: None,
            resource: target.resource(),
            change_type: target.change_type().to_string(),
            notification_url: self.notification_url.clone(),
            expiration_date_time: Utc::now() + expiration,
            client_state: Some(self.client_state.clone()),
            lifecycle_notification_url: lifecycle_url,
        };

        let created: Subscription = client.post("/subscriptions", &subscription).await?;
        info!("Subscribed to {} (id: {:?})", target.resource(), created.id);

        self.active.write().await.push((target, created));
        Ok(())
    }

    /// Renew all active subscriptions.
    pub async fn renew_all(&self, client: &GraphClient) -> Result<()> {
        let mut subs = self.active.write().await;

        for (target, sub) in subs.iter_mut() {
            let Some(ref id) = sub.id else { continue };
            let new_expiry = Utc::now() + target.expiration_duration();

            #[derive(serde::Serialize)]
            #[serde(rename_all = "camelCase")]
            struct RenewBody {
                expiration_date_time: chrono::DateTime<Utc>,
            }

            match client
                .patch::<Subscription, _>(
                    &format!("/subscriptions/{id}"),
                    &RenewBody {
                        expiration_date_time: new_expiry,
                    },
                )
                .await
            {
                Ok(renewed) => {
                    debug!("Renewed subscription for {}", target.resource());
                    *sub = renewed;
                }
                Err(e) => {
                    warn!(
                        "Failed to renew subscription for {}: {e}",
                        target.resource()
                    );
                }
            }
        }

        Ok(())
    }

    /// Delete all active subscriptions (cleanup on exit).
    pub async fn unsubscribe_all(&self, client: &GraphClient) {
        let subs = self.active.read().await;
        for (target, sub) in subs.iter() {
            if let Some(ref id) = sub.id {
                if let Err(e) = client.delete(&format!("/subscriptions/{id}")).await {
                    warn!(
                        "Failed to delete subscription for {}: {e}",
                        target.resource()
                    );
                } else {
                    debug!("Deleted subscription for {}", target.resource());
                }
            }
        }
    }

    /// Process an incoming change notification. Returns true if it was handled.
    pub fn handle_notification(&self, notification: ChangeNotification) -> bool {
        if notification.client_state.as_deref() != Some(&self.client_state) {
            warn!("Received notification with mismatched client state");
            return false;
        }

        let _ = self.event_tx.send(notification);
        true
    }

    /// Resolve a subscription ID to its target resource.
    pub async fn resolve_target(&self, subscription_id: &str) -> Option<SubscriptionTarget> {
        let subs = self.active.read().await;
        subs.iter()
            .find(|(_, sub)| sub.id.as_deref() == Some(subscription_id))
            .map(|(target, _)| target.clone())
    }

    /// Get the expected client_state for validation.
    pub fn client_state(&self) -> &str {
        &self.client_state
    }

    /// Subscribe to notification events.
    pub fn subscribe_events(&self) -> broadcast::Receiver<ChangeNotification> {
        self.event_tx.subscribe()
    }
}
