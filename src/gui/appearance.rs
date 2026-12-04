//! Light / dark theme and text size, saved between runs.

use super::widgets::*;
use super::App;
use eframe::egui::{self, RichText};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default, Debug)]
pub enum ThemePref {
    /// Follow the operating system (default).
    #[default]
    System,
    Dark,
    Light,
}

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize, Debug)]
pub struct Appearance {
    pub theme: ThemePref,
    /// 1.0 normal, 1.15 large, 1.3 extra large.
    pub text_scale: f32,
}

impl Default for Appearance {
    fn default() -> Self {
        Self { theme: ThemePref::System, text_scale: 1.0 }
    }
}

pub const TEXT_SIZES: [(&str, f32); 3] = [("Normal", 1.0), ("Large", 1.15), ("Extra large", 1.3)];

fn path() -> std::path::PathBuf {
    crate::qemu::data_root().join("appearance.json")
}

pub fn load() -> Appearance {
    std::fs::read(path()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn save(a: &Appearance) {
    let _ = std::fs::create_dir_all(crate::qemu::data_root());
    let _ = std::fs::write(path(), serde_json::to_vec_pretty(a).unwrap_or_default());
}

impl App {
    /// Called every frame: re-style when the setting or the system theme changes.
    pub(super) fn sync_appearance(&mut self, ctx: &egui::Context) {
        let dark = match self.appearance.theme {
            ThemePref::Dark => true,
            ThemePref::Light => false,
            ThemePref::System => ctx.system_theme() != Some(egui::Theme::Light),
        };
        let want = (dark, self.appearance.text_scale);
        if self.applied_style != Some(want) {
            apply_style(ctx, dark, self.appearance.text_scale);
            self.applied_style = Some(want);
        }
    }

    pub(super) fn is_dark(&self) -> bool {
        self.applied_style.is_none_or(|(d, _)| d)
    }

    pub(super) fn set_appearance(&mut self, a: Appearance) {
        self.appearance = a;
        save(&a);
    }

    /// Sun / moon button in the top bar: switch between light and dark.
    pub(super) fn theme_toggle(&mut self, ui: &mut egui::Ui) {
        let dark = self.is_dark();
        let (icon, tip) = if dark { ("☀", "Switch to light mode") } else { ("🌙", "Switch to dark mode") };
        if ui.add(egui::Button::new(RichText::new(icon).size(fs(16.0))).frame(false)).on_hover_text(tip).clicked() {
            let theme = if dark { ThemePref::Light } else { ThemePref::Dark };
            self.set_appearance(Appearance { theme, ..self.appearance });
        }
    }

    /// "Appearance" section for Settings & help.
    pub(super) fn appearance_settings(&mut self, ui: &mut egui::Ui) {
        let mut a = self.appearance;
        egui::Grid::new("appearance").num_columns(2).spacing([16.0, 10.0]).show(ui, |ui| {
            ui.label(RichText::new("Theme").color(pal().muted));
            ui.horizontal(|ui| {
                ui.selectable_value(&mut a.theme, ThemePref::System, "Same as system");
                ui.selectable_value(&mut a.theme, ThemePref::Dark, "🌙 Dark");
                ui.selectable_value(&mut a.theme, ThemePref::Light, "☀ Light");
            });
            ui.end_row();
            ui.label(RichText::new("Text size").color(pal().muted));
            ui.horizontal(|ui| {
                for (name, s) in TEXT_SIZES {
                    if ui.selectable_label((a.text_scale - s).abs() < 0.01, name).clicked() {
                        a.text_scale = s;
                    }
                }
            });
            ui.end_row();
        });
        if a != self.appearance {
            self.set_appearance(a);
        }
    }
}
