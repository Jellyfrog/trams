use chrono::{Duration, Utc};
use tokio::sync::{broadcast, mpsc};
use tracing::{debug, info, warn};

use crate::client::GraphClient;
use crate::error::Result;
use crate::models::{ChangeNotification, Subscription};

/// Lifecycle events that require action from the application.
#[derive(Debug, Clone)]
pub enum LifecycleEvent {
    /// Subscription was removed by the server; needs re-creation.
    SubscriptionRemoved { subscription_id: String },
    /// Server requires reauthorization; refresh token and re-subscribe.
    ReauthorizationRequired { subscription_id: String },
    /// Notifications were missed; reload messages for affected resource.
    Missed { subscription_id: String },
}

/// Identifies what resource a subscription is for.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum SubscriptionTarget {
    ChannelMessages {
        team_id: String,
        channel_id: String,
    },
    /// Per-chat subscription for messages in a specific chat.
    ChatMessages {
        chat_id: String,
    },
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
    base_url: String,
    client_state: String,
    active: tokio::sync::RwLock<Vec<(SubscriptionTarget, Subscription)>>,
    event_tx: broadcast::Sender<ChangeNotification>,
    lifecycle_tx: mpsc::Sender<LifecycleEvent>,
}

impl SubscriptionManager {
    pub fn new(
        base_url: String,
    ) -> (
        Self,
        broadcast::Receiver<ChangeNotification>,
        mpsc::Receiver<LifecycleEvent>,
    ) {
        let (event_tx, event_rx) = broadcast::channel(256);
        let (lifecycle_tx, lifecycle_rx) = mpsc::channel(64);
        let client_state = format!("trams-{}", Utc::now().timestamp());

        (
            Self {
                base_url,
                client_state,
                active: tokio::sync::RwLock::new(Vec::new()),
                event_tx,
                lifecycle_tx,
            },
            event_rx,
            lifecycle_rx,
        )
    }

    /// Endpoint the Graph API posts change notifications to.
    fn webhook_url(&self) -> String {
        format!("{}{}", self.base_url, crate::webhook::WEBHOOK_PATH)
    }

    /// Endpoint the Graph API posts subscription lifecycle events to.
    fn lifecycle_url(&self) -> String {
        format!("{}{}", self.base_url, crate::webhook::LIFECYCLE_PATH)
    }

    /// Subscribe to change notifications for a target resource.
    /// Skips if a subscription for this target already exists.
    pub async fn subscribe(&self, client: &GraphClient, target: SubscriptionTarget) -> Result<()> {
        // Check for existing subscription to avoid duplicates.
        {
            let subs = self.active.read().await;
            if subs.iter().any(|(t, _)| t == &target) {
                debug!(
                    "Subscription already exists for {}, skipping",
                    target.resource()
                );
                return Ok(());
            }
        }

        let expiration = target.expiration_duration();

        // lifecycleNotificationUrl is required when expiration > 1 hour.
        let lifecycle_url = if expiration > Duration::hours(1) {
            Some(self.lifecycle_url())
        } else {
            None
        };

        let subscription = Subscription {
            id: None,
            resource: target.resource(),
            change_type: target.change_type().to_string(),
            notification_url: self.webhook_url(),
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
    ///
    /// The deletes are independent, so they are issued concurrently — exit cost is
    /// one round trip rather than one per subscription.
    pub async fn unsubscribe_all(&self, client: &GraphClient) {
        let subs = self.active.read().await;
        let deletes = subs.iter().filter_map(|(target, sub)| {
            let id = sub.id.as_ref()?;
            Some(async move {
                match client.delete(&format!("/subscriptions/{id}")).await {
                    Ok(()) => debug!("Deleted subscription for {}", target.resource()),
                    Err(e) => warn!(
                        "Failed to delete subscription for {}: {e}",
                        target.resource()
                    ),
                }
            })
        });

        futures_util::future::join_all(deletes).await;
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

    /// List active subscriptions with IDs, resource paths, and expiry times.
    pub async fn list_active_detailed(&self) -> Vec<(String, String, chrono::DateTime<Utc>)> {
        let subs = self.active.read().await;
        subs.iter()
            .map(|(target, sub)| {
                (
                    sub.id.clone().unwrap_or_default(),
                    target.resource(),
                    sub.expiration_date_time,
                )
            })
            .collect()
    }

    /// Delete a single subscription by its ID from both the Graph API and internal state.
    pub async fn unsubscribe_one(&self, client: &GraphClient, subscription_id: &str) {
        if let Err(e) = client
            .delete(&format!("/subscriptions/{subscription_id}"))
            .await
        {
            warn!("Failed to delete subscription {subscription_id}: {e}");
        }
        self.remove_subscription(subscription_id).await;
    }

    /// Subscribe to notification events.
    pub fn subscribe_events(&self) -> broadcast::Receiver<ChangeNotification> {
        self.event_tx.subscribe()
    }

    /// Handle a lifecycle notification from the webhook.
    pub fn handle_lifecycle_event(&self, lifecycle_type: &str, subscription_id: &str) {
        let event = match lifecycle_type {
            "subscriptionRemoved" => LifecycleEvent::SubscriptionRemoved {
                subscription_id: subscription_id.to_string(),
            },
            "reauthorizationRequired" => LifecycleEvent::ReauthorizationRequired {
                subscription_id: subscription_id.to_string(),
            },
            "missed" => LifecycleEvent::Missed {
                subscription_id: subscription_id.to_string(),
            },
            other => {
                warn!("Unknown lifecycle event type: {other}");
                return;
            }
        };
        let _ = self.lifecycle_tx.try_send(event);
    }

    /// Remove a subscription by its ID and return the target for re-subscription.
    pub async fn remove_subscription(&self, subscription_id: &str) -> Option<SubscriptionTarget> {
        let mut subs = self.active.write().await;
        if let Some(pos) = subs
            .iter()
            .position(|(_, sub)| sub.id.as_deref() == Some(subscription_id))
        {
            let (target, _) = subs.remove(pos);
            Some(target)
        } else {
            None
        }
    }

    /// Force re-subscribe to a target (removes existing entry first).
    pub async fn resubscribe(&self, client: &GraphClient, subscription_id: &str) -> Result<()> {
        let target = self.remove_subscription(subscription_id).await;
        if let Some(target) = target {
            info!("Re-subscribing to {}", target.resource());
            self.subscribe(client, target).await?;
        }
        Ok(())
    }
}
