//! Splicing a single changed message into the loaded conversation, as the
//! webhook path does instead of refetching a whole page.

use chrono::Utc;
use trams_api::models::{Message, MessageBody};
use trams_tui::app::App;

fn msg(id: &str, body: &str, reply_to: Option<&str>) -> Message {
    Message {
        id: id.to_string(),
        reply_to_id: reply_to.map(str::to_string),
        from: None,
        body: Some(MessageBody {
            content_type: Some("html".to_string()),
            content: Some(body.to_string()),
        }),
        created_date_time: Some(Utc::now()),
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

fn app_with(messages: Vec<Message>) -> App {
    let mut app = App::new();
    app.set_messages(messages);
    app
}

#[test]
fn new_message_is_inserted_as_newest() {
    let mut app = app_with(vec![msg("m2", "second", None), msg("m1", "first", None)]);

    assert!(app.upsert_message(msg("m3", "third", None)));

    // The list is newest-first, so a new message goes to the front.
    let ids: Vec<_> = app.messages.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(ids, ["m3", "m2", "m1"]);
    // The derived bodies stay index-aligned with the messages.
    assert_eq!(app.rendered.len(), app.messages.len());
    assert_eq!(app.rendered[0].text, "third");
}

#[test]
fn existing_message_is_replaced_in_place() {
    let mut app = app_with(vec![msg("m2", "second", None), msg("m1", "first", None)]);

    assert!(app.upsert_message(msg("m1", "first, edited", None)));

    let ids: Vec<_> = app.messages.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(ids, ["m2", "m1"], "an edit must not reorder the list");
    assert_eq!(app.rendered[1].text, "first, edited");
    assert_eq!(app.rendered.len(), 2);
}

#[test]
fn edit_refreshes_the_derived_body() {
    let mut app = app_with(vec![msg("m1", "<p>before</p>", None)]);
    assert_eq!(app.rendered[0].text, "before");

    assert!(app.upsert_message(msg("m1", r#"<p>after</p><img src="http://x/i.png">"#, None)));

    assert_eq!(app.rendered[0].text, "after");
    assert_eq!(app.rendered[0].img_srcs, ["http://x/i.png"]);
}

#[test]
fn an_unseen_reply_falls_back_to_a_full_reload() {
    let mut app = app_with(vec![msg("m1", "parent", None)]);

    // A reply needs the thread ordering only a full page fetch provides.
    assert!(!app.upsert_message(msg("r1", "a reply", Some("m1"))));
    // Nothing was inserted, so the caller can safely refetch.
    assert_eq!(app.messages.len(), 1);
    assert_eq!(app.rendered.len(), 1);
}

#[test]
fn an_already_loaded_reply_is_still_updated_in_place() {
    let mut app = app_with(vec![
        msg("m1", "parent", None),
        msg("r1", "a reply", Some("m1")),
    ]);

    assert!(app.upsert_message(msg("r1", "an edited reply", Some("m1"))));

    assert_eq!(app.messages.len(), 2);
    assert_eq!(app.rendered[1].text, "an edited reply");
}

#[test]
fn removing_a_message_keeps_derived_bodies_aligned() {
    let mut app = app_with(vec![
        msg("m3", "third", None),
        msg("m2", "second", None),
        msg("m1", "first", None),
    ]);

    app.remove_message(1);

    let ids: Vec<_> = app.messages.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(ids, ["m3", "m1"]);
    let texts: Vec<_> = app.rendered.iter().map(|r| r.text.as_str()).collect();
    assert_eq!(texts, ["third", "first"]);
}
