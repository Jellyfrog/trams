use chrono::Utc;
use trams_api::models::{
    Attachment, Channel, Chat, ChatMember, ChatMessageReaction, Mention, MentionedEntity, Message,
    MessageBody, MessageFrom, Team, User, UserIdentity,
};
use trams_api::ConversationRef;
use trams_tui::capture::{self, CapturedConversation, CapturedState, CapturedTeamNode};

/// Build a minimal `Message` with required fields.
fn make_message(id: &str, sender_name: &str, body_text: &str, timestamp: &str) -> Message {
    Message {
        id: id.to_string(),
        reply_to_id: None,
        from: Some(MessageFrom {
            user: Some(UserIdentity {
                id: Some(format!("user-{id}")),
                display_name: Some(sender_name.to_string()),
                user_identity_type: None,
            }),
            application: None,
        }),
        body: Some(MessageBody {
            content_type: Some("text".to_string()),
            content: Some(body_text.to_string()),
        }),
        created_date_time: Some(timestamp.parse().unwrap_or_else(|_| Utc::now())),
        last_modified_date_time: None,
        message_type: Some("message".to_string()),
        subject: None,
        importance: None,
        mentions: vec![],
        attachments: vec![],
        replies: vec![],
        reactions: vec![],
    }
}

/// Build a `CapturedTeamNode` with a single channel.
fn make_team(team_id: &str, team_name: &str, chan_id: &str, chan_name: &str) -> CapturedTeamNode {
    CapturedTeamNode {
        team: Team {
            id: team_id.to_string(),
            display_name: Some(team_name.to_string()),
            description: None,
        },
        channels: vec![Channel {
            id: chan_id.to_string(),
            display_name: Some(chan_name.to_string()),
            description: None,
            membership_type: None,
            team_id: String::new(),
        }],
    }
}

/// Build a `CapturedConversation` for a channel.
fn make_channel_conv(
    team_id: &str,
    chan_id: &str,
    name: &str,
    messages: Vec<Message>,
) -> CapturedConversation {
    CapturedConversation {
        target: Some(ConversationRef::channel(
            team_id.to_string(),
            chan_id.to_string(),
        )),
        name: name.to_string(),
        messages,
    }
}

/// Build a minimal `CapturedState` with a default user.
fn make_state(
    teams: Vec<CapturedTeamNode>,
    chats: Vec<Chat>,
    conversations: Vec<CapturedConversation>,
) -> CapturedState {
    CapturedState {
        user: User {
            id: "test-user-id".to_string(),
            display_name: Some("Test User".to_string()),
            user_principal_name: Some("test@example.com".to_string()),
            mail: Some("test@example.com".to_string()),
        },
        teams,
        chats,
        conversations,
    }
}

/// Render a `CapturedState` into buffer text lines using `TestBackend`.
fn render_to_text(
    state: CapturedState,
    width: u16,
    height: u16,
    conversation_idx: usize,
) -> Vec<String> {
    capture::render_to_lines(&mut state.into_app(conversation_idx), width, height)
}

/// Join all buffer lines into a single string for substring searching.
fn buffer_text(lines: &[String]) -> String {
    lines.join("\n")
}

#[test]
fn render_smoke_empty() {
    let state = make_state(vec![], vec![], vec![]);
    let lines = render_to_text(state, 80, 24, 0);
    let text = buffer_text(&lines);
    assert!(text.contains("Trams"), "Header should contain 'Trams'");
    assert!(
        text.contains("No messages"),
        "Empty state should show 'No messages'"
    );
}

#[test]
fn render_smoke_with_messages() {
    let team = make_team("team-1", "Engineering", "ch-1", "General");

    let messages = vec![
        make_message("m1", "Alice", "Hello everyone!", "2025-01-15T10:00:00Z"),
        make_message("m2", "Bob", "Hey Alice!", "2025-01-15T10:01:00Z"),
    ];

    let conv = make_channel_conv("team-1", "ch-1", "General", messages);

    let state = make_state(vec![team], vec![], vec![conv]);
    let lines = render_to_text(state, 80, 24, 0);
    let text = buffer_text(&lines);

    assert!(text.contains("Engineering"), "Should show team name");
    assert!(text.contains("General"), "Should show channel name");
    assert!(text.contains("Alice"), "Should show first sender name");
    assert!(text.contains("Bob"), "Should show second sender name");
    assert!(
        text.contains("Hello everyone!"),
        "Should show first message body"
    );
    assert!(
        text.contains("Hey Alice!"),
        "Should show second message body"
    );
}

#[test]
fn render_sidebar_teams_and_chats() {
    let teams = vec![
        make_team("t1", "Backend", "c1", "api-dev"),
        make_team("t2", "Frontend", "c2", "react-ui"),
    ];

    let chats = vec![
        Chat {
            id: "chat-1".to_string(),
            topic: Some("Design Review".to_string()),
            chat_type: None,
            created_date_time: None,
            last_updated_date_time: None,
            members: vec![],
        },
        Chat {
            id: "chat-2".to_string(),
            topic: Some("Standup".to_string()),
            chat_type: None,
            created_date_time: None,
            last_updated_date_time: None,
            members: vec![],
        },
    ];

    let state = make_state(teams, chats, vec![]);
    let lines = render_to_text(state, 80, 24, 0);
    let text = buffer_text(&lines);

    assert!(text.contains("Backend"), "Should show first team name");
    assert!(text.contains("Frontend"), "Should show second team name");
    assert!(
        text.contains("#api-dev"),
        "Channel should be prefixed with #"
    );
    assert!(
        text.contains("#react-ui"),
        "Channel should be prefixed with #"
    );
    assert!(text.contains("CHATS"), "Should show CHATS section header");
    assert!(
        text.contains("Design Review"),
        "Should show first chat name"
    );
    assert!(text.contains("Standup"), "Should show second chat name");
}

#[test]
fn render_message_with_reactions() {
    let team = make_team("t1", "Team", "c1", "General");

    let mut msg = make_message("m1", "Carol", "Great work!", "2025-01-15T10:00:00Z");
    msg.reactions = vec![
        ChatMessageReaction {
            reaction_type: Some("like".to_string()),
            user: None,
            created_date_time: None,
        },
        ChatMessageReaction {
            reaction_type: Some("like".to_string()),
            user: None,
            created_date_time: None,
        },
        ChatMessageReaction {
            reaction_type: Some("heart".to_string()),
            user: None,
            created_date_time: None,
        },
    ];

    let conv = make_channel_conv("t1", "c1", "General", vec![msg]);

    let state = make_state(vec![team], vec![], vec![conv]);
    let lines = render_to_text(state, 100, 24, 0);
    let text = buffer_text(&lines);

    assert!(text.contains("Great work!"), "Should show message body");
    assert!(text.contains("\u{1f44d}"), "Should show thumbs up emoji");
    assert!(text.contains("\u{2764}"), "Should show heart emoji");
}

#[test]
fn render_message_with_html() {
    let team = make_team("t1", "Team", "c1", "General");

    let mut msg = make_message("m1", "Dan", "", "2025-01-15T10:00:00Z");
    msg.body = Some(MessageBody {
        content_type: Some("html".to_string()),
        content: Some("<b>bold</b> and <br>newline".to_string()),
    });

    let conv = make_channel_conv("t1", "c1", "General", vec![msg]);

    let state = make_state(vec![team], vec![], vec![conv]);
    let lines = render_to_text(state, 100, 24, 0);
    let text = buffer_text(&lines);

    assert!(
        text.contains("bold"),
        "Should show stripped text content 'bold'"
    );
    assert!(!text.contains("<b>"), "Should not contain raw HTML tags");
    assert!(!text.contains("</b>"), "Should not contain raw HTML tags");
}

#[test]
fn render_message_with_attachment() {
    let team = make_team("t1", "Team", "c1", "General");

    let mut msg = make_message("m1", "Eve", "See attached", "2025-01-15T10:00:00Z");
    msg.attachments = vec![Attachment {
        id: Some("att-1".to_string()),
        content_type: Some("application/pdf".to_string()),
        content: None,
        name: Some("report.pdf".to_string()),
        content_url: Some("https://example.com/report.pdf".to_string()),
    }];

    let conv = make_channel_conv("t1", "c1", "General", vec![msg]);

    let state = make_state(vec![team], vec![], vec![conv]);
    let lines = render_to_text(state, 100, 24, 0);
    let text = buffer_text(&lines);

    assert!(
        text.contains("[@ report.pdf]"),
        "Should show attachment marker"
    );
}

#[test]
fn render_different_sizes() {
    let team = make_team("t1", "Team", "c1", "General");

    let messages = vec![make_message(
        "m1",
        "Frank",
        "Test message",
        "2025-01-15T10:00:00Z",
    )];

    let conv = make_channel_conv("t1", "c1", "General", messages);

    let state = make_state(vec![team], vec![], vec![conv]);

    // Small terminal
    let small = render_to_text(state.clone(), 60, 20, 0);
    let small_text = buffer_text(&small);
    assert!(
        small_text.contains("Trams"),
        "Small render should show header"
    );
    assert!(
        small_text.contains("Test message"),
        "Small render should show message"
    );

    // Large terminal
    let large = render_to_text(state, 200, 60, 0);
    let large_text = buffer_text(&large);
    assert!(
        large_text.contains("Trams"),
        "Large render should show header"
    );
    assert!(
        large_text.contains("Test message"),
        "Large render should show message"
    );
}

#[test]
fn capture_state_round_trip() {
    let team = CapturedTeamNode {
        team: Team {
            id: "t1".to_string(),
            display_name: Some("RoundTrip Team".to_string()),
            description: Some("A test team".to_string()),
        },
        channels: vec![Channel {
            id: "c1".to_string(),
            display_name: Some("general".to_string()),
            description: None,
            membership_type: None,
            team_id: String::new(),
        }],
    };

    let chats = vec![Chat {
        id: "chat-1".to_string(),
        topic: Some("Test Chat".to_string()),
        chat_type: None,
        created_date_time: None,
        last_updated_date_time: None,
        members: vec![ChatMember {
            id: Some("m1".to_string()),
            display_name: Some("Member One".to_string()),
            user_id: Some("u1".to_string()),
            email: None,
            roles: vec![],
        }],
    }];

    let conv = CapturedConversation {
        target: Some(ConversationRef::channel("t1".to_string(), "c1".to_string())),
        name: "general".to_string(),
        messages: vec![make_message(
            "msg-1",
            "Alice",
            "Round trip test",
            "2025-01-15T12:00:00Z",
        )],
    };

    let state = make_state(vec![team], chats, vec![conv]);

    let json = serde_json::to_string(&state).expect("Serialization should succeed");
    let restored: CapturedState =
        serde_json::from_str(&json).expect("Deserialization should succeed");

    assert_eq!(restored.user.id, state.user.id);
    assert_eq!(restored.user.display_name, state.user.display_name);
    assert_eq!(restored.teams.len(), state.teams.len());
    assert_eq!(restored.teams[0].team.id, state.teams[0].team.id);
    assert_eq!(
        restored.teams[0].team.display_name,
        state.teams[0].team.display_name
    );
    assert_eq!(
        restored.teams[0].channels.len(),
        state.teams[0].channels.len()
    );
    assert_eq!(restored.chats.len(), state.chats.len());
    assert_eq!(restored.chats[0].id, state.chats[0].id);
    assert_eq!(restored.chats[0].topic, state.chats[0].topic);
    assert_eq!(
        restored.chats[0].members.len(),
        state.chats[0].members.len()
    );
    assert_eq!(restored.conversations.len(), state.conversations.len());
    assert_eq!(
        restored.conversations[0].target.clone().unwrap(),
        state.conversations[0].target.clone().unwrap()
    );
    assert_eq!(restored.conversations[0].name, state.conversations[0].name);
    assert_eq!(
        restored.conversations[0].messages.len(),
        state.conversations[0].messages.len()
    );
    assert_eq!(
        restored.conversations[0].messages[0].id,
        state.conversations[0].messages[0].id
    );
}

#[test]
fn anonymize_scrambles_pii() {
    let real_user_id = "aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee";
    let real_name = "Alice Smith";
    let real_email = "alice.smith@megacorp.com";

    let team = CapturedTeamNode {
        team: Team {
            id: "real-team-guid".to_string(),
            display_name: Some("Secret Project".to_string()),
            description: Some("Top-secret description".to_string()),
        },
        channels: vec![Channel {
            id: "real-channel-guid".to_string(),
            display_name: Some("design-reviews".to_string()),
            description: Some("Channel desc".to_string()),
            membership_type: Some("standard".to_string()),
            team_id: String::new(),
        }],
    };

    let chats = vec![Chat {
        id: "real-chat-guid".to_string(),
        topic: Some("Sprint Planning".to_string()),
        chat_type: None,
        created_date_time: None,
        last_updated_date_time: None,
        members: vec![ChatMember {
            id: Some("member-guid-1".to_string()),
            display_name: Some(real_name.to_string()),
            user_id: Some(real_user_id.to_string()),
            email: Some(real_email.to_string()),
            roles: vec!["owner".to_string()],
        }],
    }];

    let mut msg = make_message(
        "real-msg-guid",
        real_name,
        "Confidential message content here",
        "2025-06-01T09:00:00Z",
    );
    // Set the sender's user ID to match the member for cross-ref testing.
    msg.from.as_mut().unwrap().user.as_mut().unwrap().id = Some(real_user_id.to_string());
    msg.subject = Some("Secret subject".to_string());
    msg.attachments = vec![Attachment {
        id: Some("att-real-guid".to_string()),
        content_type: Some("application/pdf".to_string()),
        content: None,
        name: Some("financials-q4.xlsx".to_string()),
        content_url: Some("https://megacorp.sharepoint.com/secret/file".to_string()),
    }];
    msg.mentions = vec![Mention {
        id: Some(0),
        mention_text: Some(real_name.to_string()),
        mentioned: Some(MentionedEntity {
            user: Some(UserIdentity {
                id: Some(real_user_id.to_string()),
                display_name: Some(real_name.to_string()),
                user_identity_type: None,
            }),
        }),
    }];

    let conv = make_channel_conv(
        "real-team-guid",
        "real-channel-guid",
        "design-reviews",
        vec![msg],
    );

    let mut state = CapturedState {
        user: User {
            id: real_user_id.to_string(),
            display_name: Some(real_name.to_string()),
            user_principal_name: Some(real_email.to_string()),
            mail: Some(real_email.to_string()),
        },
        teams: vec![team],
        chats,
        conversations: vec![conv],
    };

    capture::anonymize(&mut state);

    let json = serde_json::to_string(&state).unwrap();

    // Original PII must not appear anywhere.
    assert!(!json.contains(real_user_id), "User ID should be scrubbed");
    assert!(!json.contains(real_name), "Display name should be scrubbed");
    assert!(!json.contains(real_email), "Email should be scrubbed");
    assert!(
        !json.contains("Secret Project"),
        "Team name should be scrubbed"
    );
    assert!(
        !json.contains("Top-secret description"),
        "Team description should be cleared"
    );
    assert!(
        !json.contains("design-reviews"),
        "Channel name should be scrubbed"
    );
    assert!(
        !json.contains("Sprint Planning"),
        "Chat topic should be scrubbed"
    );
    assert!(
        !json.contains("Confidential message"),
        "Message body should be scrubbed"
    );
    assert!(
        !json.contains("Secret subject"),
        "Message subject should be scrubbed"
    );
    assert!(
        !json.contains("financials-q4.xlsx"),
        "Attachment name should be scrubbed"
    );
    assert!(
        !json.contains("megacorp.sharepoint.com"),
        "Attachment URL should be scrubbed"
    );
    assert!(
        !json.contains("real-team-guid"),
        "Team ID should be scrubbed"
    );
    assert!(
        !json.contains("real-channel-guid"),
        "Channel ID should be scrubbed"
    );
    assert!(
        !json.contains("real-chat-guid"),
        "Chat ID should be scrubbed"
    );
    assert!(
        !json.contains("real-msg-guid"),
        "Message ID should be scrubbed"
    );

    // Cross-reference consistency: the user ID in the message sender should match
    // the user ID in the chat member and the top-level user.
    let anon_user_id = &state.user.id;
    let msg_sender_id = state.conversations[0].messages[0]
        .from
        .as_ref()
        .unwrap()
        .user
        .as_ref()
        .unwrap()
        .id
        .as_ref()
        .unwrap();
    let chat_member_user_id = state.chats[0].members[0].user_id.as_ref().unwrap();
    let mention_user_id = state.conversations[0].messages[0].mentions[0]
        .mentioned
        .as_ref()
        .unwrap()
        .user
        .as_ref()
        .unwrap()
        .id
        .as_ref()
        .unwrap();

    assert_eq!(
        anon_user_id, msg_sender_id,
        "User ID in message sender should match top-level user"
    );
    assert_eq!(
        anon_user_id, chat_member_user_id,
        "User ID in chat member should match top-level user"
    );
    assert_eq!(
        anon_user_id, mention_user_id,
        "User ID in mention should match top-level user"
    );

    // Structural fields should be preserved.
    assert_eq!(
        state.conversations[0].target.as_ref().unwrap().kind(),
        "channel"
    );
    assert_eq!(
        state.conversations[0].messages[0].message_type,
        Some("message".to_string())
    );
    assert_eq!(state.chats[0].members[0].roles, vec!["owner".to_string()]);
    assert_eq!(
        state.teams[0].channels[0].membership_type,
        Some("standard".to_string())
    );
}

#[test]
fn legacy_fixture_format_still_loads() {
    // Fixtures captured before the conversation target became typed packed a
    // channel's two ids into one "team:channel" string under `id`. They must
    // keep working, so existing fixture files on disk are not invalidated.
    let legacy = r#"{
        "user": {"id": "u1", "displayName": "Test User"},
        "teams": [],
        "chats": [],
        "conversations": [
            {"kind": "channel", "id": "t1:c1", "name": "General", "messages": []},
            {"kind": "chat", "id": "19:abc@thread.v2", "name": "Alice", "messages": []}
        ]
    }"#;

    let state: CapturedState = serde_json::from_str(legacy).unwrap();
    assert_eq!(
        state.conversations[0].target.clone().unwrap(),
        ConversationRef::channel("t1", "c1")
    );
    assert_eq!(
        state.conversations[1].target.clone().unwrap(),
        ConversationRef::chat("19:abc@thread.v2")
    );
}

#[test]
fn typed_fixture_round_trips() {
    let state = make_state(
        vec![make_team("t1", "Team", "c1", "General")],
        vec![],
        vec![make_channel_conv("t1", "c1", "General", vec![])],
    );

    let json = serde_json::to_string(&state).unwrap();
    // The new form names the ids rather than packing them into one string.
    assert!(json.contains(r#""kind":"channel""#), "{json}");
    assert!(json.contains(r#""team_id":"t1""#), "{json}");
    assert!(json.contains(r#""channel_id":"c1""#), "{json}");

    let restored: CapturedState = serde_json::from_str(&json).unwrap();
    assert_eq!(
        restored.conversations[0].target.clone().unwrap(),
        ConversationRef::channel("t1", "c1")
    );
}

#[test]
fn one_unreadable_conversation_does_not_fail_the_whole_fixture() {
    // A fixture is often hand-edited or written by a different version. An entry
    // whose target cannot be understood loses only itself: the rest of the file
    // is still worth rendering.
    let mixed = r#"{
        "user": {"id": "u1", "displayName": "Test User"},
        "teams": [],
        "chats": [],
        "conversations": [
            {"kind": "meeting", "id": "whatever", "name": "Unknown kind", "messages": []},
            {"kind": "channel", "id": "nocolon", "name": "Malformed id", "messages": []},
            {"kind": "channel", "team_id": "t1", "channel_id": "c1", "name": "Good", "messages": []}
        ]
    }"#;

    let state: CapturedState = serde_json::from_str(mixed).expect("fixture still loads");
    assert_eq!(state.conversations.len(), 3);
    assert_eq!(state.conversations[0].target, None);
    assert_eq!(state.conversations[1].target, None);
    assert_eq!(
        state.conversations[2].target,
        Some(ConversationRef::channel("t1", "c1"))
    );
    // The names and messages of the unreadable entries survive.
    assert_eq!(state.conversations[0].name, "Unknown kind");
}

#[test]
fn an_unreadable_target_leaves_no_conversation_open() {
    let state: CapturedState = serde_json::from_str(
        r#"{"user": {"id": "u1"}, "teams": [], "chats": [],
            "conversations": [{"kind": "meeting", "name": "x", "messages": []}]}"#,
    )
    .unwrap();
    let app = state.into_app(0);
    assert_eq!(app.active, None);
}
