use trams_api::models::*;
use trams_api::ConversationRef;

#[test]
fn deserialize_user() {
    let json = r#"{
        "id": "user-123",
        "displayName": "Alice Smith",
        "userPrincipalName": "alice@contoso.com",
        "mail": "alice@contoso.com"
    }"#;

    let user: User = serde_json::from_str(json).unwrap();
    assert_eq!(user.id, "user-123");
    assert_eq!(user.display_name.as_deref(), Some("Alice Smith"));
    assert_eq!(
        user.user_principal_name.as_deref(),
        Some("alice@contoso.com")
    );
}

#[test]
fn deserialize_team() {
    let json = r#"{
        "id": "team-456",
        "displayName": "Engineering",
        "description": "Engineering team"
    }"#;

    let team: Team = serde_json::from_str(json).unwrap();
    assert_eq!(team.id, "team-456");
    assert_eq!(team.display_name.as_deref(), Some("Engineering"));
}

#[test]
fn deserialize_channel() {
    let json = r#"{
        "id": "channel-789",
        "displayName": "General",
        "description": "General channel",
        "membershipType": "standard"
    }"#;

    let channel: Channel = serde_json::from_str(json).unwrap();
    assert_eq!(channel.id, "channel-789");
    assert_eq!(channel.display_name.as_deref(), Some("General"));
    assert_eq!(channel.team_id, ""); // not set by API, set by us
}

#[test]
fn deserialize_chat() {
    let json = r#"{
        "id": "chat-abc",
        "topic": "Project Discussion",
        "chatType": "group",
        "createdDateTime": "2025-01-15T10:30:00Z",
        "lastUpdatedDateTime": "2025-01-20T14:00:00Z"
    }"#;

    let chat: Chat = serde_json::from_str(json).unwrap();
    assert_eq!(chat.id, "chat-abc");
    assert_eq!(chat.topic.as_deref(), Some("Project Discussion"));
    assert_eq!(chat.chat_type, Some(ChatType::Group));
}

#[test]
fn deserialize_chat_types() {
    let cases = [
        ("oneOnOne", ChatType::OneOnOne),
        ("group", ChatType::Group),
        ("meeting", ChatType::Meeting),
        // Anything the Graph API adds later must land in `Unknown`, not fail.
        ("somethingNew", ChatType::Unknown),
    ];

    for (wire, expected) in cases {
        let json = format!(r#"{{"id": "chat-def", "chatType": "{wire}"}}"#);
        let chat: Chat = serde_json::from_str(&json).unwrap();
        assert_eq!(chat.chat_type, Some(expected), "chatType {wire}");
    }
}

#[test]
fn deserialize_message() {
    let json = r#"{
        "id": "msg-001",
        "replyToId": null,
        "from": {
            "user": {
                "id": "user-123",
                "displayName": "Alice Smith",
                "userIdentityType": "aadUser"
            }
        },
        "body": {
            "contentType": "text",
            "content": "Hello, World!"
        },
        "createdDateTime": "2025-01-20T10:30:00Z",
        "messageType": "message",
        "importance": "normal",
        "mentions": [],
        "attachments": []
    }"#;

    let msg: Message = serde_json::from_str(json).unwrap();
    assert_eq!(msg.id, "msg-001");
    assert!(msg.reply_to_id.is_none());

    let from = msg.from.unwrap();
    let user = from.user.unwrap();
    assert_eq!(user.display_name.as_deref(), Some("Alice Smith"));

    let body = msg.body.unwrap();
    assert_eq!(body.content.as_deref(), Some("Hello, World!"));
    assert_eq!(body.content_type.as_deref(), Some("text"));
}

#[test]
fn deserialize_message_with_html() {
    let json = r#"{
        "id": "msg-002",
        "from": {
            "user": {
                "id": "user-456",
                "displayName": "Bob Jones"
            }
        },
        "body": {
            "contentType": "html",
            "content": "<p>Hello <b>World</b></p>"
        },
        "createdDateTime": "2025-01-20T10:35:00Z",
        "messageType": "message",
        "mentions": [],
        "attachments": []
    }"#;

    let msg: Message = serde_json::from_str(json).unwrap();
    let body = msg.body.unwrap();
    assert_eq!(body.content_type.as_deref(), Some("html"));
    assert!(body.content.unwrap().contains("<b>World</b>"));
}

#[test]
fn deserialize_message_with_mentions() {
    let json = r#"{
        "id": "msg-003",
        "body": {
            "contentType": "text",
            "content": "Hey @Alice, check this out"
        },
        "createdDateTime": "2025-01-20T11:00:00Z",
        "messageType": "message",
        "mentions": [{
            "id": 0,
            "mentionText": "Alice",
            "mentioned": {
                "user": {
                    "id": "user-123",
                    "displayName": "Alice Smith"
                }
            }
        }],
        "attachments": []
    }"#;

    let msg: Message = serde_json::from_str(json).unwrap();
    assert_eq!(msg.mentions.len(), 1);
    assert_eq!(msg.mentions[0].mention_text.as_deref(), Some("Alice"));
}

#[test]
fn deserialize_graph_response() {
    let json = r#"{
        "value": [
            {"id": "team-1", "displayName": "Team Alpha"},
            {"id": "team-2", "displayName": "Team Beta"}
        ],
        "@odata.nextLink": "https://graph.microsoft.com/v1.0/me/joinedTeams?$skip=2"
    }"#;

    let resp: GraphResponse<Team> = serde_json::from_str(json).unwrap();
    assert_eq!(resp.value.len(), 2);
    assert!(resp.next_link.is_some());
    assert_eq!(resp.value[0].display_name.as_deref(), Some("Team Alpha"));
}

#[test]
fn deserialize_graph_response_no_next() {
    let json = r#"{
        "value": [
            {"id": "ch-1", "displayName": "General"}
        ]
    }"#;

    let resp: GraphResponse<Channel> = serde_json::from_str(json).unwrap();
    assert_eq!(resp.value.len(), 1);
    assert!(resp.next_link.is_none());
}

#[test]
fn token_expiry_check() {
    let token = TokenResponse {
        access_token: "test".into(),
        refresh_token: Some("refresh".into()),
        token_type: "Bearer".into(),
        expires_in: 3600,
        scope: Some("User.Read".into()),
        obtained_at: chrono::Utc::now(),
    };

    assert!(!token.is_expired());

    let expired_token = TokenResponse {
        obtained_at: chrono::Utc::now() - chrono::Duration::hours(2),
        ..token
    };

    assert!(expired_token.is_expired());
}

#[test]
fn deserialize_subscription() {
    let json = r#"{
        "id": "sub-123",
        "resource": "/teams/team-1/channels/ch-1/messages",
        "changeType": "created",
        "notificationUrl": "https://example.trycloudflare.com/webhook",
        "expirationDateTime": "2025-01-20T12:00:00Z",
        "clientState": "trams-12345"
    }"#;

    let sub: Subscription = serde_json::from_str(json).unwrap();
    assert_eq!(sub.id.as_deref(), Some("sub-123"));
    assert_eq!(sub.change_type, "created");
}

#[test]
fn deserialize_change_notification() {
    let json = r##"{
        "value": [{
            "subscriptionId": "sub-123",
            "changeType": "created",
            "resource": "teams/team-1/channels/ch-1/messages/msg-new",
            "resourceData": {
                "id": "msg-new",
                "@odata.type": "#Microsoft.Graph.chatMessage",
                "@odata.id": "teams/team-1/channels/ch-1/messages/msg-new"
            },
            "clientState": "trams-12345",
            "tenantId": "tenant-abc"
        }]
    }"##;

    let collection: ChangeNotificationCollection = serde_json::from_str(json).unwrap();
    assert_eq!(collection.value.len(), 1);

    let notif = &collection.value[0];
    assert_eq!(notif.subscription_id.as_deref(), Some("sub-123"));
    assert_eq!(notif.change_type.as_deref(), Some("created"));
    assert!(notif.resource_data.is_some());
}

#[test]
fn deserialize_chat_member() {
    let json = r#"{
        "id": "member-1",
        "displayName": "Alice Smith",
        "userId": "user-123",
        "email": "alice@contoso.com",
        "roles": ["owner"]
    }"#;

    let member: ChatMember = serde_json::from_str(json).unwrap();
    assert_eq!(member.display_name.as_deref(), Some("Alice Smith"));
    assert_eq!(member.roles, vec!["owner"]);
}

#[test]
fn deserialize_message_from_application() {
    let json = r#"{
        "id": "msg-bot",
        "from": {
            "application": {
                "id": "app-123",
                "displayName": "My Bot",
                "applicationIdentityType": "bot"
            }
        },
        "body": {
            "contentType": "text",
            "content": "Automated message"
        },
        "createdDateTime": "2025-01-20T12:00:00Z",
        "messageType": "message",
        "mentions": [],
        "attachments": []
    }"#;

    let msg: Message = serde_json::from_str(json).unwrap();
    let from = msg.from.unwrap();
    assert!(from.user.is_none());
    let app = from.application.unwrap();
    assert_eq!(app.display_name.as_deref(), Some("My Bot"));
}

#[test]
fn notification_target_converts_odata_keys() {
    let json = r#"{
        "subscriptionId": "sub-1",
        "changeType": "created",
        "resource": "chats('19:abc@thread.v2')/messages('1700000000000')"
    }"#;
    let notif: ChangeNotification = serde_json::from_str(json).unwrap();
    let target = notif.target().unwrap();
    assert_eq!(target.conv, ConversationRef::chat("19:abc@thread.v2"));
    assert_eq!(
        target.message_path(),
        "/chats/19:abc@thread.v2/messages/1700000000000"
    );
    assert!(!notif.is_deleted());
}

#[test]
fn notification_target_handles_channel_messages() {
    let json = r#"{
        "resource": "teams('t-1')/channels('c-1')/messages('m-1')",
        "changeType": "updated"
    }"#;
    let notif: ChangeNotification = serde_json::from_str(json).unwrap();
    let target = notif.target().unwrap();
    assert_eq!(target.conv, ConversationRef::channel("t-1", "c-1"));
    assert_eq!(
        target.message_path(),
        "/teams/t-1/channels/c-1/messages/m-1"
    );
}

#[test]
fn notification_target_rejects_a_chat_resource() {
    // A /me/chats notification names the chat, not a message. `Message` needs
    // only an `id`, so fetching this path would deserialize the Chat object into
    // a bodyless Message and splice a phantom row into the open conversation.
    let notif: ChangeNotification = serde_json::from_str(
        r#"{"resource": "chats('19:abc@thread.v2')", "changeType": "updated",
            "resourceData": {"id": "19:abc@thread.v2"}}"#,
    )
    .unwrap();
    assert!(notif.target().is_none());
}

#[test]
fn notification_target_absent_or_deleted() {
    let none: ChangeNotification = serde_json::from_str(r#"{"changeType": "created"}"#).unwrap();
    assert!(none.target().is_none());

    let deleted: ChangeNotification = serde_json::from_str(
        r#"{"resource": "chats('c')/messages('m')", "changeType": "deleted"}"#,
    )
    .unwrap();
    assert!(deleted.is_deleted());
}
