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

/// A message body as editable plain text: tags dropped, entities decoded.
///
/// This is what an edit starts from. `to_display_text` is a *rendering* — it
/// synthesizes bullets for `<li>`, recovers `<img alt>` as text and turns block
/// tags into newlines — and `edit_message` sends what it is given straight back
/// as the new body, so prefilling from the rendering would rewrite the message
/// as its own screen output. Dropping markup is still lossy for a rich body,
/// but it round-trips a plain-text one unchanged.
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

/// Convert a Graph HTML message body to the text Trams shows for it.
///
/// Keeps line structure (`<br>`, `<p>`, `</div>`), turns `<li>` into bullets,
/// and recovers `alt` attributes so emoji survive. This is the single
/// conversion the app uses, so what is displayed, yanked and edited all agree.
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

    // Block tags leave leading/trailing breaks that the pane skips as blank
    // lines; trim them so yanked text matches what was displayed. Decode first:
    // `&nbsp;` is whitespace only once decoded, and would survive a trim of the
    // raw text.
    decode_entities(&out).trim().to_string()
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

#[cfg(test)]
mod tests {
    use super::{
        decode_entities, img_srcs, strip_tags, to_display_text, to_plain_text, video_infos,
    };

    #[test]
    fn display_text_keeps_line_structure() {
        assert_eq!(to_display_text("<p>one</p><p>two</p>"), "one\ntwo");
        assert_eq!(to_display_text("a<br>b"), "a\nb");
        assert_eq!(to_display_text("<ul><li>one<li>two</ul>"), "• one\n• two");
    }

    #[test]
    fn display_text_recovers_alt_attributes() {
        // Teams renders custom emoji as images; the alt text is the emoji itself.
        assert_eq!(
            to_display_text(r#"nice <img alt="👍" src="x.png"> job"#),
            "nice 👍 job"
        );
    }

    #[test]
    fn display_text_decodes_entities() {
        assert_eq!(to_display_text("a &amp; b &lt;c&gt;"), "a & b <c>");
        assert_eq!(decode_entities("&quot;hi&quot;&nbsp;there"), "\"hi\" there");
    }

    #[test]
    fn display_text_is_what_yank_copies() {
        // A multi-line message keeps its breaks instead of collapsing, which is
        // what the pane shows — and so what a yank should produce.
        let html = "<div>first line</div><div>second line</div>";
        let shown = to_display_text(html);
        assert_eq!(shown, "first line\nsecond line");
        // Plain tag stripping would have lost the break entirely.
        assert_eq!(strip_tags(html), "first linesecond line");
    }

    #[test]
    fn extracts_image_and_video_sources() {
        let html = r#"<img src="https://a/one.png"><img src="https://a/two.gif">"#;
        assert_eq!(img_srcs(html), ["https://a/one.png", "https://a/two.gif"]);
        assert_eq!(
            video_infos(r#"<video data-duration="PT33S" src="v.mp4">"#),
            [" 0:33"]
        );
    }

    #[test]
    fn entities_decode_before_the_trim() {
        // `&nbsp;` is only whitespace once decoded, so trimming the raw text
        // leaves it behind and the yanked text stops matching the pane.
        assert_eq!(to_display_text("<p>hi&nbsp;</p>"), "hi");
        assert_eq!(to_display_text("&nbsp;hi&nbsp;"), "hi");
        // A spacer body has no content, and must not render as a content line.
        assert_eq!(to_display_text("<div>&nbsp;</div>"), "");
    }

    #[test]
    fn plain_text_does_not_synthesize_what_the_pane_draws() {
        // What an edit starts from: no bullets, no alt text, no line breaks —
        // those are the pane's rendering, and `edit_message` would send them
        // back as the message's new body.
        let list = "<ul><li>one</li><li>two</li></ul>";
        assert_eq!(to_plain_text(list), "onetwo");
        assert_eq!(to_display_text(list), "• one\n• two");

        let img = r#"<p>ok <img alt="👍" src="x"> done</p>"#;
        assert_eq!(to_plain_text(img), "ok  done");
        assert!(to_display_text(img).contains('👍'));

        // A plain-text body round-trips unchanged, which is the common case.
        assert_eq!(to_plain_text("just words"), "just words");
    }
}
