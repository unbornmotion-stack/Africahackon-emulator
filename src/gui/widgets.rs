//! Shared look & feel: colours, small widgets, formatting helpers.

use eframe::egui::{self, Color32, RichText};
use std::path::Path;

pub const ACCENT: Color32 = Color32::from_rgb(0xE5, 0x2B, 0x32);
pub const OK: Color32 = Color32::from_rgb(0x4C, 0xC3, 0x6E);
pub const WARN: Color32 = Color32::from_rgb(0xF2, 0xB1, 0x34);
pub const ERR: Color32 = Color32::from_rgb(0xFF, 0x6B, 0x6B);
pub const MUTED: Color32 = Color32::from_rgb(0x9A, 0xA0, 0xA6);
pub const NAV_BG: Color32 = Color32::from_rgb(0x16, 0x18, 0x1C);
pub const PAGE_BG: Color32 = Color32::from_rgb(0x1E, 0x21, 0x26);
pub const CARD_BG: Color32 = Color32::from_rgb(0x27, 0x2B, 0x31);
pub const CARD_SEL: Color32 = Color32::from_rgb(0x3A, 0x22, 0x25);
pub const SCREEN_BG: Color32 = Color32::from_rgb(0x10, 0x11, 0x13);

pub fn apply_style(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.selection.bg_fill = ACCENT.linear_multiply(0.55);
    v.hyperlink_color = Color32::from_rgb(0x6C, 0xB6, 0xFF);
    v.panel_fill = PAGE_BG;
    v.window_fill = Color32::from_rgb(0x23, 0x26, 0x2B);
    v.widgets.inactive.corner_radius = 6.into();
    v.widgets.hovered.corner_radius = 6.into();
    v.widgets.active.corner_radius = 6.into();
    v.window_corner_radius = 10.into();
    ctx.set_visuals(v);
    ctx.global_style_mut(|s| {
        s.spacing.item_spacing = egui::vec2(8.0, 6.0);
        s.spacing.button_padding = egui::vec2(10.0, 5.0);
    });
}

pub fn fmt_mb(mb: u64) -> String {
    format!("{:.1} GB", mb as f64 / 1024.0)
}

pub fn fmt_bytes(b: u64) -> String {
    crate::catalog::human_bytes(b)
}

pub fn status_dot(ui: &mut egui::Ui, c: Color32) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
    ui.painter().circle_filled(r.center(), 4.5, c);
}

pub fn badge(ui: &mut egui::Ui, text: &str, c: Color32) {
    egui::Frame::new()
        .fill(c.linear_multiply(0.18))
        .stroke(egui::Stroke::new(1.0, c.linear_multiply(0.7)))
        .corner_radius(8)
        .inner_margin(egui::Margin::symmetric(6, 1))
        .show(ui, |ui| {
            ui.label(RichText::new(text).small().color(c));
        });
}

/// Left-rail navigation entry.
/// Page tab in the top bar: text with an accent underline when selected.
pub fn top_tab(ui: &mut egui::Ui, selected: bool, label: &str, count: Option<usize>) -> egui::Response {
    let text = match count {
        Some(n) => format!("{label}  {n}"),
        None => label.to_string(),
    };
    let font = egui::FontId::proportional(14.0);
    let galley = ui.painter().layout_no_wrap(text, font, Color32::WHITE);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(galley.size().x + 24.0, 48.0), egui::Sense::click());
    if resp.hovered() && !selected {
        ui.painter().rect_filled(rect.shrink2(egui::vec2(0.0, 8.0)), 6.0, Color32::from_white_alpha(8));
    }
    let col = if selected { Color32::WHITE } else { Color32::from_gray(170) };
    ui.painter().galley_with_override_text_color(rect.center() - galley.size() / 2.0, galley, col);
    if selected {
        let bar = egui::Rect::from_min_max(egui::pos2(rect.left() + 8.0, rect.bottom() - 3.0), egui::pos2(rect.right() - 8.0, rect.bottom()));
        ui.painter().rect_filled(bar, 1.5, ACCENT);
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Running-device tab in the top bar: a rounded chip with a green dot.
pub fn device_tab(ui: &mut egui::Ui, selected: bool, name: &str) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(name.to_string(), egui::FontId::proportional(13.0), Color32::WHITE);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(galley.size().x + 34.0, 28.0), egui::Sense::click());
    let fill = if selected {
        ACCENT.linear_multiply(0.35)
    } else if resp.hovered() {
        Color32::from_white_alpha(14)
    } else {
        Color32::from_white_alpha(6)
    };
    ui.painter().rect_filled(rect, 14.0, fill);
    ui.painter().circle_filled(rect.left_center() + egui::vec2(13.0, 0.0), 4.0, OK);
    let col = if selected { Color32::WHITE } else { Color32::from_gray(200) };
    ui.painter().galley_with_override_text_color(egui::pos2(rect.left() + 24.0, rect.center().y - galley.size().y / 2.0), galley, col);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A clickable card; returns the response of the whole card area.
pub fn card<R>(ui: &mut egui::Ui, selected: bool, width: f32, add: impl FnOnce(&mut egui::Ui) -> R) -> egui::Response {
    let frame = egui::Frame::new()
        .fill(if selected { CARD_SEL } else { CARD_BG })
        .stroke(egui::Stroke::new(if selected { 2.0 } else { 1.0 }, if selected { ACCENT } else { Color32::from_gray(55) }))
        .corner_radius(10)
        .inner_margin(egui::Margin::same(12));
    let r = frame
        .show(ui, |ui| {
            ui.set_width(width);
            ui.vertical(|ui| add(ui)).inner
        })
        .response;
    r.interact(egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn primary_button(ui: &mut egui::Ui, text: &str) -> egui::Response {
    ui.add(egui::Button::new(RichText::new(text).strong().color(Color32::WHITE)).fill(ACCENT).min_size(egui::vec2(0.0, 30.0)))
}

/// Square icon button for the device toolbar.
pub fn tool_button(ui: &mut egui::Ui, icon: &str, tip: &str, active: bool) -> egui::Response {
    let b = egui::Button::new(RichText::new(icon).size(18.0)).min_size(egui::vec2(40.0, 36.0)).fill(if active {
        ACCENT.linear_multiply(0.35)
    } else {
        Color32::from_gray(40)
    });
    ui.add(b).on_hover_text(tip)
}

pub fn page_header(ui: &mut egui::Ui, title: &str, subtitle: &str) {
    ui.label(RichText::new(title).size(22.0).strong());
    if !subtitle.is_empty() {
        ui.label(RichText::new(subtitle).color(MUTED));
    }
    ui.add_space(8.0);
}

pub fn decode_png(bytes: &[u8]) -> Option<(usize, usize, Vec<u8>)> {
    let mut dec = png::Decoder::new(std::io::Cursor::new(bytes));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut r = dec.read_info().ok()?;
    let mut buf = vec![0; r.output_buffer_size()?];
    let info = r.next_frame(&mut buf).ok()?;
    let (w, h) = (info.width as usize, info.height as usize);
    let rgba = match info.color_type {
        png::ColorType::Rgba => buf[..w * h * 4].to_vec(),
        png::ColorType::Rgb => buf[..w * h * 3].chunks(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
        _ => return None,
    };
    Some((w, h, rgba))
}

pub fn save_png(path: &Path, w: usize, h: usize, rgba: &[u8]) -> Result<(), String> {
    let f = std::fs::File::create(path).map_err(|e| e.to_string())?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(f), w as u32, h as u32);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut wr = enc.write_header().map_err(|e| e.to_string())?;
    wr.write_image_data(rgba).map_err(|e| e.to_string())
}

pub fn keysym(k: egui::Key) -> Option<u32> {
    use egui::Key::*;
    Some(match k {
        Enter => 0xff0d,
        Backspace => 0xff08,
        Tab => 0xff09,
        Escape => 0xff1b,
        Delete => 0xffff,
        Home => 0xff50,
        End => 0xff57,
        PageUp => 0xff55,
        PageDown => 0xff56,
        ArrowLeft => 0xff51,
        ArrowUp => 0xff52,
        ArrowRight => 0xff53,
        ArrowDown => 0xff54,
        _ => return None,
    })
}

pub fn needs_shift(c: char) -> bool {
    c.is_ascii_uppercase() || "~!@#$%^&*()_+{}|:\"<>?".contains(c)
}
