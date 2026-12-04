//! Setup check card: the results of `doctor::run()` with one-click fixes.
//! Shown on the Devices page when something needs attention, and always in Settings.

use super::widgets::*;
use super::{App, Msg};
use crate::doctor::{self, Level};
use eframe::egui::{self, RichText};

impl App {
    /// Run the checks in the background (they probe the network).
    pub(super) fn run_setup_check(&mut self) {
        if self.checking_setup {
            return;
        }
        self.checking_setup = true;
        let send = self.sender();
        std::thread::spawn(move || send(Msg::Checks(doctor::run())));
    }

    /// Something a learner should act on.
    pub(super) fn setup_needs_attention(&self) -> bool {
        self.checks.as_ref().is_some_and(|c| c.iter().any(|c| c.level != Level::Ok))
    }

    /// `all`: list every check (Settings); otherwise only the problems (Devices page).
    pub(super) fn setup_card(&mut self, ui: &mut egui::Ui, all: bool) {
        let Some(checks) = self.checks.clone() else {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(RichText::new("Checking this computer...").color(pal().muted));
            });
            return;
        };
        let worst = checks.iter().map(|c| c.level).max_by_key(|l| *l as u8).unwrap_or(Level::Ok);
        surface()
            .stroke(egui::Stroke::new(1.0, if worst == Level::Fail { pal().err } else if worst == Level::Warn { pal().warn } else { pal().ok }))
            .corner_radius(10)
            .inner_margin(egui::Margin::same(14))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let (title, c) = match worst {
                        Level::Ok => ("Setup check: everything is ready", pal().ok),
                        Level::Warn => ("Setup check: works, but can be faster or smoother", pal().warn),
                        Level::Fail => ("Setup check: fix this before creating a phone", pal().err),
                    };
                    status_dot(ui, c);
                    ui.label(RichText::new(title).size(fs(16.0)).strong().family(bold()));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if !all && ui.small_button("Hide").on_hover_text("Settings & help shows it again").clicked() {
                            self.setup_hidden = true;
                        }
                        let label = if self.checking_setup { "Checking..." } else { "Check again" };
                        if ui.add_enabled(!self.checking_setup, egui::Button::new(label)).clicked() {
                            self.run_setup_check();
                        }
                    });
                });
                ui.add_space(6.0);
                for c in checks.iter().filter(|c| all || c.level != Level::Ok) {
                    ui.horizontal(|ui| {
                        status_dot(ui, match c.level {
                            Level::Ok => pal().ok,
                            Level::Warn => pal().warn,
                            Level::Fail => pal().err,
                        });
                        ui.label(RichText::new(c.title).strong().family(bold()));
                        ui.label(RichText::new(&c.status).color(pal().muted));
                        if let Some(fix) = c.fix {
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if primary_button(ui, "Fix").on_hover_text("Asks for your password / admin rights").clicked() {
                                    let send = self.sender();
                                    self.log("fixing: asking for admin rights...".into());
                                    std::thread::spawn(move || {
                                        send(Msg::Log(doctor::apply(fix).unwrap_or_else(|e| format!("error: fix: {e}"))));
                                        send(Msg::Checks(doctor::run()));
                                    });
                                    self.checking_setup = true;
                                }
                            });
                        }
                    });
                    for a in &c.advice {
                        ui.horizontal_wrapped(|ui| {
                            ui.add_space(18.0);
                            ui.label(RichText::new(a).small());
                        });
                    }
                }
            });
        ui.add_space(10.0);
    }
}
