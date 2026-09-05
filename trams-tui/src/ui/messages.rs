use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, List, ListItem, ListState};
use ratatui::Frame;
use ratatui_image::protocol::StatefulProtocol;
use ratatui_image::StatefulImage;

use chrono::{Datelike, Local};
use std::collections::HashMap;

use crate::app::{App, AppMode, CachedImage, Focus, REACTION_TYPES};
use std::collections::HashSet;

/// Tracked image position for overlay rendering.
struct ImageOverlay {
    /// URL key into the image cache.
    url: String,
    /// Line offset within the ListItem where the placeholder starts.
    line_offset: usize,
    /// Number of placeholder lines reserved.
    placeholder_rows: u16,
    /// Index in the visible items list.
    visible_index: usize,
}

/// Per-render values every message item needs, so they are computed once.
struct ItemCtx<'a> {
    app: &'a App,
    parents_with_replies: &'a HashSet<&'a str>,
    inner_width: u16,
    image_max_cols: u16,
}

pub fn render(frame: &mut Frame, app: &mut App, area: Rect) {
    let is_focused = app.focus == Focus::Messages || app.mode == AppMode::MessageSelect;

    let title = if app.mode == AppMode::MessageSelect {
        " SELECT: r=reply  e=edit  d=del  y=yank  o=url  a=attach  E=emoji  c=collapse  Esc=exit "
            .to_string()
    } else {
        format!(" {} ", app.active_name())
    };

    let border_style = if is_focused {
        Style::default().fg(Color::Cyan)
    } else {
        Style::default().fg(Color::DarkGray)
    };

    let block = Block::default()
        .title(title)
        .borders(Borders::ALL)
        .border_style(border_style);

    if app.loading {
        app.message_rows.clear();
        frame.render_widget(
            placeholder_list("Loading messages...", Color::Yellow, block),
            area,
        );
        return;
    }

    if app.messages.is_empty() {
        app.message_rows.clear();
        frame.render_widget(
            placeholder_list("No messages", Color::DarkGray, block),
            area,
        );
        return;
    }

    let inner_width = area.width.saturating_sub(2); // account for borders
    let visible_height = area.height.saturating_sub(2) as usize;
    let loading_more_offset = usize::from(app.loading_more);

    let Built {
        items,
        overlays,
        item_heights,
        owners,
        selected_item,
    } = build_items(app, inner_width);

    let total_lines: usize = item_heights.iter().sum();
    let items_offset = scroll_offsets(
        &item_heights,
        visible_height,
        app.message_scroll,
        app.newest_bottom,
    );

    let mut state = ListState::default();
    state.select(selected_item);
    *state.offset_mut() = items_offset;

    frame.render_stateful_widget(List::new(items).block(block), area, &mut state);

    // `List` rewrites the offset to keep the selected item on screen, so the
    // frame just drawn may not start where `scroll_offsets` said. Read back the
    // offset it settled on: everything derived from the frame — the row map, the
    // image overlays, and whether the oldest message is in view — has to
    // describe the frame that was actually drawn, not the one we asked for.
    let drawn_offset = state.offset().min(item_heights.len().saturating_sub(1));
    let lines_scrolled: usize = item_heights[..drawn_offset].iter().sum();

    app.at_oldest_message = if app.newest_bottom {
        drawn_offset <= loading_more_offset
    } else {
        let max_offset = total_lines.saturating_sub(visible_height);
        app.message_scroll >= max_offset && total_lines > visible_height
    };

    // Publish the exact screen-row -> message mapping so clicks land on the
    // message actually under the cursor, whatever its height.
    app.message_rows = visible_rows(&item_heights, &owners, drawn_offset, visible_height);

    render_image_overlays(
        frame,
        app,
        area,
        &overlays,
        &item_heights,
        lines_scrolled,
        visible_height,
    );
}

fn placeholder_list<'a>(text: &'a str, color: Color, block: Block<'a>) -> List<'a> {
    List::new(vec![ListItem::new(Line::from(Span::styled(
        text,
        Style::default().fg(color),
    )))])
    .block(block)
}

/// The widget list plus the bookkeeping the caller needs after it is built.
struct Built {
    items: Vec<ListItem<'static>>,
    /// Image placeholders to draw over once the list is rendered.
    overlays: Vec<ImageOverlay>,
    /// Rendered height of each item, in lines.
    item_heights: Vec<usize>,
    /// Original message index owning each item (`None` for separators and the
    /// spinner). Built by unzipping one paired vec, so an item cannot be added
    /// without its owner and silently misattribute every click below it.
    owners: Vec<Option<usize>>,
    /// Item index of the selected message, if any.
    selected_item: Option<usize>,
}

fn build_items(app: &App, inner_width: u16) -> Built {
    let mut visible = app.visible_messages();
    if app.newest_bottom {
        visible.reverse();
    }

    // Parents that have at least one reply — collected once instead of
    // rescanning every message for every message.
    let parents_with_replies: HashSet<&str> = app
        .messages
        .iter()
        .filter_map(|m| m.reply_to_id.as_deref())
        .collect();

    let ctx = ItemCtx {
        app,
        parents_with_replies: &parents_with_replies,
        inner_width,
        image_max_cols: inner_width.saturating_sub(4).max(10), // indent margin
    };

    let mut overlays: Vec<ImageOverlay> = Vec::new();
    // Each item paired with the message index that owns it, so the two cannot
    // drift apart; unzipped once at the end.
    let mut rows: Vec<(ListItem<'static>, Option<usize>)> = Vec::new();
    let mut selected_item = None;

    // If loading more messages, insert a spinner at the top (oldest end).
    if app.loading_more {
        rows.push((
            ListItem::new(Line::from(Span::styled(
                "Loading older messages...",
                Style::default().fg(Color::Yellow),
            ))),
            None,
        ));
    }

    // Hoisted out of the loop: it cannot change within one frame, and resolving
    // the local timezone is not free.
    let today = Local::now().date_naive();
    let mut prev_date: Option<chrono::NaiveDate> = None;
    for (orig_idx, msg, hidden_count) in visible.iter() {
        if let Some(sep) = date_separator(msg, &mut prev_date, today, inner_width) {
            rows.push((sep, None));
        }

        let item_index = rows.len();
        if app.selected_message == Some(*orig_idx) {
            selected_item = Some(item_index);
        }
        let item = message_item(
            &ctx,
            msg,
            *orig_idx,
            *hidden_count,
            item_index,
            &mut overlays,
        );
        rows.push((item, Some(*orig_idx)));
    }

    let (items, owners): (Vec<_>, Vec<_>) = rows.into_iter().unzip();
    let item_heights = items.iter().map(ListItem::height).collect();

    Built {
        items,
        overlays,
        item_heights,
        owners,
        selected_item,
    }
}

/// Separator item for the first message of a new day, if `msg` starts one.
fn date_separator(
    msg: &Message,
    prev_date: &mut Option<chrono::NaiveDate>,
    today: chrono::NaiveDate,
    inner_width: u16,
) -> Option<ListItem<'static>> {
    let dt = msg.created_date_time?;
    let msg_date = dt.with_timezone(&Local).date_naive();
    if *prev_date == Some(msg_date) {
        return None;
    }
    *prev_date = Some(msg_date);

    let yesterday = today - chrono::Duration::days(1);
    let label = if msg_date == today {
        "Today".to_string()
    } else if msg_date == yesterday {
        "Yesterday".to_string()
    } else if msg_date.year() != today.year() {
        msg_date.format("%A, %B %-d, %Y").to_string()
    } else {
        msg_date.format("%A, %B %-d").to_string()
    };

    let sep_width = inner_width.saturating_sub(2) as usize;
    let pad_total = sep_width.saturating_sub(label.len() + 2);
    let pad_left = pad_total / 2;
    let pad_right = pad_total - pad_left;
    let separator = format!("{} {label} {}", "─".repeat(pad_left), "─".repeat(pad_right));
    Some(ListItem::new(Line::from(Span::styled(
        separator,
        Style::default().fg(Color::DarkGray),
    ))))
}

/// Build the list item for a single message, recording any image placeholders.
fn message_item(
    ctx: &ItemCtx<'_>,
    msg: &Message,
    orig_idx: usize,
    hidden_count: Option<usize>,
    item_index: usize,
    overlays: &mut Vec<ImageOverlay>,
) -> ListItem<'static> {
    let app = ctx.app;
    let is_reply = msg.reply_to_id.is_some();
    let indent = if is_reply { "  " } else { "" };

    let timestamp = msg
        .created_date_time
        .map(|dt| dt.with_timezone(&Local).format("%H:%M").to_string())
        .unwrap_or_default();

    let sender = msg.sender_name().unwrap_or("Unknown").to_string();
    let rendered = &app.rendered[orig_idx];
    let content = rendered.text.as_str();

    let is_selected = app.mode == AppMode::MessageSelect && app.selected_message == Some(orig_idx);
    let reply_marker = if is_reply { "↳ " } else { "" };

    // Collapse indicator for parent messages that have replies.
    let collapse_indicator = if !is_reply && ctx.parents_with_replies.contains(msg.id.as_str()) {
        if app.collapsed_threads.contains(&msg.id) {
            "[▸] "
        } else {
            "[▾] "
        }
    } else {
        ""
    };

    let sender_color = if app.is_own_message(msg) {
        Color::Green
    } else if is_reply {
        Color::Blue
    } else {
        Color::Cyan
    };

    let mut lines = vec![Line::from(vec![
        Span::raw(indent.to_string()),
        Span::styled(
            collapse_indicator.to_string(),
            Style::default().fg(Color::Yellow),
        ),
        Span::styled(
            format!("{reply_marker}[{timestamp}] "),
            Style::default().fg(Color::DarkGray),
        ),
        Span::styled(
            sender,
            Style::default()
                .fg(sender_color)
                .add_modifier(Modifier::BOLD),
        ),
    ])];

    // Show subject (topic) for channel posts that have one.
    if let Some(subject) = msg
        .subject
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        lines.push(Line::from(vec![
            Span::raw(format!("{indent}  ")),
            Span::styled(
                subject.to_string(),
                Style::default()
                    .fg(Color::White)
                    .add_modifier(Modifier::BOLD),
            ),
        ]));
    }

    // Split content by newlines into separate lines.
    let content_lines: Vec<&str> = content.split('\n').collect();
    for (li, line_text) in content_lines.iter().enumerate() {
        let trimmed = line_text.trim();
        if trimmed.is_empty() {
            continue; // skip empty lines
        }
        let mut spans = vec![
            Span::raw(format!("{indent}  ")),
            Span::raw(trimmed.to_string()),
        ];
        // Append hidden count to the last content line.
        if li == content_lines.len() - 1 {
            if let Some(count) = hidden_count {
                spans.push(Span::styled(
                    format!(" (+{count} more)"),
                    Style::default()
                        .fg(Color::Yellow)
                        .add_modifier(Modifier::ITALIC),
                ));
            }
        }
        lines.push(Line::from(spans));
    }

    push_images(ctx, rendered, indent, item_index, &mut lines, overlays);

    // Render inline videos.
    for info in &rendered.video_infos {
        lines.push(Line::from(vec![
            Span::raw(format!("{indent}  ")),
            Span::styled(
                format!("[Video{info}]"),
                Style::default().fg(Color::Magenta),
            ),
        ]));
    }

    // Render attachments if present.
    for att in &msg.attachments {
        let is_card = att
            .content_type
            .as_deref()
            .is_some_and(|ct| ct.contains("card"));
        if is_card {
            let label = extract_card_title(att);
            lines.push(Line::from(vec![
                Span::raw(format!("{indent}  ")),
                Span::styled(format!("[CARD {label}]"), Style::default().fg(Color::Cyan)),
            ]));
        } else if let Some(ref name) = att.name {
            lines.push(Line::from(vec![
                Span::raw(format!("{indent}  ")),
                Span::styled(format!("[@ {name}]"), Style::default().fg(Color::Magenta)),
            ]));
        }
    }

    if let Some(reactions) = reaction_line(msg, indent) {
        lines.push(reactions);
    }

    // Highlight the reply target message when composing a reply.
    // Only the parent of a thread is highlighted.
    let is_reply_target = app.mode == AppMode::Input
        && msg.reply_to_id.is_none()
        && app.reply_context.as_ref().is_some_and(|ctx| {
            ctx.message_id == msg.id || msg.reply_to_id.as_deref() == Some(&ctx.message_id)
        });

    let mut style = Style::default();
    if is_selected {
        style = style.bg(Color::DarkGray);
    } else if is_reply_target {
        style = style.bg(Color::Rgb(40, 40, 60));
    }

    ListItem::new(wrap_lines(lines, ctx.inner_width as usize)).style(style)
}

/// Append inline image lines, reserving placeholder rows for images we can draw.
fn push_images(
    ctx: &ItemCtx<'_>,
    rendered: &crate::app::RenderedBody,
    indent: &str,
    item_index: usize,
    lines: &mut Vec<Line<'static>>,
    overlays: &mut Vec<ImageOverlay>,
) {
    let app = ctx.app;
    for img_url in &rendered.img_srcs {
        if !app.enable_images {
            // Show a text placeholder with the filename.
            let name = img_url
                .rsplit('/')
                .next()
                .and_then(|s| s.split('?').next())
                .unwrap_or("image");
            lines.push(Line::from(vec![
                Span::raw(format!("{indent}  ")),
                Span::styled(format!("[{name}]"), Style::default().fg(Color::Magenta)),
            ]));
            continue;
        }
        match app.image_cache.get(img_url.as_str()) {
            Some(CachedImage::Ready {
                img_width,
                img_height,
                ..
            }) => {
                let line_offset = lines.len();
                let rows = if let Some(picker) = &app.image_picker {
                    super::image::estimate_image_rows(
                        *img_width,
                        *img_height,
                        ctx.image_max_cols,
                        picker,
                    )
                } else {
                    4 // fallback
                };
                // Insert blank placeholder lines for the image.
                for _ in 0..rows {
                    lines.push(Line::from(""));
                }
                overlays.push(ImageOverlay {
                    url: img_url.clone(),
                    line_offset,
                    placeholder_rows: rows,
                    visible_index: item_index,
                });
            }
            Some(CachedImage::Loading) => lines.push(Line::from(Span::styled(
                format!("{indent}  [loading image...]"),
                Style::default().fg(Color::DarkGray),
            ))),
            Some(CachedImage::Failed) => lines.push(Line::from(Span::styled(
                format!("{indent}  [image failed to load]"),
                Style::default().fg(Color::Red),
            ))),
            None => lines.push(Line::from(Span::styled(
                format!("{indent}  [GIF]"),
                Style::default().fg(Color::DarkGray),
            ))),
        }
    }
}

/// One line summarising a message's reactions, if it has any.
fn reaction_line(msg: &Message, indent: &str) -> Option<Line<'static>> {
    if msg.reactions.is_empty() {
        return None;
    }
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for r in &msg.reactions {
        if let Some(ref rt) = r.reaction_type {
            *counts.entry(rt.as_str()).or_insert(0) += 1;
        }
    }
    if counts.is_empty() {
        return None;
    }

    let mut spans = vec![Span::raw(format!("{indent}  "))];
    for (emoji, api_type) in &REACTION_TYPES {
        // The API may return either the type name ("like") or
        // the emoji character ("👍") as reaction_type.
        let count = counts
            .get(api_type)
            .or_else(|| counts.get(emoji))
            .copied()
            .unwrap_or(0);
        if count > 0 {
            spans.push(Span::styled(
                format!("{emoji} {count}  "),
                Style::default().fg(Color::Yellow),
            ));
        }
    }
    Some(Line::from(spans))
}

/// The item index the viewport starts on.
///
/// Pure arithmetic over the item heights, so it can be tested on its own. The
/// lines above that item are its prefix sum, which the caller computes from the
/// offset the widget actually used.
fn scroll_offsets(
    item_heights: &[usize],
    visible_height: usize,
    scroll: usize,
    newest_bottom: bool,
) -> usize {
    let total_lines: usize = item_heights.iter().sum();
    if total_lines <= visible_height {
        return 0;
    }

    if newest_bottom {
        // Compute from the bottom to ensure newest messages are never clipped.
        // Accumulate item heights in reverse until we fill the viewport plus
        // the scroll offset (which represents lines scrolled toward older messages).
        let target = visible_height + scroll;
        let mut acc = 0usize;
        let mut idx = item_heights.len();
        for &h in item_heights.iter().rev() {
            if acc + h > target {
                break;
            }
            idx -= 1;
            acc += h;
        }
        // An item taller than the viewport fits nowhere, so the loop breaks on
        // its first step and leaves the offset past the end of the list. Show
        // that item clipped rather than scrolling off the list entirely.
        idx.min(item_heights.len() - 1)
    } else {
        let max_offset = total_lines.saturating_sub(visible_height);
        let offset = max_offset.min(scroll);
        let mut items_offset = 0;
        let mut lines = 0;
        for &h in item_heights {
            if lines + h > offset {
                break;
            }
            lines += h;
            items_offset += 1;
        }
        items_offset
    }
}

/// Map each visible screen row to the message index drawn on it.
///
/// Row 0 is the first row inside the pane's border, which is where the item at
/// `items_offset` starts. Rows covered by a date separator or the loading
/// spinner map to `None`, as do rows no item was drawn on.
///
/// Mirrors `List`'s own rule that an item which does not fully fit is not drawn
/// at all — mapping its rows anyway would hand clicks on blank space to a
/// message that is not on screen. The exception is the item at the offset,
/// which `List` shows (clipped) even when it is taller than the pane.
fn visible_rows(
    item_heights: &[usize],
    owners: &[Option<usize>],
    items_offset: usize,
    visible_height: usize,
) -> Vec<Option<usize>> {
    let mut rows = vec![None; visible_height];
    let mut screen_row = 0usize;
    for (i, (&height, &owner)) in item_heights
        .iter()
        .zip(owners)
        .enumerate()
        .skip(items_offset)
    {
        if screen_row + height > visible_height && i > items_offset {
            break;
        }
        // `min` clips the item at the offset, which `List` draws even when it is
        // taller than the pane.
        let end = (screen_row + height).min(visible_height);
        rows[screen_row..end].fill(owner);
        screen_row = end;
    }
    rows
}

/// Draw cached images over the placeholder rows reserved for them.
fn render_image_overlays(
    frame: &mut Frame,
    app: &mut App,
    area: Rect,
    overlays: &[ImageOverlay],
    item_heights: &[usize],
    lines_scrolled: usize,
    visible_height: usize,
) {
    if overlays.is_empty() {
        return;
    }
    let inner = Rect::new(
        area.x + 1,
        area.y + 1,
        area.width.saturating_sub(2),
        area.height.saturating_sub(2),
    );

    for overlay in overlays {
        // Sum the heights of all items before this one to find its first line.
        let lines_before_item: usize = item_heights[..overlay.visible_index].iter().sum();
        let abs_line_offset = lines_before_item + overlay.line_offset;

        // Apply scroll offset (use actual lines scrolled, not the line-based offset).
        if abs_line_offset < lines_scrolled {
            continue; // scrolled past
        }
        let screen_y = abs_line_offset - lines_scrolled;
        if screen_y >= visible_height {
            continue; // below visible area
        }

        let img_y = inner.y + screen_y as u16;
        let available_h = inner.bottom().saturating_sub(img_y);
        let img_h = overlay.placeholder_rows.min(available_h);
        if img_h == 0 {
            continue;
        }

        let img_area = Rect::new(inner.x, img_y, inner.width, img_h);
        if let Some(CachedImage::Ready { protocol, .. }) = app.image_cache.get_mut(&overlay.url) {
            let image_widget: StatefulImage<StatefulProtocol> = StatefulImage::default();
            frame.render_stateful_widget(image_widget, img_area, protocol.as_mut());
        }
    }
}

use unicode_width::UnicodeWidthStr;

/// Wrap lines that exceed `max_width` by splitting them into multiple lines.
/// Continuation lines are indented with the same leading whitespace as the original.
fn wrap_lines(lines: Vec<Line<'_>>, max_width: usize) -> Vec<Line<'_>> {
    let mut out = Vec::with_capacity(lines.len());
    for line in lines {
        // Compute total display width across all spans.
        let total_width: usize = line.spans.iter().map(|s| s.content.width()).sum();
        if total_width <= max_width {
            out.push(line);
            continue;
        }
        // Flatten all spans into a single styled-char sequence, then re-split.
        let mut chars: Vec<(char, Style)> = Vec::new();
        for span in &line.spans {
            let style = span.style;
            for c in span.content.chars() {
                chars.push((c, style));
            }
        }
        // Determine indent: leading whitespace from the first span.
        let indent: String = {
            let first_content = &line.spans[0].content;
            first_content
                .chars()
                .take_while(|c| c.is_whitespace())
                .collect()
        };
        let indent_width = indent.width();

        let mut col = 0;
        let mut current_spans: Vec<Span> = Vec::new();
        let mut current_text = String::new();
        let mut current_style = chars.first().map(|(_, s)| *s).unwrap_or_default();
        let mut first_line = true;

        for (ch, style) in &chars {
            let ch_width = unicode_width::UnicodeWidthChar::width(*ch).unwrap_or(0);
            let limit = if first_line {
                max_width
            } else {
                max_width.saturating_sub(indent_width)
            };
            if col + ch_width > limit && col > 0 {
                // Flush current span and emit line.
                if !current_text.is_empty() {
                    current_spans.push(Span::styled(
                        std::mem::take(&mut current_text),
                        current_style,
                    ));
                }
                out.push(Line::from(current_spans));
                current_spans = vec![Span::raw(indent.clone())];
                col = indent_width;
                first_line = false;
            }
            if *style != current_style {
                if !current_text.is_empty() {
                    current_spans.push(Span::styled(
                        std::mem::take(&mut current_text),
                        current_style,
                    ));
                }
                current_style = *style;
            }
            current_text.push(*ch);
            col += ch_width;
        }
        // Flush remainder.
        if !current_text.is_empty() {
            current_spans.push(Span::styled(current_text, current_style));
        }
        if !current_spans.is_empty() {
            out.push(Line::from(current_spans));
        }
    }
    out
}

use trams_api::models::{Attachment, Message};

/// Extract a display title from a card attachment's JSON content.
fn extract_card_title(att: &Attachment) -> String {
    if let Some(ref content) = att.content {
        // The content is a JSON string; look for common card fields.
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(content) {
            // O365 connector cards use "title" or "summary".
            if let Some(title) = v
                .get("title")
                .or_else(|| v.get("summary"))
                .and_then(|t| t.as_str())
            {
                if !title.is_empty() {
                    return title.to_string();
                }
            }
            // Adaptive cards may have a "body" array with a text element.
            if let Some(body) = v.get("body").and_then(|b| b.as_array()) {
                for elem in body {
                    if let Some(text) = elem.get("text").and_then(|t| t.as_str()) {
                        if !text.is_empty() {
                            return text.to_string();
                        }
                    }
                }
            }
        }
    }
    // Fall back to content type name.
    att.content_type
        .as_deref()
        .unwrap_or("card")
        .rsplit('.')
        .next()
        .unwrap_or("card")
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::{scroll_offsets, visible_rows};

    #[test]
    fn no_scroll_when_content_fits() {
        assert_eq!(scroll_offsets(&[3, 2, 4], 20, 0, true), 0);
        assert_eq!(scroll_offsets(&[3, 2, 4], 20, 5, false), 0);
    }

    #[test]
    fn newest_bottom_anchors_to_the_last_line() {
        // 4 items of 3 lines = 12 lines in a 6-line viewport: the last two fit.
        let heights = [3, 3, 3, 3];
        assert_eq!(scroll_offsets(&heights, 6, 0, true), 2);
        // Scrolling back by one item's worth reveals the item above it.
        assert_eq!(scroll_offsets(&heights, 6, 3, true), 1);
    }

    #[test]
    fn oldest_first_advances_by_whole_items() {
        let heights = [3, 3, 3, 3];
        assert_eq!(scroll_offsets(&heights, 6, 0, false), 0);
        assert_eq!(scroll_offsets(&heights, 6, 3, false), 1);
        // Scroll past the end clamps to the last full screen.
        assert_eq!(scroll_offsets(&heights, 6, 99, false), 2);
    }

    #[test]
    fn rows_map_to_the_message_drawn_on_them() {
        // A separator (None) then two messages of differing height.
        let heights = [1, 2, 4];
        let owners = [None, Some(7), Some(9)];
        let rows = visible_rows(&heights, &owners, 0, 7);
        assert_eq!(
            rows,
            vec![
                None,    // separator
                Some(7), // first message, line 1
                Some(7), // first message, line 2
                Some(9), // second message, lines 1-4
                Some(9),
                Some(9),
                Some(9),
            ]
        );
    }

    #[test]
    fn rows_start_at_the_item_the_viewport_starts_on() {
        let heights = [1, 2, 4];
        let owners = [None, Some(7), Some(9)];
        // Scrolled past the separator and the first message.
        assert_eq!(visible_rows(&heights, &owners, 2, 4), vec![Some(9); 4]);
    }

    #[test]
    fn rows_are_padded_when_content_is_short() {
        let rows = visible_rows(&[2], &[Some(1)], 0, 5);
        assert_eq!(rows, vec![Some(1), Some(1), None, None, None]);
    }

    #[test]
    fn rows_stop_at_an_item_that_does_not_fully_fit() {
        // `List` skips an item that does not fit in the remaining height, so the
        // rows it would have covered are blank. Mapping them anyway would hand a
        // click on empty space to a message that is not on screen.
        let heights = [3, 3, 3];
        let owners = [Some(0), Some(1), Some(2)];
        assert_eq!(
            visible_rows(&heights, &owners, 0, 7),
            vec![
                Some(0),
                Some(0),
                Some(0),
                Some(1),
                Some(1),
                Some(1),
                None, // item 2 does not fit, so nothing is drawn here
            ]
        );
    }

    #[test]
    fn the_first_item_is_mapped_even_when_taller_than_the_pane() {
        // `List` draws the item at the offset clipped rather than nothing at
        // all, so its visible rows are still clickable.
        assert_eq!(visible_rows(&[10], &[Some(4)], 0, 3), vec![Some(4); 3]);
    }

    #[test]
    fn an_item_taller_than_the_pane_stays_on_screen() {
        // Accumulating from the bottom, a single over-tall item fits nowhere and
        // used to leave the offset past the end of the list — which blanks the
        // pane and makes every row unclickable.
        let heights = [3, 20];
        let items_offset = scroll_offsets(&heights, 10, 0, true);
        assert!(items_offset < heights.len());
        assert_eq!(items_offset, 1);

        // Same when it is the only item.
        assert_eq!(scroll_offsets(&[41], 17, 0, true), 0);
    }
}
