//! Helpers for reading the HTML message bodies the Graph API returns.

/// Decode the HTML entities that turn up in Teams message bodies.
pub fn decode_entities(input: &str) -> String {
    input
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&nbsp;", " ")
}

/// Drop every tag, keeping only the text between them. Entities are left alone.
pub fn strip_tags(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut in_tag = false;
    for c in input.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    out
}

/// Render a message body as plain text: tags dropped, entities decoded.
pub fn to_plain_text(input: &str) -> String {
    decode_entities(&strip_tags(input))
}

/// The bodies of each opening `<name ...>` tag in `html`, without the angle brackets.
pub fn tags<'a>(html: &'a str, name: &str) -> Vec<&'a str> {
    let needle = format!("<{name} ");
    let mut out = Vec::new();
    let mut search = html;

    while let Some(pos) = search.find(&needle) {
        let rest = &search[pos..];
        let tag_end = rest.find('>').unwrap_or(rest.len());
        out.push(&rest[..tag_end]);
        search = &search[pos + needle.len()..];
    }

    out
}

/// Read the value of `name="..."` out of a tag body.
pub fn attr_value<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let key = format!("{name}=\"");
    let start = tag.find(&key)? + key.len();
    let end = tag[start..].find('"')?;
    Some(&tag[start..start + end])
}

/// The `src` URLs of every `<tag_name>` element, keeping only http(s) links.
fn tag_srcs(html: &str, tag_name: &str) -> Vec<String> {
    tags(html, tag_name)
        .into_iter()
        .filter_map(|tag| attr_value(tag, "src"))
        .filter(|url| url.starts_with("https://") || url.starts_with("http://"))
        .map(str::to_string)
        .collect()
}

/// Image source URLs from HTML `<img>` tags.
pub fn img_srcs(html: &str) -> Vec<String> {
    tag_srcs(html, "img")
}

/// Video source URLs from HTML `<video>` tags.
pub fn video_srcs(html: &str) -> Vec<String> {
    tag_srcs(html, "video")
}

/// Convert a Graph HTML message body to the text the message pane shows.
///
/// Richer than [`to_plain_text`]: keeps line structure (`<br>`, `<p>`, `</div>`),
/// turns `<li>` into bullets, and recovers `alt` text so emoji survive.
/// Naive HTML tag stripping for message display.
/// Extracts `alt` attributes from tags (e.g. emoji) so their text is preserved.
pub fn to_display_text(input: &str) -> String {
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
                "p" | "/p" | "/div" | "/ul" | "/ol" if !out.ends_with('\n') => out.push('\n'),
                _ => {}
            }
            // Extract alt="..." if present (e.g. emoji).
            if let Some(alt) = attr_value(&tag, "alt") {
                out.push_str(alt);
            }
        } else {
            out.push(c);
        }
    }

    decode_entities(&out)
}

/// Human-readable duration labels for the `<video>` tags in a message body.
/// Extract video info strings from `<video>` tags (duration if available).
pub fn video_infos(html: &str) -> Vec<String> {
    tags(html, "video")
        .into_iter()
        .map(|tag| {
            // data-duration="PT33S" -> " 0:33"
            attr_value(tag, "data-duration")
                .and_then(format_iso_duration)
                .map(|formatted| format!(" {formatted}"))
                .unwrap_or_default()
        })
        .collect()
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
