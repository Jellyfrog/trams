use ratatui_image::picker::Picker;

/// Estimate how many terminal rows an image will occupy when rendered.
///
/// Uses the picker's font size to convert from pixel dimensions to cell rows,
/// scaling the image proportionally to fit within `max_cols` columns.
pub fn estimate_image_rows(img_w: u32, img_h: u32, max_cols: u16, picker: &Picker) -> u16 {
    let (fw, fh) = picker.font_size();
    let max_pixel_w = max_cols as u32 * fw as u32;
    let scale = (max_pixel_w as f64 / img_w as f64).min(1.0);
    let pixel_h = (img_h as f64 * scale) as u32;
    let rows = (pixel_h / fh as u32).clamp(1, 16);
    rows as u16
}
