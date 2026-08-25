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
