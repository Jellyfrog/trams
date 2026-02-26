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
        let loading = List::new(vec![ListItem::new(Line::from(Span::styled(
            "Loading messages...",
            Style::default().fg(Color::Yellow),
        )))])
        .block(block);
        frame.render_widget(loading, area);
        return;
    }

    if app.messages.is_empty() {
        let empty = List::new(vec![ListItem::new(Line::from(Span::styled(
            "No messages",
            Style::default().fg(Color::DarkGray),
        )))])
        .block(block);
        frame.render_widget(empty, area);
        return;
    }

    let mut visible = app.visible_messages();
    if app.newest_bottom {
        visible.reverse();
    }

    let inner_width = area.width.saturating_sub(2); // account for borders

    // Loading-more spinner at the top (oldest end) of the message list.
    let loading_more_offset = if app.loading_more {
        1usize // one extra item prepended
    } else {
        0
    };
    let image_max_cols = inner_width.saturating_sub(4).max(10); // indent margin

    // Build items and track image overlay positions.
    let mut overlays: Vec<ImageOverlay> = Vec::new();
    let mut items: Vec<ListItem> = Vec::new();

    // If loading more messages, insert a spinner at the top.
    if app.loading_more {
        items.push(ListItem::new(Line::from(Span::styled(
            "Loading older messages...",
            Style::default().fg(Color::Yellow),
        ))));
    }

    // Map from visible message index to items index (accounting for date separators and spinner).
    let mut msg_to_item: Vec<usize> = Vec::new();
    let mut prev_date: Option<chrono::NaiveDate> = None;
    let today = Local::now().date_naive();
    let yesterday = today - chrono::Duration::days(1);

    for (vi, (orig_idx, msg, hidden_count)) in visible.iter().enumerate() {
        // Insert date separator when the day changes.
        if let Some(dt) = msg.created_date_time {
            let msg_date = dt.with_timezone(&Local).date_naive();
            if prev_date != Some(msg_date) {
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
                let separator =
                    format!("{} {label} {}", "─".repeat(pad_left), "─".repeat(pad_right),);
                items.push(ListItem::new(Line::from(Span::styled(
                    separator,
                    Style::default().fg(Color::DarkGray),
                ))));
                prev_date = Some(msg_date);
            }
        }

        msg_to_item.push(items.len());

        {
            let is_reply = msg.reply_to_id.is_some();
            let indent = if is_reply { "  " } else { "" };

            let timestamp = msg
                .created_date_time
                .map(|dt| dt.with_timezone(&Local).format("%H:%M").to_string())
                .unwrap_or_default();

            let sender = msg
                .from
                .as_ref()
                .and_then(|f| {
                    f.user
                        .as_ref()
                        .and_then(|u| u.display_name.clone())
                        .or_else(|| f.application.as_ref().and_then(|a| a.display_name.clone()))
                })
                .unwrap_or_else(|| "Unknown".into());

            let raw_content = msg
                .body
                .as_ref()
                .and_then(|b| b.content.clone())
                .unwrap_or_default();

            let content = strip_html(&raw_content);

            let is_selected =
                app.mode == AppMode::MessageSelect && app.selected_message == Some(*orig_idx);

            let reply_marker = if is_reply { "↳ " } else { "" };

            // Collapse indicator for parent messages that have replies.
            let collapse_indicator = if !is_reply {
                let has_replies = app
                    .messages
                    .iter()
                    .any(|m| m.reply_to_id.as_deref() == Some(&msg.id));
                if has_replies {
                    if app.collapsed_threads.contains(&msg.id) {
                        "[▸] "
                    } else {
                        "[▾] "
                    }
                } else {
                    ""
                }
            } else {
                ""
            };

            let is_own = app.is_own_message(msg);
            let sender_color = if is_own {
                Color::Green
            } else if is_reply {
                Color::Blue
            } else {
                Color::Cyan
            };

            let header_line = Line::from(vec![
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
            ]);

            // Show subject (topic) for channel posts that have one.
            let subject_line = msg.subject.as_deref().and_then(|s| {
                let s = s.trim();
                if s.is_empty() {
                    None
                } else {
                    Some(Line::from(vec![
                        Span::raw(format!("{indent}  ")),
                        Span::styled(
                            s.to_string(),
                            Style::default()
                                .fg(Color::White)
                                .add_modifier(Modifier::BOLD),
                        ),
                    ]))
                }
            });

            let mut lines = vec![header_line];
            if let Some(subj) = subject_line {
                lines.push(subj);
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

            // Render inline images/GIFs.
            let img_srcs = extract_img_srcs(&raw_content);
            for img_url in &img_srcs {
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
                                image_max_cols,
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
                            visible_index: msg_to_item[vi],
                        });
                    }
                    Some(CachedImage::Loading) => {
                        lines.push(Line::from(Span::styled(
                            format!("{indent}  [loading image...]"),
                            Style::default().fg(Color::DarkGray),
                        )));
                    }
                    Some(CachedImage::Failed) => {
                        lines.push(Line::from(Span::styled(
                            format!("{indent}  [image failed to load]"),
                            Style::default().fg(Color::Red),
                        )));
                    }
                    None => {
                        lines.push(Line::from(Span::styled(
                            format!("{indent}  [GIF]"),
                            Style::default().fg(Color::DarkGray),
                        )));
                    }
                }
            }

            // Render inline videos.
            let video_infos = extract_video_info(&raw_content);
            for info in &video_infos {
                lines.push(Line::from(vec![
                    Span::raw(format!("{indent}  ")),
                    Span::styled(
                        format!("[Video{}]", info),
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

            // Render reactions if present.
            if !msg.reactions.is_empty() {
                let mut counts: HashMap<&str, usize> = HashMap::new();
                for r in &msg.reactions {
                    if let Some(ref rt) = r.reaction_type {
                        *counts.entry(rt.as_str()).or_insert(0) += 1;
                    }
                }
                if !counts.is_empty() {
                    let mut reaction_spans = vec![Span::raw(format!("{indent}  "))];
                    for (emoji, api_type) in &REACTION_TYPES {
                        // The API may return either the type name ("like") or
                        // the emoji character ("👍") as reaction_type.
                        let count = counts
                            .get(api_type)
                            .or_else(|| counts.get(emoji))
                            .copied()
                            .unwrap_or(0);
                        if count > 0 {
                            reaction_spans.push(Span::styled(
                                format!("{emoji} {count}  "),
                                Style::default().fg(Color::Yellow),
                            ));
                        }
                    }
                    lines.push(Line::from(reaction_spans));
                }
            }

            // Highlight the reply target message when composing a reply.
            let is_reply_target = app.mode == AppMode::Input
                && app.reply_context.is_some()
                && app
                    .reply_context
                    .as_ref()
                    .map(|ctx| {
                        ctx.message_id == msg.id
                            || msg.reply_to_id.as_deref() == Some(&ctx.message_id)
                    })
                    .unwrap_or(false)
                && msg.reply_to_id.is_none(); // only highlight parent

            let mut style = Style::default();
            if is_selected {
                style = style.bg(Color::DarkGray);
            } else if is_reply_target {
                style = style.bg(Color::Rgb(40, 40, 60));
            }

            let lines = wrap_lines(lines, inner_width as usize);
            items.push(ListItem::new(lines).style(style));
        }
    }

    // Compute heights of each item (number of lines).
    let item_heights: Vec<usize> = items.iter().map(|item| item.height()).collect();

    let visible_height = area.height.saturating_sub(2) as usize;
    let total_lines: usize = item_heights.iter().sum();

    // Convert to item-based offset for the List widget.
    // Track the total height of items before the first visible item for overlay positioning.
    let (items_offset, lines_scrolled) = if total_lines > visible_height {
        if app.newest_bottom {
            // Compute from the bottom to ensure newest messages are never clipped.
            // Accumulate item heights in reverse until we fill the viewport plus
            // the scroll offset (which represents lines scrolled toward older messages).
            let target = visible_height + app.message_scroll;
            let mut acc = 0usize;
            let mut idx = item_heights.len();
            for &h in item_heights.iter().rev() {
                if acc + h > target {
                    break;
                }
                idx -= 1;
                acc += h;
            }
            (idx, total_lines - acc)
        } else {
            let max_offset = total_lines.saturating_sub(visible_height);
            let offset = max_offset.min(app.message_scroll);
            let mut io = 0;
            let mut ls = 0;
            for &h in &item_heights {
                if ls + h > offset {
                    break;
                }
                ls += h;
                io += 1;
            }
            (io, ls)
        }
    } else {
        (0, 0)
    };

    // Precompute at_oldest before dropping `visible`.
    let at_oldest = if app.newest_bottom {
        items_offset <= loading_more_offset
    } else {
        let max_offset = total_lines.saturating_sub(visible_height);
        app.message_scroll >= max_offset && total_lines > visible_height
    };

    // Map selected_message (original index) to items index for the list state.
    let mut state = ListState::default();
    if let Some(selected) = app.selected_message {
        if let Some(vi) = visible.iter().position(|(orig, _, _)| *orig == selected) {
            state.select(Some(msg_to_item[vi]));
        }
    }
    drop(visible);

    // Set the flag now that `visible` is no longer borrowed.
    app.at_oldest_message = at_oldest;

    let list = List::new(items).block(block);

    *state.offset_mut() = items_offset;

    frame.render_stateful_widget(list, area, &mut state);

    // Overlay pass: render images at their placeholder positions.
    if !overlays.is_empty() {
        let inner = Rect::new(
            area.x + 1,
            area.y + 1,
            area.width.saturating_sub(2),
            area.height.saturating_sub(2),
        );

        for overlay in &overlays {
            // Compute the Y offset of this item's placeholder within the list.
            // Sum the heights of all items before this one.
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

            if let Some(CachedImage::Ready { protocol, .. }) = app.image_cache.get_mut(&overlay.url)
            {
                let image_widget: StatefulImage<StatefulProtocol> = StatefulImage::default();
                frame.render_stateful_widget(image_widget, img_area, protocol.as_mut());
            }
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

use trams_api::models::Attachment;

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

/// Extract `src` URLs from HTML tags matching a given tag name (e.g. `img`, `video`).
fn extract_tag_srcs(html: &str, tag_name: &str) -> Vec<String> {
    let mut urls = Vec::new();
    let needle = format!("<{tag_name} ");
    let mut search = html;
    while let Some(pos) = search.find(&needle) {
        let rest = &search[pos..];
        let tag_end = rest.find('>').unwrap_or(rest.len());
        let tag = &rest[..tag_end];

        if let Some(src_pos) = tag.find("src=\"") {
            let val_start = src_pos + 5;
            if let Some(val_end) = tag[val_start..].find('"') {
                let url = &tag[val_start..val_start + val_end];
                if url.starts_with("https://") || url.starts_with("http://") {
                    urls.push(url.to_string());
                }
            }
        }

        search = &search[pos + needle.len()..];
    }
    urls
}

/// Extract image source URLs from HTML `<img>` tags.
pub fn extract_img_srcs(html: &str) -> Vec<String> {
    extract_tag_srcs(html, "img")
}

/// Extract video source URLs from HTML `<video>` tags.
pub fn extract_video_srcs(html: &str) -> Vec<String> {
    extract_tag_srcs(html, "video")
}

/// Extract video info strings from `<video>` tags (duration if available).
fn extract_video_info(html: &str) -> Vec<String> {
    let mut infos = Vec::new();
    let needle = "<video ";
    let mut search = html;
    while let Some(pos) = search.find(needle) {
        let rest = &search[pos..];
        let tag_end = rest.find('>').unwrap_or(rest.len());
        let tag = &rest[..tag_end];

        let mut label = String::new();
        // Extract data-duration="PT33S" -> "0:33"
        if let Some(dur_pos) = tag.find("data-duration=\"") {
            let val_start = dur_pos + 15;
            if let Some(val_end) = tag[val_start..].find('"') {
                let iso = &tag[val_start..val_start + val_end];
                if let Some(formatted) = format_iso_duration(iso) {
                    label = format!(" {formatted}");
                }
            }
        }
        infos.push(label);
        search = &search[pos + needle.len()..];
    }
    infos
}

/// Format an ISO 8601 duration like "PT33S" or "PT1M5S" into "0:33" or "1:05".
fn format_iso_duration(iso: &str) -> Option<String> {
    let s = iso.strip_prefix("PT")?;
    let mut minutes: u64 = 0;
    let mut seconds: u64 = 0;
    let mut num = String::new();
    for c in s.chars() {
        match c {
            '0'..='9' => num.push(c),
            'H' => {
                minutes += num.parse::<u64>().unwrap_or(0) * 60;
                num.clear();
            }
            'M' => {
                minutes += num.parse::<u64>().unwrap_or(0);
                num.clear();
            }
            'S' => {
                seconds = num.parse::<u64>().unwrap_or(0);
                num.clear();
            }
            _ => {}
        }
    }
    Some(format!("{}:{:02}", minutes, seconds))
}

/// Naive HTML tag stripping for message display.
/// Extracts `alt` attributes from tags (e.g. emoji) so their text is preserved.
fn strip_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();

    while let Some(c) = chars.next() {
        if c == '<' {
            // Collect the entire tag content.
            let mut tag = String::new();
            for tc in chars.by_ref() {
                if tc == '>' {
                    break;
                }
                tag.push(tc);
            }
            let tag_lower = tag.to_lowercase();
            let tag_name = tag_lower.split_whitespace().next().unwrap_or("");
            // Convert block-level tags to text equivalents.
            match tag_name {
                "br" | "br/" => out.push('\n'),
                "li" => out.push_str("\n• "),
                "p" | "/p" | "/div" | "/ul" | "/ol" => {
                    if !out.ends_with('\n') {
                        out.push('\n');
                    }
                }
                _ => {}
            }
            // Extract alt="..." if present (e.g. emoji).
            if let Some(alt_start) = tag.find("alt=\"") {
                let val_start = alt_start + 5;
                if let Some(val_end) = tag[val_start..].find('"') {
                    out.push_str(&tag[val_start..val_start + val_end]);
                }
            }
        } else {
            out.push(c);
        }
    }

    // Decode common HTML entities.
    out.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&nbsp;", " ")
}
