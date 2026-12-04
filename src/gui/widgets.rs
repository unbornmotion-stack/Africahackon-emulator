//! Shared look & feel: colours, small widgets, formatting helpers.

use eframe::egui::{self, Color32, RichText};
use std::path::Path;

/// Theme colours. Read with `pal()`; switched by `apply_style`.
#[derive(Clone, Copy)]
pub struct Palette {
    pub accent: Color32,
    pub ok: Color32,
    pub warn: Color32,
    pub err: Color32,
    /// Secondary text.
    pub muted: Color32,
    pub text: Color32,
    /// Unselected top-bar tab text.
    pub tab_text: Color32,
    pub nav_bg: Color32,
    pub page_bg: Color32,
    pub card_bg: Color32,
    pub card_sel: Color32,
    /// Row of a running device.
    pub card_run: Color32,
    pub border: Color32,
    /// Subtle hover / chip fill.
    pub hover: Color32,
    pub chip: Color32,
    pub tool_bg: Color32,
    pub toolbar_bg: Color32,
    pub dot_off: Color32,
    pub link: Color32,
    pub window_fill: Color32,
    /// Informational badges (ARM support).
    pub info: Color32,
    /// Feature badges (GPU).
    pub violet: Color32,
    /// Second stop of the brand gradient.
    pub accent2: Color32,
    pub shadow: Color32,
}

const DARK: Palette = Palette {
    accent: Color32::from_rgb(0xFF, 0x5C, 0x64),
    ok: Color32::from_rgb(0x3D, 0xD6, 0x8C),
    warn: Color32::from_rgb(0xFF, 0xB8, 0x3D),
    err: Color32::from_rgb(0xFF, 0x6B, 0x6B),
    muted: Color32::from_rgb(0xA9, 0xB1, 0xC2),
    text: Color32::from_rgb(0xF1, 0xF3, 0xF8),
    tab_text: Color32::from_rgb(0xB9, 0xC0, 0xCF),
    nav_bg: Color32::from_rgb(0x0F, 0x11, 0x17),
    page_bg: Color32::from_rgb(0x15, 0x18, 0x20),
    card_bg: Color32::from_rgb(0x1E, 0x22, 0x2D),
    card_sel: Color32::from_rgb(0x37, 0x1D, 0x26),
    card_run: Color32::from_rgb(0x17, 0x2C, 0x26),
    border: Color32::from_rgb(0x2E, 0x34, 0x42),
    hover: Color32::from_rgba_premultiplied(14, 14, 14, 14),
    chip: Color32::from_rgba_premultiplied(9, 9, 9, 9),
    tool_bg: Color32::from_rgb(0x2A, 0x2F, 0x3C),
    toolbar_bg: Color32::from_rgb(0x12, 0x14, 0x1B),
    dot_off: Color32::from_rgb(0x5C, 0x64, 0x75),
    link: Color32::from_rgb(0x6C, 0xB8, 0xFF),
    window_fill: Color32::from_rgb(0x1B, 0x1F, 0x29),
    info: Color32::from_rgb(0x5A, 0xB0, 0xFF),
    violet: Color32::from_rgb(0xB3, 0x8C, 0xFF),
    accent2: Color32::from_rgb(0xFF, 0x8A, 0x3D),
    shadow: Color32::from_rgba_premultiplied(0, 0, 0, 90),
};

const LIGHT: Palette = Palette {
    accent: Color32::from_rgb(0xD9, 0x1E, 0x36),
    ok: Color32::from_rgb(0x0B, 0x7A, 0x45),
    warn: Color32::from_rgb(0xB2, 0x5E, 0x00),
    err: Color32::from_rgb(0xC6, 0x28, 0x28),
    muted: Color32::from_rgb(0x52, 0x5B, 0x6B),
    text: Color32::from_rgb(0x15, 0x18, 0x22),
    tab_text: Color32::from_rgb(0x45, 0x4D, 0x5C),
    nav_bg: Color32::from_rgb(0xFF, 0xFF, 0xFF),
    page_bg: Color32::from_rgb(0xF2, 0xF4, 0xF8),
    card_bg: Color32::from_rgb(0xFF, 0xFF, 0xFF),
    card_sel: Color32::from_rgb(0xFF, 0xEE, 0xF0),
    card_run: Color32::from_rgb(0xEA, 0xF8, 0xF0),
    border: Color32::from_rgb(0xDD, 0xE1, 0xE9),
    hover: Color32::from_rgba_premultiplied(0, 0, 0, 10),
    chip: Color32::from_rgba_premultiplied(0, 0, 0, 7),
    tool_bg: Color32::from_rgb(0xE6, 0xE9, 0xEF),
    toolbar_bg: Color32::from_rgb(0xE9, 0xEC, 0xF2),
    dot_off: Color32::from_rgb(0xA4, 0xAB, 0xB8),
    link: Color32::from_rgb(0x0B, 0x5F, 0xC4),
    window_fill: Color32::from_rgb(0xFF, 0xFF, 0xFF),
    info: Color32::from_rgb(0x15, 0x65, 0xC0),
    violet: Color32::from_rgb(0x6D, 0x3F, 0xD1),
    accent2: Color32::from_rgb(0xF2, 0x6B, 0x1D),
    shadow: Color32::from_rgba_premultiplied(0, 0, 0, 22),
};

static IS_DARK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// Colours of the current theme.
pub fn pal() -> Palette {
    if IS_DARK.load(std::sync::atomic::Ordering::Relaxed) { DARK } else { LIGHT }
}

/// Fill of primary buttons: white text on it is 5:1 (WCAG AA) in both themes.
pub const BUTTON_RED: Color32 = Color32::from_rgb(0xD9, 0x1E, 0x36);

/// Behind the phone screen (always dark, like a phone bezel).
pub const SCREEN_BG: Color32 = Color32::from_rgb(0x10, 0x11, 0x13);

/// Semibold family for titles, emphasis and primary buttons.
pub fn bold() -> egui::FontFamily {
    egui::FontFamily::Name("bold".into())
}

/// Lato (OFL, bundled) for all text: a regular weight that stays crisp at small sizes,
/// plus a semibold for hierarchy. egui's own fonts stay as fallbacks for symbols and emoji.
pub fn install_fonts(ctx: &egui::Context) {
    use std::sync::Arc;
    let mut f = egui::FontDefinitions::default();
    f.font_data.insert("lato".into(), Arc::new(egui::FontData::from_static(include_bytes!("../../assets/fonts/Lato-Regular.ttf"))));
    f.font_data.insert("lato-semibold".into(), Arc::new(egui::FontData::from_static(include_bytes!("../../assets/fonts/Lato-Semibold.ttf"))));
    let fallbacks = f.families.get(&egui::FontFamily::Proportional).cloned().unwrap_or_default();
    f.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "lato".into());
    let mut b = vec!["lato-semibold".to_string()];
    b.extend(fallbacks);
    f.families.insert(bold(), b);
    ctx.set_fonts(f);
}

/// Apply the theme (`dark`) and text size (`scale`, 1.0 = normal) to the whole UI.
pub fn apply_style(ctx: &egui::Context, dark: bool, scale: f32) {
    IS_DARK.store(dark, std::sync::atomic::Ordering::Relaxed);
    TEXT_SCALE.store((scale * 100.0).round() as u32, std::sync::atomic::Ordering::Relaxed);
    let p = pal();
    let mut v = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    v.selection.bg_fill = p.accent.linear_multiply(if dark { 0.55 } else { 0.25 });
    v.selection.stroke.color = p.text;
    v.hyperlink_color = p.link;
    v.panel_fill = p.page_bg;
    v.window_fill = p.window_fill;
    v.extreme_bg_color = if dark { Color32::from_rgb(0x14, 0x16, 0x1A) } else { Color32::from_gray(236) };
    v.override_text_color = Some(p.text);
    for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active] {
        w.corner_radius = 6.into();
    }
    v.widgets.noninteractive.bg_stroke.color = p.border;
    if !dark {
        v.widgets.inactive.weak_bg_fill = Color32::from_gray(232);
        v.widgets.inactive.bg_fill = Color32::from_gray(232);
        v.widgets.hovered.weak_bg_fill = Color32::from_gray(220);
        v.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, Color32::from_gray(200));
    }
    for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active] {
        w.corner_radius = 8.into();
    }
    v.window_corner_radius = 14.into();
    v.window_stroke = egui::Stroke::new(1.0, p.border);
    v.window_shadow = egui::Shadow { offset: [0, 10], blur: 32, spread: 0, color: p.shadow.gamma_multiply(1.6) };
    v.popup_shadow = egui::Shadow { offset: [0, 6], blur: 18, spread: 0, color: p.shadow };
    ctx.set_visuals(v);
    ctx.global_style_mut(|s| {
        use egui::{FontFamily::*, FontId, TextStyle};
        // Larger than egui's defaults (12.5 body / 9 small): easier to read on laptops and projectors.
        s.text_styles = [
            (TextStyle::Small, FontId::new(13.0 * scale, Proportional)),
            (TextStyle::Body, FontId::new(15.0 * scale, Proportional)),
            (TextStyle::Button, FontId::new(15.0 * scale, Proportional)),
            (TextStyle::Heading, FontId::new(24.0 * scale, egui::FontFamily::Name("bold".into()))),
            (TextStyle::Monospace, FontId::new(13.5 * scale, Monospace)),
        ]
        .into();
        s.spacing.item_spacing = egui::vec2(8.0, 7.0);
        s.spacing.button_padding = egui::vec2(11.0, 6.0);
        s.spacing.interact_size.y = 26.0;
    });
}

/// Font size for explicit `.size(n)` texts, following the text-size setting.
pub fn fs(n: f32) -> f32 {
    n * TEXT_SCALE.load(std::sync::atomic::Ordering::Relaxed) as f32 / 100.0
}
pub static TEXT_SCALE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(100);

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
        .fill(c.gamma_multiply(if IS_DARK.load(std::sync::atomic::Ordering::Relaxed) { 0.16 } else { 0.11 }))
        .corner_radius(10)
        .inner_margin(egui::Margin::symmetric(8, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(text).small().family(bold()).color(c));
        });
}

/// Left-rail navigation entry.
/// Page tab in the top bar: text with an accent underline when selected.
pub fn top_tab(ui: &mut egui::Ui, selected: bool, label: &str, count: Option<usize>) -> egui::Response {
    let text = match count {
        Some(n) => format!("{label}  {n}"),
        None => label.to_string(),
    };
    let font = if selected { egui::FontId::new(fs(15.0), bold()) } else { egui::FontId::proportional(fs(15.0)) };
    let galley = ui.painter().layout_no_wrap(text, font, pal().text);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(galley.size().x + 24.0, 52.0), egui::Sense::click());
    if resp.hovered() && !selected {
        ui.painter().rect_filled(rect.shrink2(egui::vec2(0.0, 8.0)), 6.0, pal().hover);
    }
    let col = if selected { pal().text } else { pal().tab_text };
    ui.painter().galley_with_override_text_color(rect.center() - galley.size() / 2.0, galley, col);
    if selected {
        let bar = egui::Rect::from_min_max(egui::pos2(rect.left() + 8.0, rect.bottom() - 3.0), egui::pos2(rect.right() - 8.0, rect.bottom()));
        gradient_h(ui.painter(), bar, pal().accent, pal().accent2);
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Running-device tab in the top bar: a rounded chip with a green dot.
pub fn device_tab(ui: &mut egui::Ui, selected: bool, name: &str) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(name.to_string(), egui::FontId::proportional(fs(14.0)), pal().text);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(galley.size().x + 34.0, 28.0), egui::Sense::click());
    let fill = if selected {
        pal().accent.linear_multiply(0.35)
    } else if resp.hovered() {
        pal().hover
    } else {
        pal().chip
    };
    ui.painter().rect_filled(rect, 14.0, fill);
    ui.painter().circle_filled(rect.left_center() + egui::vec2(13.0, 0.0), 4.0, pal().ok);
    let col = if selected { pal().text } else { pal().tab_text };
    ui.painter().galley_with_override_text_color(egui::pos2(rect.left() + 24.0, rect.center().y - galley.size().y / 2.0), galley, col);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A clickable card; returns the response of the whole card area.
pub fn card<R>(ui: &mut egui::Ui, selected: bool, width: f32, add: impl FnOnce(&mut egui::Ui) -> R) -> egui::Response {
    let id = ui.next_auto_id().with("card-hover");
    let hovered = ui.ctx().data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
    let edge = if selected {
        pal().accent
    } else if hovered {
        pal().accent.gamma_multiply(0.55)
    } else {
        pal().border
    };
    let frame = surface().fill(if selected { pal().card_sel } else { pal().card_bg }).stroke(egui::Stroke::new(if selected { 2.0 } else { 1.0 }, edge));
    let r = frame
        .show(ui, |ui| {
            ui.set_width(width);
            ui.vertical(|ui| add(ui)).inner
        })
        .response;
    let r = r.interact(egui::Sense::click());
    ui.ctx().data_mut(|d| d.insert_temp(id, r.hovered()));
    r.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// The standard raised surface: rounded card with a hairline border and a soft shadow.
pub fn surface() -> egui::Frame {
    let p = pal();
    egui::Frame::new()
        .fill(p.card_bg)
        .stroke(egui::Stroke::new(1.0, p.border))
        .corner_radius(12)
        .inner_margin(egui::Margin::same(14))
        .shadow(egui::Shadow { offset: [0, 3], blur: 12, spread: 0, color: p.shadow })
}

/// Horizontal colour gradient (left -> right) filling `r`.
pub fn gradient_h(p: &egui::Painter, r: egui::Rect, a: Color32, b: Color32) {
    let mut m = egui::Mesh::default();
    m.colored_vertex(r.left_top(), a);
    m.colored_vertex(r.right_top(), b);
    m.colored_vertex(r.right_bottom(), b);
    m.colored_vertex(r.left_bottom(), a);
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(m);
}

/// Vertical colour gradient (top -> bottom) filling `r`.
pub fn gradient_v(p: &egui::Painter, r: egui::Rect, a: Color32, b: Color32) {
    let mut m = egui::Mesh::default();
    m.colored_vertex(r.left_top(), a);
    m.colored_vertex(r.right_top(), a);
    m.colored_vertex(r.right_bottom(), b);
    m.colored_vertex(r.left_bottom(), b);
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(m);
}

/// Signature colour per Android version, used for its tile.
pub fn version_colors(api: u32) -> (Color32, Color32) {
    match api {
        29 => (Color32::from_rgb(0x00, 0xB8, 0xA9), Color32::from_rgb(0x00, 0x7C, 0xC2)),
        30 => (Color32::from_rgb(0x3B, 0x82, 0xF6), Color32::from_rgb(0x6D, 0x4A, 0xE8)),
        31 | 32 => (Color32::from_rgb(0x8B, 0x5C, 0xF6), Color32::from_rgb(0xD9, 0x46, 0xEF)),
        33 => (Color32::from_rgb(0xF9, 0x73, 0x16), Color32::from_rgb(0xE1, 0x1D, 0x48)),
        34.. => (Color32::from_rgb(0xEC, 0x48, 0x99), Color32::from_rgb(0xBE, 0x18, 0x5D)),
        _ => (Color32::from_rgb(0x6B, 0x72, 0x80), Color32::from_rgb(0x47, 0x4E, 0x5C)),
    }
}

/// Rounded gradient tile with the Android version number, e.g. "12".
pub fn version_tile(ui: &mut egui::Ui, version: &str, api: u32, size: f32) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
    let (a, b) = version_colors(api);
    let p = ui.painter();
    let rad = size * 0.26;
    // gradient body clipped to a rounded square: draw the gradient, then mask corners
    p.rect_filled(r, rad, b);
    let inner = r.shrink2(egui::vec2(0.0, rad));
    gradient_v(p, inner, a, b);
    p.rect_filled(egui::Rect::from_min_max(r.min, egui::pos2(r.max.x, inner.min.y + 0.5)).shrink2(egui::vec2(rad * 0.0, 0.0)), egui::CornerRadius { nw: rad as u8, ne: rad as u8, sw: 0, se: 0 }, a);
    let short = version.split(|c: char| !c.is_ascii_digit() && c != '.').next().unwrap_or(version);
    let short = short.split('.').next().unwrap_or(short);
    p.text(r.center(), egui::Align2::CENTER_CENTER, short, egui::FontId::new(size * 0.46, bold()), Color32::WHITE);
}

/// Outlined red "Stop" button; shows "Stopping..." with a spinner while `busy`.
pub fn stop_button(ui: &mut egui::Ui, busy: bool) -> egui::Response {
    if busy {
        return ui.add_enabled(false, egui::Button::new("Stopping...").min_size(egui::vec2(0.0, 34.0)).corner_radius(9));
    }
    let c = pal().err;
    ui.add(
        egui::Button::new(RichText::new("■ Stop").family(bold()).color(c))
            .fill(c.gamma_multiply(0.12))
            .stroke(egui::Stroke::new(1.0, c.gamma_multiply(0.7)))
            .corner_radius(9)
            .min_size(egui::vec2(0.0, 34.0)),
    )
    .on_hover_text("Shut the device down now (saves its data first)")
}

pub fn primary_button(ui: &mut egui::Ui, text: &str) -> egui::Response {
    ui.add(egui::Button::new(RichText::new(text).family(bold()).color(Color32::WHITE)).fill(BUTTON_RED).corner_radius(9).min_size(egui::vec2(0.0, 34.0)))
}

/// Square icon button for the device toolbar.
pub fn tool_button(ui: &mut egui::Ui, icon: &str, tip: &str, active: bool) -> egui::Response {
    let b = egui::Button::new(RichText::new(icon).size(fs(18.0))).min_size(egui::vec2(40.0, 36.0)).fill(if active {
        pal().accent.linear_multiply(0.35)
    } else {
        pal().tool_bg
    });
    ui.add(b).on_hover_text(tip)
}

pub fn page_header(ui: &mut egui::Ui, title: &str, subtitle: &str) {
    ui.horizontal(|ui| {
        let h = fs(28.0);
        let (r, _) = ui.allocate_exact_size(egui::vec2(5.0, h), egui::Sense::hover());
        gradient_v(ui.painter(), r, pal().accent, pal().accent2);
        ui.add_space(4.0);
        ui.label(RichText::new(title).size(fs(26.0)).family(bold()));
    });
    if !subtitle.is_empty() {
        ui.label(RichText::new(subtitle).color(pal().muted));
    }
    ui.add_space(12.0);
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
