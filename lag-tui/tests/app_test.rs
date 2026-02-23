use lag_api::models::{Channel, Chat, ChatType, Team};

// We need to test the app module, but since it's in the binary crate,
// we'll test the logic that can be extracted. For now, test the core types.

#[test]
fn team_deserialize() {
    let json = r#"{"id": "t1", "displayName": "Dev"}"#;
    let team: Team = serde_json::from_str(json).unwrap();
    assert_eq!(team.id, "t1");
}

#[test]
fn channel_deserialize() {
    let json = r#"{"id": "c1", "displayName": "General"}"#;
    let channel: Channel = serde_json::from_str(json).unwrap();
    assert_eq!(channel.id, "c1");
}

#[test]
fn chat_types() {
    let one_on_one: Chat =
        serde_json::from_str(r#"{"id": "c1", "chatType": "oneOnOne"}"#).unwrap();
    assert_eq!(one_on_one.chat_type, Some(ChatType::OneOnOne));

    let group: Chat = serde_json::from_str(r#"{"id": "c2", "chatType": "group"}"#).unwrap();
    assert_eq!(group.chat_type, Some(ChatType::Group));

    let meeting: Chat =
        serde_json::from_str(r#"{"id": "c3", "chatType": "meeting"}"#).unwrap();
    assert_eq!(meeting.chat_type, Some(ChatType::Meeting));

    let unknown: Chat =
        serde_json::from_str(r#"{"id": "c4", "chatType": "somethingNew"}"#).unwrap();
    assert_eq!(unknown.chat_type, Some(ChatType::Unknown));
}
