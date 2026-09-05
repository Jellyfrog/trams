//! Splicing a single changed message into the loaded conversation, as the
//! webhook path does instead of refetching a whole page.

use chrono::{Duration, Utc};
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

/// Like `msg`, but with an explicit age relative to now.
fn msg_aged(id: &str, body: &str, minutes_ago: i64) -> Message {
    Message {
        created_date_time: Some(Utc::now() - Duration::minutes(minutes_ago)),
        ..msg(id, body, None)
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

#[test]
fn an_insert_carries_the_selection_with_it() {
    // `selected_message` names a message, not a slot. An inbound message shifts
    // every index by one, and a selection left behind would send the next edit,
    // delete or reaction to the neighbouring message.
    let mut app = app_with(vec![
        msg_aged("m3", "third", 3),
        msg_aged("m2", "second", 4),
        msg_aged("m1", "first", 5),
    ]);
    app.selected_message = Some(1);
    let selected_id = app.messages[1].id.clone();

    assert!(app.upsert_message(msg_aged("m4", "fourth", 0)));

    let sel = app.selected_message.expect("selection survives the insert");
    assert_eq!(app.messages[sel].id, selected_id);
    assert_eq!(sel, 2);
}

#[test]
fn replacing_in_place_leaves_the_selection_alone() {
    let mut app = app_with(vec![msg("m2", "second", None), msg("m1", "first", None)]);
    app.selected_message = Some(1);

    assert!(app.upsert_message(msg("m2", "edited", None)));

    assert_eq!(app.selected_message, Some(1));
    assert_eq!(app.messages[1].id, "m1");
}

#[test]
fn a_message_older_than_the_page_falls_back_to_a_full_reload() {
    // An edit or reaction on history beyond the loaded page arrives as a
    // notification like any other. It is not the newest message, so hoisting it
    // to the top would draw week-old text under "Today".
    let mut app = app_with(vec![
        msg_aged("m2", "second", 10),
        msg_aged("m1", "first", 20),
    ]);

    assert!(!app.upsert_message(msg_aged("m0", "ancient", 10_000)));

    let ids: Vec<_> = app.messages.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(
        ids,
        ["m2", "m1"],
        "the list is left for the reload to replace"
    );
}

#[test]
fn a_message_with_no_timestamp_cannot_be_placed() {
    let mut app = app_with(vec![msg_aged("m1", "first", 5)]);
    let undated = Message {
        created_date_time: None,
        ..msg("m2", "second", None)
    };
    assert!(!app.upsert_message(undated));
}

#[test]
fn a_shrinking_list_clamps_the_selection() {
    // Paging in history then reloading leaves the newest page only. A selection
    // pointing past its end would index out of bounds on the next key press.
    let mut app = app_with((0..10).map(|i| msg(&format!("m{i}"), "x", None)).collect());
    app.selected_message = Some(9);

    app.set_messages((0..3).map(|i| msg(&format!("m{i}"), "x", None)).collect());

    let sel = app.selected_message.expect("still something selected");
    assert!(sel < app.messages.len(), "selection {sel} is out of range");
    assert_eq!(sel, 2);
}

#[test]
fn emptying_the_list_clears_the_selection() {
    let mut app = app_with(vec![msg("m1", "first", None)]);
    app.selected_message = Some(0);

    app.clear_messages();

    assert_eq!(app.selected_message, None);
}

#[test]
fn changing_the_list_invalidates_the_published_row_map() {
    // `message_rows` describes the frame last drawn. Leaving it in place across
    // a list change lets a click queued in the same loop iteration resolve
    // against indices that have already shifted.
    let mut app = app_with(vec![msg("m1", "first", None)]);
    app.message_rows = vec![Some(0), Some(0)];

    assert!(app.upsert_message(msg("m2", "second", None)));
    assert!(app.message_rows.is_empty());

    app.message_rows = vec![Some(0)];
    app.set_messages(vec![msg("m3", "third", None)]);
    assert!(app.message_rows.is_empty());
}
