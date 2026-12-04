//! "New device" wizard: 1. Android version  2. Device model  3. Hardware & options.

use super::browser::{Browser, Purpose};
use super::widgets::*;
use super::{App, Msg};
use crate::catalog::{self, Kind, Stability, IMAGES, PROFILES, TIERS};
use crate::qemu;
use eframe::egui::{self, RichText};
use std::path::PathBuf;

pub struct Wizard {
    step: usize,
    image: usize,
    own_disk: bool,
    pub base: String,
    base_format: String,
    kind: Kind,
    profile: Option<usize>,
    cw: u32,
    ch: u32,
    cdpi: u32,
    tier: usize,
    custom_hw: bool,
    memory: u32,
    cpus: u32,
    gpu: bool,
    name: String,
    name_edited: bool,
    adb_port: u16,
    arm: bool,
    pub apks: Vec<PathBuf>,
    start_now: bool,
}

const STEPS: [&str; 3] = ["Android version", "Device", "Hardware & options"];

impl App {
    pub(super) fn open_wizard(&mut self) {
        let (port, _) = qemu::next_free_ports();
        let img = catalog::recommended_image(self.host.total_mb, self.host.accel_ok);
        let tier = catalog::recommended_tier(Some(self.host.total_mb), IMAGES[img].min_ram_mb);
        let mut w = Wizard {
            step: 0,
            image: img,
            own_disk: false,
            base: String::new(),
            base_format: "raw".into(),
            kind: Kind::Phone,
            profile: Some(0),
            cw: 720,
            ch: 1280,
            cdpi: 320,
            tier,
            custom_hw: false,
            memory: TIERS[tier].memory_mb,
            cpus: TIERS[tier].cpus,
            gpu: false,
            name: String::new(),
            name_edited: false,
            adb_port: port,
            arm: true,
            apks: vec![],
            start_now: true,
        };
        self.auto_name(&mut w);
        self.wizard = Some(w);
    }

    fn auto_name(&self, w: &mut Wizard) {
        if w.name_edited {
            return;
        }
        let dev = w.profile.map(|i| PROFILES[i].id).unwrap_or("custom");
        let ver = if w.own_disk { "own".to_string() } else { format!("android{}", IMAGES[w.image].version.replace('.', "")) };
        let base = format!("{dev}-{ver}");
        let mut name = base.clone();
        let mut i = 2;
        while self.instances.iter().any(|c| c.name == name) || self.pending.contains_key(&name) {
            name = format!("{base}-{i}");
            i += 1;
        }
        w.name = name;
    }

    pub(super) fn wizard_window(&mut self, ctx: &egui::Context) {
        let Some(mut w) = self.wizard.take() else { return };
        let mut close = false;
        let mut create = false;
        let mut browse: Option<Purpose> = None;

        let modal = egui::Modal::new(egui::Id::unique("wizard")).show(ctx, |ui| {
            ui.set_width(760.0);
            // header with steps
            ui.horizontal(|ui| {
                ui.label(RichText::new("New device").size(fs(20.0)).strong().family(bold()));
                ui.add_space(20.0);
                for (i, s) in STEPS.iter().enumerate() {
                    let (col, txt) = if i == w.step {
                        (pal().accent, RichText::new(format!("{} {s}", i + 1)).strong().family(bold()))
                    } else if i < w.step {
                        (pal().ok, RichText::new(format!("✔ {s}")))
                    } else {
                        (pal().muted, RichText::new(format!("{} {s}", i + 1)))
                    };
                    ui.label(txt.color(col));
                    if i < 2 {
                        ui.label(RichText::new("›").color(pal().muted));
                    }
                }
            });
            ui.separator();
            egui::ScrollArea::vertical().max_height(470.0).min_scrolled_height(470.0).auto_shrink([false, false]).show(ui, |ui| match w.step {
                0 => self.step_image(ui, &mut w, &mut browse),
                1 => self.step_device(ui, &mut w),
                _ => self.step_hardware(ui, &mut w, &mut browse),
            });
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("Cancel").clicked() {
                    close = true;
                }
                ui.label(RichText::new(self.wizard_summary(&w)).small().color(pal().muted));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if w.step < 2 {
                        let ok = w.step != 0 || !w.own_disk || !w.base.trim().is_empty();
                        if ui
                            .add_enabled(ok, egui::Button::new(RichText::new("Next  ›").family(bold()).color(egui::Color32::WHITE)).fill(BUTTON_RED).corner_radius(9).min_size(egui::vec2(96.0, 34.0)))
                            .clicked()
                        {
                            w.step += 1;
                        }
                    } else {
                        let label = match (w.own_disk, qemu::image_ready(&IMAGES[w.image])) {
                            (false, false) => format!("Download {} & create", fmt_bytes(IMAGES[w.image].bytes)),
                            _ => "Create device".to_string(),
                        };
                        if primary_button(ui, &label).clicked() {
                            create = true;
                        }
                    }
                    if w.step > 0 && ui.button("‹  Back").clicked() {
                        w.step -= 1;
                    }
                });
            });
        });
        // only Cancel / Esc close the wizard (a stray click outside must not lose the form)
        let _ = modal;
        if self.browser.is_none() && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            close = true;
        }
        if let Some(p) = browse {
            self.browser = Some(Browser::new(p, self.last_dir.clone()));
        }
        if create {
            if let Err(e) = self.create_from_wizard(&w) {
                self.log(format!("error: {e}"));
            } else {
                close = true;
            }
        }
        if !close {
            self.wizard = Some(w);
        }
    }

    fn wizard_summary(&self, w: &Wizard) -> String {
        let os = if w.own_disk { "Own image".to_string() } else { IMAGES[w.image].title.to_string() };
        let dev = w.profile.map(|i| format!("{} {}", PROFILES[i].maker, PROFILES[i].name)).unwrap_or_else(|| "Custom".into());
        format!("{os} · {dev} · {} · {} vCPU", fmt_mb(w.memory as u64), w.cpus)
    }

    // -------------------------------------------------------- step 1

    fn step_image(&mut self, ui: &mut egui::Ui, w: &mut Wizard, browse: &mut Option<Purpose>) {
        ui.label(RichText::new("Choose the Android version. Each one is downloaded once and shared by all your devices.").color(pal().muted));
        ui.add_space(6.0);
        let mut changed = false;
        let rec = catalog::recommended_image(self.host.total_mb, self.host.accel_ok);
        for (i, img) in catalog::listed() {
            let sel = !w.own_disk && w.image == i;
            let ready = qemu::image_ready(img);
            let r = card(ui, sel, ui.available_width() - 28.0, |ui| {
                ui.horizontal(|ui| {
                    version_tile(ui, img.version, img.api, 30.0);
                    ui.label(RichText::new(img.title).size(fs(17.0)).family(bold()));
                    ui.label(RichText::new(format!("API {}", img.api)).color(pal().muted));
                    match img.stability {
                        Stability::Tested => badge(ui, "Tested", pal().ok),
                        Stability::Experimental => badge(ui, "Experimental", pal().warn),
                    }
                    if i == rec {
                        badge(ui, "Recommended", pal().accent);
                    }
                    if !self.host.accel_ok && img.family == catalog::Family::Bliss {
                        badge(ui, "Too slow without KVM", pal().warn);
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ready {
                            ui.label(RichText::new("✔ Downloaded").color(pal().ok));
                        } else if let Some((a, b)) = self.downloads.get(img.id) {
                            ui.add(egui::ProgressBar::new(*a as f32 / (*b).max(1) as f32).desired_width(300.0).text(self.dl_label(img.id)));
                        } else {
                            ui.label(RichText::new(format!("{} download", fmt_bytes(img.bytes))).color(pal().muted));
                        }
                    });
                });
                ui.label(
                    RichText::new(format!(
                        "{} · min {} RAM{}",
                        img.build,
                        fmt_mb(img.min_ram_mb as u64),
                        if img.arm_builtin {
                            " · ARM + ARM64 apps"
                        } else if img.houdini.is_some() {
                            " · ARM apps"
                        } else {
                            " · x86 apps only (ARM-only apps: use 11-13)"
                        }
                    ))
                    .small()
                    .color(pal().muted),
                );
                ui.label(RichText::new(img.summary).small());
            });
            if r.clicked() {
                w.own_disk = false;
                w.image = i;
                changed = true;
            }
            ui.add_space(4.0);
        }
        let r = card(ui, w.own_disk, ui.available_width() - 28.0, |ui| {
            ui.label(RichText::new("Own disk image (advanced)").strong().family(bold()));
            ui.label(
                RichText::new("Boot an existing Android-x86 / BlissOS disk image (.img or .qcow2). The original file is never modified.")
                    .small()
                    .color(pal().muted),
            );
        });
        if r.clicked() {
            w.own_disk = true;
            changed = true;
        }
        if w.own_disk {
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut w.base).hint_text("/path/to/android.img").desired_width(380.0));
                if ui.button("Browse...").clicked() {
                    *browse = Some(Purpose::BaseImage);
                }
                ui.selectable_value(&mut w.base_format, "raw".to_string(), "raw");
                ui.selectable_value(&mut w.base_format, "qcow2".to_string(), "qcow2");
            });
        }
        if changed {
            let img = &IMAGES[w.image];
            if !w.custom_hw {
                w.tier = catalog::recommended_tier(Some(self.host.total_mb), if w.own_disk { 2048 } else { img.min_ram_mb });
                w.memory = TIERS[w.tier].memory_mb;
                w.cpus = TIERS[w.tier].cpus;
            }
            w.gpu = !w.own_disk && img.gpu_recommended && cfg!(unix);
            w.arm = !w.own_disk && img.houdini.is_some();
            self.auto_name(w);
        }
    }

    // -------------------------------------------------------- step 2

    fn step_device(&mut self, ui: &mut egui::Ui, w: &mut Wizard) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Choose a device model. This sets the screen size and density.").color(pal().muted));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.selectable_value(&mut w.kind, Kind::Tablet, "Tablets");
                ui.selectable_value(&mut w.kind, Kind::Phone, "Phones");
            });
        });
        ui.add_space(6.0);
        let mut picked = None;
        let col_w = (ui.available_width() - 60.0) / 3.0;
        egui::Grid::new("profiles").num_columns(3).spacing([10.0, 10.0]).show(ui, |ui| {
            let mut n = 0;
            for (i, p) in PROFILES.iter().enumerate().filter(|(_, p)| p.kind == w.kind) {
                let r = card(ui, w.profile == Some(i), col_w - 24.0, |ui| {
                    ui.label(RichText::new(p.maker).small().color(pal().muted));
                    ui.label(RichText::new(p.name).strong().family(bold()));
                    ui.label(RichText::new(format!("{}×{} · {} dpi · {}\"", p.width, p.height, p.dpi, p.inches)).small().color(pal().muted));
                });
                if r.clicked() {
                    picked = Some(Some(i));
                }
                n += 1;
                if n % 3 == 0 {
                    ui.end_row();
                }
            }
            let r = card(ui, w.profile.is_none(), col_w - 24.0, |ui| {
                ui.label(RichText::new("Any size").small().color(pal().muted));
                ui.label(RichText::new("Custom").strong().family(bold()));
                ui.label(RichText::new("Set your own resolution").small().color(pal().muted));
            });
            if r.clicked() {
                picked = Some(None);
            }
        });
        if let Some(p) = picked {
            w.profile = p;
            if let Some(i) = p {
                let pr = &PROFILES[i];
                (w.cw, w.ch, w.cdpi) = (pr.width, pr.height, pr.dpi);
            }
            self.auto_name(w);
        }
        if w.profile.is_none() {
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label("Width");
                ui.add(egui::DragValue::new(&mut w.cw).range(320..=3840));
                ui.label("Height");
                ui.add(egui::DragValue::new(&mut w.ch).range(320..=3840));
                ui.label("Density (dpi)");
                ui.add(egui::DragValue::new(&mut w.cdpi).range(120..=640));
            });
        }
        let probe = qemu::Config { resolution: format!("{} x {}", w.cw, w.ch), dpi: w.cdpi, ..Default::default() };
        if let Some((gw, gh, gd)) = probe.guest_mode() {
            if (gw, gh) != (w.cw, w.ch) {
                ui.label(RichText::new(format!("Shown at {gw}×{gh} @ {gd} dpi (same layout, fewer pixels - keeps it fast).")).small().color(pal().muted));
            }
        }
    }

    // -------------------------------------------------------- step 3

    fn step_hardware(&mut self, ui: &mut egui::Ui, w: &mut Wizard, browse: &mut Option<Purpose>) {
        let host_total = self.host.total_mb;
        let min_ram = if w.own_disk { 1024 } else { IMAGES[w.image].min_ram_mb };
        let rec = catalog::recommended_tier(Some(host_total), min_ram);
        ui.label(RichText::new("Performance").strong().family(bold()));
        ui.horizontal_wrapped(|ui| {
            let cw = (ui.available_width() - 70.0) / 4.0;
            for (i, t) in TIERS.iter().enumerate() {
                let too_big = host_total > 0 && t.memory_mb as u64 > host_total * 3 / 4;
                let r = card(ui, !w.custom_hw && w.tier == i, cw - 24.0, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(t.name).strong().family(bold()));
                        if i == rec {
                            badge(ui, "Best fit", pal().ok);
                        }
                    });
                    ui.label(format!("{} · {} vCPU", fmt_mb(t.memory_mb as u64), t.cpus));
                    ui.label(RichText::new(format!("for {}", t.for_hosts)).small().color(pal().muted));
                    if too_big {
                        ui.label(RichText::new("too big for this PC").small().color(pal().err));
                    } else if t.memory_mb < min_ram {
                        ui.label(RichText::new("below image minimum").small().color(pal().warn));
                    }
                });
                if r.clicked() {
                    w.custom_hw = false;
                    w.tier = i;
                    w.memory = t.memory_mb;
                    w.cpus = t.cpus;
                }
            }
        });
        ui.horizontal(|ui| {
            ui.checkbox(&mut w.custom_hw, "Custom");
            ui.add_enabled_ui(w.custom_hw, |ui| {
                ui.add(egui::Slider::new(&mut w.memory, 1024..=16384).step_by(256.0).suffix(" MB").text("RAM"));
                ui.add(egui::Slider::new(&mut w.cpus, 1..=self.host.cores.clamp(1, 16)).text("vCPU"));
            });
        });
        if host_total > 0 && w.memory as u64 * 2 > host_total {
            ui.colored_label(pal().warn, format!("This uses more than half of your {} RAM - close other programs while it runs.", fmt_mb(host_total)));
        }
        if w.memory < min_ram {
            ui.colored_label(pal().warn, format!("This Android version needs at least {}.", fmt_mb(min_ram as u64)));
        }
        ui.add_space(8.0);

        egui::Grid::new("opts").num_columns(2).spacing([14.0, 8.0]).show(ui, |ui| {
            ui.label("Name");
            if ui.add(egui::TextEdit::singleline(&mut w.name).desired_width(260.0)).changed() {
                w.name_edited = true;
            }
            ui.end_row();

            ui.label("Graphics");
            ui.horizontal(|ui| {
                ui.selectable_value(&mut w.gpu, false, "Software").on_hover_text("Works on every computer. Best for Android 7-9.");
                ui.add_enabled_ui(cfg!(unix), |ui| {
                    ui.selectable_value(&mut w.gpu, true, "GPU (virgl)")
                        .on_hover_text("Uses your graphics card through virgl. Smoother for Android 11/13. Linux only.");
                });
            });
            ui.end_row();

            let has_arm = !w.own_disk && IMAGES[w.image].houdini.is_some();
            ui.label("ARM apps");
            if !w.own_disk && IMAGES[w.image].arm_builtin {
                ui.label(RichText::new("✔ Built in (armeabi-v7a and arm64-v8a)").color(pal().ok));
            } else if !has_arm && !w.own_disk {
                ui.label(RichText::new("Not available on this version: ARM-only apps need Android 11, 12 or 13").color(pal().muted));
            } else {
                ui.add_enabled_ui(has_arm, |ui| {
                    ui.checkbox(&mut w.arm, "Run ARM-only apps (Intel Houdini, downloaded once)")
                        .on_hover_text("Many real-world APKs only contain ARM code. Houdini translates armeabi-v7a to x86.");
                });
            }
            ui.end_row();

            ui.label("ADB port");
            ui.horizontal(|ui| {
                ui.add(egui::DragValue::new(&mut w.adb_port).range(1024..=65000));
                ui.label(RichText::new(format!("adb connect 127.0.0.1:{}", w.adb_port)).small().monospace().color(pal().muted));
            });
            ui.end_row();

            ui.label("Apps");
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    if ui.button("Add APK...").clicked() {
                        *browse = Some(Purpose::WizardApk);
                    }
                    ui.label(RichText::new("installed automatically on first boot (or drop them here)").small().color(pal().muted));
                });
                let mut remove = None;
                for (i, a) in w.apks.iter().enumerate() {
                    ui.horizontal(|ui| {
                        if ui.small_button("✖").clicked() {
                            remove = Some(i);
                        }
                        ui.label(RichText::new(a.file_name().unwrap_or_default().to_string_lossy()).small());
                    });
                }
                if let Some(i) = remove {
                    w.apks.remove(i);
                }
            });
            ui.end_row();

            ui.label("");
            ui.checkbox(&mut w.start_now, "Start the device when it is ready");
            ui.end_row();
        });
    }

    // -------------------------------------------------------- create

    fn create_from_wizard(&mut self, w: &Wizard) -> Result<(), String> {
        let name = w.name.trim().to_string();
        if !qemu::valid_tag(&name) {
            return Err("name: use letters, digits, '.', '_' or '-' (no spaces)".into());
        }
        if self.instances.iter().any(|c| c.name == name) {
            return Err(format!("a device called '{name}' already exists"));
        }
        let img = (!w.own_disk).then(|| &IMAGES[w.image]);
        let (_, disp) = qemu::next_free_ports();
        let model = w.profile.map(|i| format!("{} {}", PROFILES[i].maker, PROFILES[i].name)).unwrap_or_else(|| "Custom".into());
        let cfg = qemu::Config {
            name: name.clone(),
            memory_mb: w.memory,
            cpus: w.cpus,
            adb_port: w.adb_port,
            vnc_display: disp,
            android: img.map(|i| i.version.to_string()).unwrap_or_else(|| "custom".into()),
            resolution: format!("{} x {}", w.cw, w.ch),
            access: "Rooted".into(),
            model,
            base: w.own_disk.then(|| w.base.trim().to_string()),
            base_format: w.base_format.clone(),
            iso: img.map(|i| qemu::image_path(i).to_string_lossy().into_owned()),
            arm_bridge: w.arm && img.is_some_and(|i| i.houdini.is_some()),
            pending_apks: vec![],
            image: img.map(|i| i.id.to_string()).unwrap_or_default(),
            profile: w.profile.map(|i| PROFILES[i].id.to_string()).unwrap_or_default(),
            dpi: w.cdpi,
            graphics: if w.gpu { "gpu".into() } else { "software".into() },
        };
        let apks = w.apks.clone();
        let start = w.start_now;
        self.pending.insert(name.clone(), img.map(|i| i.id.to_string()).unwrap_or_default());
        self.log(format!("creating '{name}'..."));
        let send = self.sender();
        let poke = self.refresh_tx.clone();
        std::thread::spawn(move || {
            send(Msg::Busy(name.clone(), true));
            let fail = |e: String| {
                send(Msg::Log(format!("error: {e}")));
                send(Msg::Busy(name.clone(), false));
            };
            if let Some(img) = img {
                if !qemu::image_ready(img) {
                    send(Msg::Log(format!("downloading {} ({})...", img.title, img.build)));
                    let s2 = send.clone();
                    let id = img.id.to_string();
                    let s3 = send.clone();
                    let r = qemu::download_image(img, move |a, b| s2(Msg::Download(id.clone(), a, b)), move |m| s3(Msg::Log(m)));
                    send(Msg::DownloadEnd(img.id.into()));
                    if let Err(e) = r {
                        send(Msg::Log(super::download_error(img.title, &e)));
                        send(Msg::Log(format!("'{}' was not created", cfg.name)));
                        send(Msg::Busy(name.clone(), false));
                        return;
                    }
                }
            }
            if let Err(e) = qemu::create(&cfg) {
                return fail(e);
            }
            for a in &apks {
                send(Msg::Log(qemu::queue_apk(&cfg.name, a).unwrap_or_else(|e| format!("error: {e}"))));
            }
            send(Msg::Log(format!("created '{}'", cfg.name)));
            let _ = poke.send(());
            if !start {
                send(Msg::Busy(name.clone(), false));
                return;
            }
            match qemu::start(&cfg) {
                Ok(s) => send(Msg::Log(s)),
                Err(e) => return fail(e),
            }
            let _ = poke.send(());
            send(Msg::Open(cfg.name.clone()));
            send(Msg::Busy(name.clone(), false));
            super::provision(&cfg.name, &send);
            let _ = poke.send(());
        });
        Ok(())
    }
}
