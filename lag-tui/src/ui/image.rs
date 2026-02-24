use image::imageops::FilterType;
use image::ImageReader;
use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span};
use std::io::Cursor;

const MAX_HEIGHT_ROWS: u32 = 12;

/// Convert image bytes to halfblock (`▄`) lines for terminal rendering.
///
/// Each terminal row represents 2 vertical pixels using the lower-half-block
/// character with fg = bottom pixel color and bg = top pixel color.
/// Returns `None` if decoding fails.
pub fn image_to_halfblocks(bytes: &[u8], max_width: u16) -> Option<Vec<Line<'static>>> {
    let reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let img = reader.decode().ok()?;
    let img = img.to_rgba8();

    let (orig_w, orig_h) = (img.width(), img.height());
    if orig_w == 0 || orig_h == 0 {
        return None;
    }

    // Scale to fit max_width columns, with proportional height capped at MAX_HEIGHT_ROWS.
    // Each column = 1 pixel wide, each row = 2 pixels tall.
    let max_w = max_width as u32;
    let max_pixel_h = MAX_HEIGHT_ROWS * 2;

    let scale = (max_w as f64 / orig_w as f64).min(max_pixel_h as f64 / orig_h as f64);
    let new_w = ((orig_w as f64 * scale) as u32).max(1);
    let new_h = ((orig_h as f64 * scale) as u32).max(1);
    // Ensure even height for halfblock pairing.
    let new_h = if !new_h.is_multiple_of(2) { new_h + 1 } else { new_h };

    let resized = image::imageops::resize(&img, new_w, new_h, FilterType::Triangle);

    let mut lines = Vec::new();

    for row_pair in (0..new_h).step_by(2) {
        let mut spans = Vec::new();
        for col in 0..new_w {
            let top = resized.get_pixel(col, row_pair);
            let bottom = if row_pair + 1 < new_h {
                *resized.get_pixel(col, row_pair + 1)
            } else {
                image::Rgba([0, 0, 0, 0])
            };

            let top_color = if top[3] < 128 {
                Color::Reset
            } else {
                Color::Rgb(top[0], top[1], top[2])
            };
            let bottom_color = if bottom[3] < 128 {
                Color::Reset
            } else {
                Color::Rgb(bottom[0], bottom[1], bottom[2])
            };

            spans.push(Span::styled(
                "▄",
                Style::default().fg(bottom_color).bg(top_color),
            ));
        }
        lines.push(Line::from(spans));
    }

    Some(lines)
}
