//! "Devices" page: the list of virtual devices, plus snapshot and confirm dialogs.

use super::widgets::*;
use super::{App, Page, SnapWin};
use crate::{catalog, platform, qemu};
use eframe::egui::{self, Color32, RichText};

impl App {
    pub(super) fn devices_page(&mut self, ui: &mut egui::Ui) {
        egui::Frame::new().inner_margin(egui::Margin::symmetric(24, 18)).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| page_header(ui, "Devices", "Your virtual Android devices. Double-click a device to open it."));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("🔍 Search").desired_width(180.0));
                });
            });

            if !self.setup_hidden && self.setup_needs_attention() {
                self.setup_card(ui, false);
            }
            if self.instances.is_empty() && self.pending.is_empty() {
                self.empty_state(ui);
                return;
            }

            let q = self.search.to_lowercase();
            let list: Vec<qemu::Config> = self
                .instances
                .iter()
                .filter(|c| q.is_empty() || c.name.to_lowercase().contains(&q) || c.model.to_lowercase().contains(&q))
                .cloned()
                .collect();

            // column header
            let cols = [210.0, 200.0, 170.0, 110.0, 110.0];
            ui.horizontal(|ui| {
                ui.add_space(36.0);
                for (t, w) in ["NAME", "ANDROID", "DEVICE", "HARDWARE", "ADB"].iter().zip(cols) {
                    ui.allocate_ui_with_layout(egui::vec2(w, 18.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.set_min_width(w);
                        ui.label(RichText::new(*t).small().strong().family(bold()).color(pal().muted));
                    });
                }
            });
            ui.separator();

            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                // devices still being created (download + first boot)
                let pending: Vec<(String, String)> =
                    self.pending.iter().filter(|(n, _)| !self.instances.iter().any(|c| &c.name == *n)).map(|(a, b)| (a.clone(), b.clone())).collect();
                for (name, img) in pending {
                    surface().inner_margin(egui::Margin::symmetric(12, 10)).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(RichText::new(&name).strong().family(bold()));
                            let title = catalog::image(&img).map(|i| i.title).unwrap_or("Android");
                            match self.downloads.get(&img) {
                                Some((a, b)) => {
                                    ui.label(RichText::new(format!("Downloading {title}")).color(pal().muted));
                                    ui.add(egui::ProgressBar::new(*a as f32 / (*b).max(1) as f32).desired_width(340.0).text(self.dl_label(&img)));
                                    if let Some(i) = catalog::image(&img) {
                                        if ui.button("⏸ Pause").on_hover_text("Stop now; the download continues from here next time").clicked() {
                                            qemu::stop_download(i, false);
                                        }
                                        if ui.button("✖ Cancel").on_hover_text("Stop and delete what was downloaded").clicked() {
                                            self.confirm = Some(("dlcancel".into(), i.id.into(), i.title.into()));
                                        }
                                    }
                                }
                                None => {
                                    ui.label(RichText::new("Creating...").color(pal().muted));
                                }
                            }
                        });
                    });
                }

                for c in &list {
                    self.device_row(ui, c, &cols);
                }
                if list.is_empty() && !q.is_empty() {
                    ui.label(RichText::new("No device matches your search.").color(pal().muted));
                }
            });
        });
    }

    fn empty_state(&mut self, ui: &mut egui::Ui) {
        ui.add_space(40.0);
        ui.vertical_centered(|ui| {
            ui.label(RichText::new("📱").size(fs(56.0)));
            ui.label(RichText::new("No devices yet").size(fs(20.0)).strong().family(bold()));
            ui.label(RichText::new("Create a virtual Android phone to install and test apps.").color(pal().muted));
            ui.add_space(12.0);
            if primary_button(ui, "+  Create my first device").clicked() {
                self.open_wizard();
            }
            ui.add_space(6.0);
            let img = catalog::default_image();
            let tier = &catalog::TIERS[catalog::recommended_tier(Some(self.host.total_mb), img.min_ram_mb)];
            ui.label(
                RichText::new(format!(
                    "Recommended for this computer: {} · Learner Phone · {} ({} RAM)",
                    img.title,
                    tier.name,
                    fmt_mb(tier.memory_mb as u64)
                ))
                .small()
                .color(pal().muted),
            );
        });
    }

    fn device_row(&mut self, ui: &mut egui::Ui, c: &qemu::Config, cols: &[f32; 5]) {
        let running = self.is_running(&c.name);
        let busy = self.busy.contains(&c.name);
        let fill = if running { pal().card_run } else { pal().card_bg };
        let mut actions = egui::Rect::NOTHING; // where the row's buttons are
        let resp = surface()
            .fill(fill)
            .stroke(egui::Stroke::new(1.0, if running { pal().ok.gamma_multiply(0.5) } else { pal().border }))
            .inner_margin(egui::Margin::symmetric(12, 10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    status_dot(ui, if running { pal().ok } else { pal().dot_off });
                    ui.add_space(8.0);
                    // name
                    col(ui, cols[0], |ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&c.name).size(fs(16.0)).family(bold()));
                            if busy {
                                ui.spinner();
                            }
                        });
                        let st = if running { "Running" } else { "Off" };
                        let mut extra = st.to_string();
                        if !c.pending_apks.is_empty() {
                            extra.push_str(&format!(" · {} APK queued", c.pending_apks.len()));
                        }
                        ui.label(RichText::new(extra).small().color(if running { pal().ok } else { pal().muted }));
                    });
                    // android
                    col(ui, cols[1], |ui| match c.catalog_image() {
                        Some(i) => {
                            ui.horizontal(|ui| {
                                version_tile(ui, i.version, if i.listed { i.api } else { 0 }, 32.0);
                                ui.vertical(|ui| {
                                    ui.label(i.title);
                                    ui.label(RichText::new(format!("API {}", i.api)).small().color(pal().muted));
                                });
                            });
                        }
                        None => {
                            ui.label("Own image");
                            ui.label(RichText::new(c.base.clone().unwrap_or_default()).small().color(pal().muted));
                        }
                    });
                    // device
                    col(ui, cols[2], |ui| {
                        ui.label(&c.model);
                        let dpi = c.guest_mode().map(|m| m.2).unwrap_or(0);
                        ui.label(RichText::new(format!("{} · {} dpi", c.resolution, dpi)).small().color(pal().muted));
                    });
                    // hardware
                    col(ui, cols[3], |ui| {
                        ui.label(fmt_mb(c.memory_mb as u64));
                        let g = if c.gpu() { "GPU" } else { "SW" };
                        ui.label(RichText::new(format!("{} vCPU · {g}", c.cpus)).small().color(pal().muted));
                    });
                    // adb
                    col(ui, cols[4], |ui| {
                        ui.label(RichText::new(format!(":{}", c.adb_port)).monospace());
                        ui.label(RichText::new("127.0.0.1").small().color(pal().muted));
                    });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.menu_button(RichText::new("☰").size(fs(16.0)), |ui| {
                            if ui.add_enabled(!running, egui::Button::new("Clone")).clicked() {
                                let n = c.name.clone();
                                self.job(move || qemu::clone_instance(&n));
                                ui.close();
                            }
                            if ui.button("Snapshots...").clicked() {
                                self.snap_win = Some(SnapWin { name: c.name.clone(), list: Ok(vec![]), new_tag: "clean".into() });
                                self.load_snapshots(c.name.clone());
                                ui.close();
                            }
                            if ui.button("Show files").clicked() {
                                platform::open(&qemu::instance_dir(&c.name).to_string_lossy());
                                ui.close();
                            }
                            ui.separator();
                            if ui.add_enabled(!running, egui::Button::new(RichText::new("Delete").color(pal().err))).clicked() {
                                self.confirm = Some(("delete".into(), c.name.clone(), String::new()));
                                ui.close();
                            }
                        });
                        if running {
                            if stop_button(ui, self.stopping.contains(&c.name)).clicked() {
                                self.stop_device(&c.name);
                            }
                            if primary_button(ui, "Open").clicked() {
                                self.page = Page::Device(c.name.clone());
                            }
                        } else if primary_button(ui, "▶ Start").clicked() {
                            self.start_device(c.clone());
                        }
                        actions = ui.min_rect().expand(4.0);
                    });
                });
            })
            .response;
        // Double-click on the row background (not on its buttons) opens / starts the device.
        // Not `resp.interact(click)`: that registers a click target over the whole row,
        // on top of the row's own buttons, and swallowed clicks on the ☰ menu.
        let row_dbl = ui.input(|i| i.pointer.button_double_clicked(egui::PointerButton::Primary))
            && ui.rect_contains_pointer(resp.rect)
            && !ui.ctx().pointer_hover_pos().is_some_and(|p| actions.contains(p));
        if row_dbl {
            if running {
                self.page = Page::Device(c.name.clone());
            } else {
                self.start_device(c.clone());
            }
        }
        ui.add_space(4.0);
    }

    pub(super) fn snapshot_window(&mut self, ctx: &egui::Context) {
        let mut reload = None;
        let Some(w) = &mut self.snap_win else { return };
        let running = *self.running.get(&w.name).unwrap_or(&false);
        let mut open = true;
        let mut action: Option<(&str, String)> = None;
        egui::Window::new(format!("Snapshots · {}", w.name)).open(&mut open).collapsible(false).default_width(420.0).show(ctx, |ui| {
            ui.label(RichText::new("Save a clean state before an exercise, then roll back after it.").small().color(pal().muted));
            if running {
                ui.colored_label(pal().warn, "Stop the device to create, apply or delete snapshots.");
            }
            ui.add_enabled_ui(!running, |ui| {
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut w.new_tag).hint_text("snapshot name").desired_width(180.0));
                    if ui.button("Create snapshot").clicked() {
                        action = Some(("create", w.new_tag.clone()));
                    }
                });
                ui.separator();
                match &w.list {
                    Err(e) => {
                        ui.colored_label(pal().err, e);
                    }
                    Ok(l) if l.is_empty() => {
                        ui.label(RichText::new("No snapshots yet.").color(pal().muted));
                    }
                    Ok(l) => {
                        egui::Grid::new("snaps").striped(true).num_columns(4).show(ui, |ui| {
                            for s in l {
                                ui.label(RichText::new(&s.tag).strong().family(bold()));
                                ui.label(RichText::new(&s.date).small().color(pal().muted));
                                if ui.button("Restore").clicked() {
                                    action = Some(("apply", s.tag.clone()));
                                }
                                if ui.button("Delete").clicked() {
                                    action = Some(("snapdel", s.tag.clone()));
                                }
                                ui.end_row();
                            }
                        });
                    }
                }
            });
        });
        let name = w.name.clone();
        if !open {
            self.snap_win = None;
        }
        if let Some((a, tag)) = action {
            if a == "create" {
                let r = qemu::snapshot_create(&name, &tag);
                self.log(match r {
                    Ok(()) => format!("snapshot '{tag}' created"),
                    Err(e) => format!("error: {e}"),
                });
                reload = Some(name.clone());
            } else {
                self.confirm = Some((a.into(), name.clone(), tag));
            }
        }
        if let Some(n) = reload {
            self.load_snapshots(n);
        }
    }

    pub(super) fn confirm_window(&mut self, ctx: &egui::Context) {
        let Some((kind, name, tag)) = self.confirm.clone() else { return };
        let text = match kind.as_str() {
            "delete" => format!("Delete device '{name}' and everything installed on it?\nThis cannot be undone."),
            "apply" => format!("Restore '{name}' to snapshot '{tag}'?\nChanges made since then are lost."),
            "image" => format!("Delete the downloaded {tag}? You can download it again later."),
            "dlcancel" if self.downloads.contains_key(&name) => {
                format!("Stop downloading {tag} and delete what was downloaded so far?\nUse Pause instead to continue later.")
            }
            "dlcancel" => format!("Delete the partly downloaded {tag}?"),
            _ => format!("Delete snapshot '{tag}'?"),
        };
        let mut done = false;
        egui::Modal::new(egui::Id::unique("confirm")).show(ctx, |ui| {
            ui.set_width(360.0);
            ui.label(RichText::new("Are you sure?").strong().family(bold()).size(fs(16.0)));
            ui.add_space(4.0);
            ui.label(text);
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                let (yes, no) = match kind.as_str() {
                    "dlcancel" if self.downloads.contains_key(&name) => ("Stop and delete", "Keep downloading"),
                    "dlcancel" => ("Delete", "Keep it"),
                    _ => ("Confirm", "Cancel"),
                };
                if ui.add(egui::Button::new(RichText::new(yes).color(Color32::WHITE)).fill(pal().err.linear_multiply(0.8))).clicked() {
                    let msg = match kind.as_str() {
                        "dlcancel" => catalog::image(&name).ok_or("unknown image".to_string()).map(|i| {
                            qemu::stop_download(i, true);
                            format!("{} download cancelled and deleted", i.title)
                        }),
                        "delete" => qemu::delete(&name),
                        "apply" => qemu::snapshot_apply(&name, &tag).map(|_| format!("snapshot '{tag}' restored")),
                        "image" => catalog::image(&name).ok_or("unknown image".to_string()).and_then(qemu::delete_image),
                        _ => qemu::snapshot_delete(&name, &tag).map(|_| format!("snapshot '{tag}' deleted")),
                    };
                    self.log(msg.unwrap_or_else(|e| format!("error: {e}")));
                    if kind == "apply" || kind == "snapdel" {
                        self.load_snapshots(name.clone());
                    }
                    done = true;
                }
                if ui.button(no).clicked() {
                    done = true;
                }
            });
        });
        if done {
            self.confirm = None;
            self.refresh();
        }
    }
}

/// Fixed-width table column.
fn col(ui: &mut egui::Ui, w: f32, add: impl FnOnce(&mut egui::Ui)) {
    ui.allocate_ui_with_layout(egui::vec2(w, 34.0), egui::Layout::top_down(egui::Align::Min), |ui| {
        ui.set_min_width(w);
        ui.set_max_width(w);
        add(ui)
    });
}
