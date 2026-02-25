use chrono::Utc;
use ratatui::backend::TestBackend;
use ratatui::Terminal;
use trams_api::models::{
    Attachment, Channel, Chat, ChatMember, ChatMessageReaction, Mention, MentionedEntity, Message,
    MessageBody, MessageFrom, Team, User, UserIdentity,
};
use trams_tui::app::{ActiveConversation, App, AppMode, Focus, TeamNode};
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
    let mut app = App::new();
    app.user = Some(state.user);
    app.mode = AppMode::Normal;
    app.focus = Focus::Sidebar;
    app.connected = true;
    app.enable_images = false;

    for node in &state.teams {
        let mut channels = node.channels.clone();
        for ch in &mut channels {
            ch.team_id = node.team.id.clone();
        }
        app.teams.push(TeamNode {
            team: node.team.clone(),
            channels,
            collapsed: false,
        });
    }

    app.chats = state.chats;
    app.rebuild_sidebar();

    if let Some(conv) = state.conversations.get(conversation_idx) {
        app.messages = conv.messages.clone();
        match conv.kind.as_str() {
            "channel" => {
                if let Some((team_id, channel_id)) = conv.id.split_once(':') {
                    app.active = ActiveConversation::Channel {
                        team_id: team_id.to_string(),
                        channel_id: channel_id.to_string(),
                    };
                }
            }
            "chat" => {
                app.active = ActiveConversation::Chat {
                    chat_id: conv.id.clone(),
                };
            }
            _ => {}
        }
    }

    let backend = TestBackend::new(width, height);
    let mut terminal = Terminal::new(backend).expect("Failed to create terminal");

    terminal
        .draw(|frame| trams_tui::ui::render(frame, &mut app))
        .expect("Failed to render");

    let buffer = terminal.backend().buffer();
    let mut lines = Vec::new();
    for y in 0..buffer.area.height {
        let mut line = String::new();
        for x in 0..buffer.area.width {
            let cell = &buffer[(x, y)];
            line.push_str(cell.symbol());
        }
        lines.push(line.trim_end().to_string());
    }
    lines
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
    let team = CapturedTeamNode {
        team: Team {
            id: "team-1".to_string(),
            display_name: Some("Engineering".to_string()),
            description: None,
        },
        channels: vec![Channel {
            id: "ch-1".to_string(),
            display_name: Some("General".to_string()),
            description: None,
            membership_type: None,
            team_id: String::new(),
        }],
    };

    let messages = vec![
        make_message("m1", "Alice", "Hello everyone!", "2025-01-15T10:00:00Z"),
        make_message("m2", "Bob", "Hey Alice!", "2025-01-15T10:01:00Z"),
    ];

    let conv = CapturedConversation {
        kind: "channel".to_string(),
        id: "team-1:ch-1".to_string(),
        name: "General".to_string(),
        messages,
    };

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
        CapturedTeamNode {
            team: Team {
                id: "t1".to_string(),
                display_name: Some("Backend".to_string()),
                description: None,
            },
            channels: vec![Channel {
                id: "c1".to_string(),
                display_name: Some("api-dev".to_string()),
                description: None,
                membership_type: None,
                team_id: String::new(),
            }],
        },
        CapturedTeamNode {
            team: Team {
                id: "t2".to_string(),
                display_name: Some("Frontend".to_string()),
                description: None,
            },
            channels: vec![Channel {
                id: "c2".to_string(),
                display_name: Some("react-ui".to_string()),
                description: None,
                membership_type: None,
                team_id: String::new(),
            }],
        },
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
    let team = CapturedTeamNode {
        team: Team {
            id: "t1".to_string(),
            display_name: Some("Team".to_string()),
            description: None,
        },
        channels: vec![Channel {
            id: "c1".to_string(),
            display_name: Some("General".to_string()),
            description: None,
            membership_type: None,
            team_id: String::new(),
        }],
    };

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

    let conv = CapturedConversation {
        kind: "channel".to_string(),
        id: "t1:c1".to_string(),
        name: "General".to_string(),
        messages: vec![msg],
    };

    let state = make_state(vec![team], vec![], vec![conv]);
    let lines = render_to_text(state, 100, 24, 0);
    let text = buffer_text(&lines);

    assert!(text.contains("Great work!"), "Should show message body");
    assert!(text.contains("\u{1f44d}"), "Should show thumbs up emoji");
    assert!(text.contains("\u{2764}"), "Should show heart emoji");
}

#[test]
fn render_message_with_html() {
    let team = CapturedTeamNode {
        team: Team {
            id: "t1".to_string(),
            display_name: Some("Team".to_string()),
            description: None,
        },
        channels: vec![Channel {
            id: "c1".to_string(),
            display_name: Some("General".to_string()),
            description: None,
            membership_type: None,
            team_id: String::new(),
        }],
    };

    let mut msg = make_message("m1", "Dan", "", "2025-01-15T10:00:00Z");
    msg.body = Some(MessageBody {
        content_type: Some("html".to_string()),
        content: Some("<b>bold</b> and <br>newline".to_string()),
    });

    let conv = CapturedConversation {
        kind: "channel".to_string(),
        id: "t1:c1".to_string(),
        name: "General".to_string(),
        messages: vec![msg],
    };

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
    let team = CapturedTeamNode {
        team: Team {
            id: "t1".to_string(),
            display_name: Some("Team".to_string()),
            description: None,
        },
        channels: vec![Channel {
            id: "c1".to_string(),
            display_name: Some("General".to_string()),
            description: None,
            membership_type: None,
            team_id: String::new(),
        }],
    };

    let mut msg = make_message("m1", "Eve", "See attached", "2025-01-15T10:00:00Z");
    msg.attachments = vec![Attachment {
        id: Some("att-1".to_string()),
        content_type: Some("application/pdf".to_string()),
        content: None,
        name: Some("report.pdf".to_string()),
        content_url: Some("https://example.com/report.pdf".to_string()),
    }];

    let conv = CapturedConversation {
        kind: "channel".to_string(),
        id: "t1:c1".to_string(),
        name: "General".to_string(),
        messages: vec![msg],
    };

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
    let team = CapturedTeamNode {
        team: Team {
            id: "t1".to_string(),
            display_name: Some("Team".to_string()),
            description: None,
        },
        channels: vec![Channel {
            id: "c1".to_string(),
            display_name: Some("General".to_string()),
            description: None,
            membership_type: None,
            team_id: String::new(),
        }],
    };

    let messages = vec![make_message(
        "m1",
        "Frank",
        "Test message",
        "2025-01-15T10:00:00Z",
    )];

    let conv = CapturedConversation {
        kind: "channel".to_string(),
        id: "t1:c1".to_string(),
        name: "General".to_string(),
        messages,
    };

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
        kind: "channel".to_string(),
        id: "t1:c1".to_string(),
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
    assert_eq!(restored.conversations[0].kind, state.conversations[0].kind);
    assert_eq!(restored.conversations[0].id, state.conversations[0].id);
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

    let conv = CapturedConversation {
        kind: "channel".to_string(),
        id: "real-team-guid:real-channel-guid".to_string(),
        name: "design-reviews".to_string(),
        messages: vec![msg],
    };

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
    assert_eq!(state.conversations[0].kind, "channel");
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
