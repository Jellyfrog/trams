use std::sync::Arc;

use trams_api::models::ChangeNotification;
use trams_api::SubscriptionManager;

#[tokio::test]
async fn subscription_manager_handles_valid_notification() {
    let (manager, _rx, _lrx) = SubscriptionManager::new("https://example.com/webhook".into());
    let manager = Arc::new(manager);

    let notification = ChangeNotification {
        subscription_id: Some("sub-1".into()),
        change_type: Some("created".into()),
        resource: Some("teams('t1')/channels('c1')/messages('m1')".into()),
        resource_data: None,
        client_state: Some(manager.client_state().to_string()),
        tenant_id: Some("tenant-1".into()),
    };

    assert!(manager.handle_notification(notification));
}

#[tokio::test]
async fn subscription_manager_rejects_bad_client_state() {
    let (manager, _rx, _lrx) = SubscriptionManager::new("https://example.com/webhook".into());

    let notification = ChangeNotification {
        subscription_id: Some("sub-1".into()),
        change_type: Some("created".into()),
        resource: None,
        resource_data: None,
        client_state: Some("wrong-state".into()),
        tenant_id: None,
    };

    assert!(!manager.handle_notification(notification));
}

#[tokio::test]
async fn subscription_manager_broadcasts_events() {
    let (manager, _rx, _lrx) = SubscriptionManager::new("https://example.com/webhook".into());
    let manager = Arc::new(manager);
    let mut event_rx = manager.subscribe_events();

    let notification = ChangeNotification {
        subscription_id: Some("sub-1".into()),
        change_type: Some("created".into()),
        resource: Some("chats('c1')/messages('m1')".into()),
        resource_data: None,
        client_state: Some(manager.client_state().to_string()),
        tenant_id: None,
    };

    manager.handle_notification(notification);

    let received = event_rx.try_recv().unwrap();
    assert_eq!(received.subscription_id.as_deref(), Some("sub-1"));
    assert_eq!(received.change_type.as_deref(), Some("created"));
}

#[tokio::test]
async fn webhook_server_starts_and_validates() {
    let (manager, _rx, _lrx) = SubscriptionManager::new("https://example.com/webhook".into());
    let manager = Arc::new(manager);

    let addr = trams_api::webhook::start_webhook_server(0, manager)
        .await
        .unwrap();

    // Test validation endpoint.
    let client = reqwest::Client::new();
    let resp = client
        .get(format!(
            "http://{addr}/webhook?validationToken=test-token-123"
        ))
        .send()
        .await
        .unwrap();

    assert_eq!(resp.status(), 200);
    assert_eq!(resp.text().await.unwrap(), "test-token-123");
}

#[tokio::test]
async fn webhook_server_accepts_notifications() {
    let (manager, _rx, _lrx) = SubscriptionManager::new("https://example.com/webhook".into());
    let client_state = manager.client_state().to_string();
    let manager = Arc::new(manager);
    let mut event_rx = manager.subscribe_events();

    let addr = trams_api::webhook::start_webhook_server(0, manager)
        .await
        .unwrap();

    let notification_body = serde_json::json!({
        "value": [{
            "subscriptionId": "sub-test",
            "changeType": "created",
            "resource": "teams('t1')/channels('c1')/messages('m1')",
            "clientState": client_state,
            "tenantId": "tenant-test"
        }]
    });

    let client = reqwest::Client::new();
    let resp = client
        .post(format!("http://{addr}/webhook"))
        .json(&notification_body)
        .send()
        .await
        .unwrap();

    assert_eq!(resp.status(), 202);

    // Give a moment for async processing.
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;

    let received = event_rx.try_recv().unwrap();
    assert_eq!(received.subscription_id.as_deref(), Some("sub-test"));
}
