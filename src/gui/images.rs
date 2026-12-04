//! "Android images" page: download / delete the Android versions in the catalog.

use super::widgets::*;
use super::{App, Msg};
use crate::catalog::{self, Stability, IMAGES};
use crate::{platform, qemu};
use eframe::egui::{self, RichText};

impl App {
    pub(super) fn images_page(&mut self, ui: &mut egui::Ui) {
        egui::Frame::new().inner_margin(egui::Margin::symmetric(24, 18)).show(ui, |ui| {
            page_header(ui, "Android images", "Download an Android version once; every device you create with it shares the same image.");
            let used: u64 = IMAGES.iter().map(qemu::image_bytes_on_disk).sum();
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("Using {} in", fmt_bytes(used))).color(pal().muted));
                let dir = qemu::images_dir();
                if ui.link(dir.to_string_lossy()).clicked() {
                    let _ = std::fs::create_dir_all(&dir);
                    platform::open(&dir.to_string_lossy());
                }
            });
            ui.horizontal(|ui| {
                if ui
                    .button("📂 Import image file...")
                    .on_hover_text("Use an Android image copied from a USB stick or a classmate's laptop (no internet needed)")
                    .clicked()
                {
                    self.browser = Some(super::browser::Browser::new(super::browser::Purpose::ImportImage, self.last_dir.clone()));
                }
                ui.label(
                    RichText::new("Classroom tip: download each image once, then share the .iso from the folder above; others import it here.")
                        .small()
                        .color(pal().muted),
                );
            });
            ui.add_space(8.0);
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                for img in IMAGES.iter().filter(|i| i.listed || qemu::image_bytes_on_disk(i) > 0) {
                    self.image_card(ui, img);
                    ui.add_space(6.0);
                }
                ui.add_space(10.0);
                ui.label(RichText::new("About these images").strong().family(bold()));
                ui.label(
                    RichText::new(
                        "Android-x86 and BlissOS are open-source x86 builds of Android, downloaded from their official \
                         SourceForge projects. They have no Google Play; install apps from APK files. \
                         \"Tested\" images are checked by AfricaHackOn for boot, ADB, APK install, root, proxy CA and ARM apps.",
                    )
                    .small()
                    .color(pal().muted),
                );
            });
        });
    }

    fn image_card(&mut self, ui: &mut egui::Ui, img: &'static catalog::Image) {
        let ready = qemu::image_ready(img);
        let users = self.instances.iter().filter(|c| c.catalog_image().map(|i| i.id) == Some(img.id)).count();
        surface().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                version_tile(ui, img.version, if img.listed { img.api } else { 0 }, 52.0);
                ui.add_space(6.0);
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(img.title).size(fs(18.0)).family(bold()));
                        ui.label(RichText::new(format!("API {}", img.api)).color(pal().muted));
                        match img.stability {
                            Stability::Tested => badge(ui, "Tested", pal().ok),
                            Stability::Experimental => badge(ui, "Experimental", pal().warn),
                        }
                        if !img.listed {
                            badge(ui, "Retired", pal().muted);
                        }
                        if img.arm_builtin {
                            badge(ui, "ARM + ARM64 apps", pal().info);
                        } else if img.houdini.is_some() {
                            badge(ui, "ARM apps", pal().info);
                        }
                        if img.gpu_recommended {
                            badge(ui, "GPU recommended", pal().violet);
                        }
                    });
                    ui.label(
                        RichText::new(format!("{} · {} · needs {} RAM", img.build, fmt_bytes(img.bytes), fmt_mb(img.min_ram_mb as u64)))
                            .small()
                            .color(pal().muted),
                    );
                    ui.add(egui::Label::new(RichText::new(img.summary).small()).wrap());
                    if users > 0 {
                        ui.label(RichText::new(format!("Used by {users} device(s)")).small().color(pal().muted));
                    }
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if let Some((a, b)) = self.downloads.get(img.id) {
                        if ui.button("✖ Cancel").on_hover_text("Stop and delete what was downloaded").clicked() {
                            self.confirm = Some(("dlcancel".into(), img.id.into(), img.title.into()));
                        }
                        if ui.button("⏸ Pause").on_hover_text("Stop now and continue later from the same point").clicked() {
                            qemu::stop_download(img, false);
                        }
                        ui.add(egui::ProgressBar::new(*a as f32 / (*b).max(1) as f32).desired_width(330.0).text(self.dl_label(img.id)));
                    } else if ready {
                        if ui
                            .add_enabled(users == 0, egui::Button::new("Delete"))
                            .on_disabled_hover_text("Delete the devices that use it first")
                            .clicked()
                        {
                            self.confirm = Some(("image".into(), img.id.into(), img.title.into()));
                        }
                        ui.label(RichText::new("✔ Downloaded").color(pal().ok));
                    } else {
                        let partial = qemu::image_bytes_on_disk(img);
                        let label = if partial > 0 { "Resume download" } else { "Download" };
                        if primary_button(ui, label).clicked() {
                            self.download_image(img);
                        }
                        if partial > 0 {
                            ui.label(RichText::new(format!("{} of {} downloaded", fmt_bytes(partial), fmt_bytes(img.bytes))).small().color(pal().muted));
                            if ui.button("Discard").on_hover_text("Delete the partly downloaded file").clicked() {
                                self.confirm = Some(("dlcancel".into(), img.id.into(), img.title.into()));
                            }
                        }
                    }
                });
            });
        });
    }

    pub(super) fn import_image(&mut self, src: std::path::PathBuf) {
        let send = self.sender();
        let key = format!("import:{}", src.file_name().unwrap_or_default().to_string_lossy());
        send(Msg::Log(format!("importing {}...", src.display())));
        std::thread::spawn(move || {
            let s2 = send.clone();
            let k2 = key.clone();
            let r = qemu::import_image(&src, move |a, b| s2(Msg::Download(k2.clone(), a, b)));
            send(Msg::DownloadEnd(key));
            send(Msg::Log(match r {
                Ok(img) => format!("{} imported and verified", img.title),
                Err(e) => format!("error: {e}"),
            }));
        });
    }

    pub(super) fn download_image(&mut self, img: &'static catalog::Image) {
        if self.downloads.contains_key(img.id) {
            return;
        }
        self.downloads.insert(img.id.into(), (qemu::image_bytes_on_disk(img), img.bytes));
        let send = self.sender();
        std::thread::spawn(move || {
            let s2 = send.clone();
            let id = img.id.to_string();
            let s3 = send.clone();
            let r = qemu::download_image(img, move |a, b| s2(Msg::Download(id.clone(), a, b)), move |m| s3(Msg::Log(m)));
            send(Msg::DownloadEnd(img.id.into()));
            send(Msg::Log(match r {
                Ok(_) => format!("{} downloaded", img.title),
                Err(e) => super::download_error(img.title, &e),
            }));
        });
    }
}
