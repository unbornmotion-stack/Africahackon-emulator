//! Device page: the Android screen, a side toolbar (like Genymotion's) and a
//! drawer with tools: Apps, Proxy & CA, Battery, Network, Identity, Info.

use super::browser::{Browser, Purpose};
use super::widgets::*;
use super::{App, Msg, Page, SnapWin, Tool};
use crate::{adb, platform, qemu, vnc};
use eframe::egui::{self, Color32, RichText};
use std::path::Path;
use std::time::Instant;

impl App {
    /// Keep one VNC connection: to the device on screen, if it is running.
    pub(super) fn sync_vnc(&mut self) {
        let want = self.current_running().map(|c| c.vnc_port());
        let have = self.vnc.as_ref().map(|v| v.port);
        if want != have {
            self.vnc = None;
            self.tex = None;
            self.tex_gen = 0;
            self.tex_size = [0, 0];
            if let Some(p) = want {
                let ctx = self.ctx.clone();
                self.vnc = Some(vnc::VncClient::connect(p, move || ctx.request_repaint()));
                if let Some(c) = self.current_running() {
                    self.refresh_packages(c.name.clone(), c.adb_serial());
                }
            }
        }
    }

    pub(super) fn device_page(&mut self, ui: &mut egui::Ui, name: &str) {
        let Some(c) = self.cfg(name) else {
            ui.centered_and_justified(|ui| {
                ui.spinner();
            });
            return;
        };
        let running = self.is_running(name);

        // header
        egui::Panel::top("dev_header").frame(egui::Frame::new().fill(pal().nav_bg).inner_margin(egui::Margin::symmetric(14, 8))).show(ui, |ui| {
            ui.horizontal(|ui| {
                if ui.button("‹ Devices").clicked() {
                    self.page = Page::Devices;
                }
                ui.separator();
                status_dot(ui, if running { pal().ok } else { pal().dot_off });
                ui.label(RichText::new(&c.name).strong().family(bold()).size(fs(16.0)));
                let os = c.catalog_image().map(|i| i.title).unwrap_or("Own image");
                ui.label(RichText::new(format!("{os} · {} · {}", c.model, c.resolution)).color(pal().muted));
                if self.busy.contains(name) {
                    ui.spinner();
                    ui.label(RichText::new("setting up...").small().color(pal().muted));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if running {
                        if stop_button(ui, self.stopping.contains(name)).clicked() {
                            self.stop_device(name);
                        }
                    } else if primary_button(ui, "▶ Start").clicked() {
                        self.start_device(c.clone());
                    }
                    if ui.button("Snapshots").clicked() {
                        self.snap_win = Some(SnapWin { name: c.name.clone(), list: Ok(vec![]), new_tag: "clean".into() });
                        self.load_snapshots(c.name.clone());
                    }
                });
            });
        });

        // tool drawer (outermost right) and toolbar
        if let Some(tool) = self.tool {
            egui::Panel::right("dev_drawer")
                .default_size(330.0)
                .size_range(280.0..=480.0)
                .frame(egui::Frame::new().fill(pal().nav_bg).inner_margin(egui::Margin::same(12)))
                .show(ui, |ui| {
                    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| self.tool_panel(ui, tool, &c, running));
                });
        }
        egui::Panel::right("dev_toolbar")
            .exact_size(58.0)
            .resizable(false)
            .frame(egui::Frame::new().fill(pal().toolbar_bg).inner_margin(egui::Margin::symmetric(8, 10)))
            .show(ui, |ui| self.toolbar(ui, &c, running));

        egui::CentralPanel::default().frame(egui::Frame::new().fill(SCREEN_BG)).show(ui, |ui| {
            if running {
                self.screen(ui);
            } else {
                ui.centered_and_justified(|ui| {
                    ui.vertical_centered(|ui| {
                        ui.add_space(ui.available_height() / 2.0 - 60.0);
                        ui.label(RichText::new("Device is off").size(fs(18.0)).color(pal().muted));
                        ui.add_space(8.0);
                        if primary_button(ui, "▶  Start").clicked() {
                            self.start_device(c.clone());
                        }
                        if !c.pending_apks.is_empty() {
                            ui.label(RichText::new(format!("{} APK(s) will be installed at next boot", c.pending_apks.len())).small().color(pal().muted));
                        }
                    });
                });
            }
        });
    }

    fn toolbar(&mut self, ui: &mut egui::Ui, c: &qemu::Config, running: bool) {
        ui.vertical_centered(|ui| {
            ui.add_enabled_ui(running, |ui| {
                for (icon, tip, code) in [("📴", "Power (screen on/off)", "26"), ("🔊", "Volume up", "24"), ("🔉", "Volume down", "25")] {
                    if tool_button(ui, icon, tip, false).clicked() {
                        let code = code.to_string();
                        self.adb_job(move |s| adb::keyevent(&s, &code));
                    }
                }
                if tool_button(ui, "⟳", "Rotate", false).clicked() {
                    self.rotation = (self.rotation + 1) % 4;
                    let r = self.rotation;
                    self.adb_job(move |s| {
                        adb::shell(&s, &format!("settings put system accelerometer_rotation 0; settings put system user_rotation {r}"))
                            .map(|_| format!("rotation {}°", r as u32 * 90))
                    });
                }
                ui.add_space(6.0);
                for (icon, tip, code) in [("◀", "Back", "4"), ("⏺", "Home", "3"), ("▣", "Recent apps", "187")] {
                    if tool_button(ui, icon, tip, false).clicked() {
                        let code = code.to_string();
                        self.adb_job(move |s| adb::keyevent(&s, &code));
                    }
                }
                ui.add_space(6.0);
                if tool_button(ui, "📷", "Screenshot (saved to Pictures/AfricaHackOn)", false).clicked() {
                    self.screenshot();
                }
                let rec = self.recording.is_some();
                if tool_button(ui, if rec { "⏹" } else { "🎥" }, if rec { "Stop recording" } else { "Record video (max 3 min)" }, rec).clicked() {
                    self.toggle_recording();
                }
            });
            if tool_button(ui, "📦", "Install APK", false).clicked() {
                self.browser = Some(Browser::new(Purpose::InstallApk(c.name.clone()), self.last_dir.clone()));
            }
            ui.add_space(10.0);
            ui.separator();
            ui.add_space(4.0);
            for (t, icon, tip) in [
                (Tool::Apps, "📲", "Apps"),
                (Tool::Proxy, "🔒", "Proxy & CA (traffic analysis)"),
                (Tool::Battery, "🔋", "Battery"),
                (Tool::Network, "🌐", "Network"),
                (Tool::Identity, "🆔", "Device identity"),
                (Tool::Info, "ℹ", "Device info & ADB"),
            ] {
                let active = self.tool == Some(t);
                if tool_button(ui, icon, tip, active).clicked() {
                    self.tool = if active { None } else { Some(t) };
                }
            }
        });
    }

    // ------------------------------------------------------------ screen

    fn screen(&mut self, ui: &mut egui::Ui) {
        let Some(v) = &self.vnc else { return };
        let (w, h, connected, status) = {
            let mut f = v.frame.lock().unwrap();
            if f.generation != self.tex_gen && f.width > 0 {
                let full = f.resized || self.tex.is_none() || self.tex_size != [f.width, f.height];
                if full {
                    let img = egui::ColorImage::from_rgba_premultiplied([f.width, f.height], &f.rgba);
                    match &mut self.tex {
                        Some(t) => t.set(img, egui::TextureOptions::LINEAR),
                        None => self.tex = Some(self.ctx.load_texture("vnc-screen", img, egui::TextureOptions::LINEAR)),
                    }
                    self.tex_size = [f.width, f.height];
                } else if let (Some((x0, y0, x1, y1)), Some(t)) = (f.dirty, self.tex.as_mut()) {
                    // upload only the changed rectangle
                    let (rw, rh) = (x1 - x0, y1 - y0);
                    let mut px = Vec::with_capacity(rw * rh);
                    for y in y0..y1 {
                        let row = &f.rgba[(y * f.width + x0) * 4..(y * f.width + x1) * 4];
                        px.extend(row.chunks_exact(4).map(|p| Color32::from_rgba_premultiplied(p[0], p[1], p[2], 255)));
                    }
                    t.set_partial([x0, y0], egui::ColorImage::new([rw, rh], px), egui::TextureOptions::LINEAR);
                }
                f.dirty = None;
                f.resized = false;
                self.tex_gen = f.generation;
            }
            (f.width, f.height, f.connected, f.status.clone())
        };
        if !connected || self.tex.is_none() {
            ui.centered_and_justified(|ui| {
                ui.label(RichText::new(if status.is_empty() { "Starting display...".into() } else { status }).color(pal().muted));
            });
            return;
        }
        let avail = ui.available_rect_before_wrap().shrink(12.0);
        let scale = (avail.width() / w as f32).min(avail.height() / h as f32).min(2.0);
        let rect = egui::Rect::from_center_size(avail.center(), egui::vec2(w as f32 * scale, h as f32 * scale));
        ui.allocate_rect(ui.available_rect_before_wrap(), egui::Sense::hover());
        let resp = ui.interact(rect, ui.scope_id().with("vnc-screen"), egui::Sense::click_and_drag());
        ui.painter().rect_filled(rect.expand(6.0), 14.0, Color32::from_gray(8));
        ui.painter().image(
            self.tex.as_ref().unwrap().id(),
            rect,
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            Color32::WHITE,
        );
        if self.ctx.input(|i| !i.raw.hovered_files.is_empty()) {
            ui.painter().rect_filled(rect, 4.0, Color32::from_black_alpha(170));
            ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "Drop .apk to install", egui::FontId::proportional(22.0), Color32::WHITE);
        }
        if !self.remote_control {
            return;
        }
        if resp.clicked() || resp.drag_started() {
            resp.request_focus();
        }
        let to_fb = |p: egui::Pos2| -> (u16, u16) {
            let x = ((p.x - rect.min.x) / rect.width() * w as f32).clamp(0.0, w as f32 - 1.0);
            let y = ((p.y - rect.min.y) / rect.height() * h as f32).clamp(0.0, h as f32 - 1.0);
            (x as u16, y as u16)
        };
        let events = ui.input(|i| i.events.clone());
        let v = self.vnc.as_ref().unwrap();
        let tracking = resp.hovered() || self.buttons != 0;
        for ev in &events {
            match ev {
                egui::Event::PointerMoved(p) if tracking => {
                    let (x, y) = to_fb(*p);
                    v.pointer(x, y, self.buttons);
                }
                egui::Event::PointerButton { pos, button, pressed, .. } if rect.contains(*pos) || !pressed => {
                    let bit = match button {
                        egui::PointerButton::Primary => 1,
                        egui::PointerButton::Middle => 2,
                        egui::PointerButton::Secondary => 4,
                        _ => 0,
                    };
                    if *pressed {
                        self.buttons |= bit;
                    } else {
                        self.buttons &= !bit;
                    }
                    let (x, y) = to_fb(*pos);
                    v.pointer(x, y, self.buttons);
                }
                egui::Event::MouseWheel { delta, .. } if resp.hovered() => {
                    if let Some(p) = resp.hover_pos() {
                        let (x, y) = to_fb(p);
                        let bit = if delta.y > 0.0 { 8 } else { 16 };
                        v.pointer(x, y, self.buttons | bit);
                        v.pointer(x, y, self.buttons);
                    }
                }
                egui::Event::Text(t) if resp.has_focus() => {
                    for ch in t.chars() {
                        v.tap_key(ch as u32, needs_shift(ch));
                    }
                }
                egui::Event::Key { key, pressed, .. } if resp.has_focus() => {
                    if let Some(k) = keysym(*key) {
                        v.key(k, *pressed);
                    }
                }
                _ => {}
            }
        }
        if resp.has_focus() {
            ui.memory_mut(|m| {
                m.set_focus_lock_filter(resp.id, egui::EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: true })
            });
        }
    }

    fn screenshot(&mut self) {
        let Some(v) = &self.vnc else { return };
        let (w, h, rgba) = {
            let f = v.frame.lock().unwrap();
            (f.width, f.height, f.rgba.clone())
        };
        if w == 0 {
            return;
        }
        let path = platform::output_dir("Pictures").join(format!("screenshot-{}.png", platform::stamp()));
        match save_png(&path, w, h, &rgba) {
            Ok(()) => self.log(format!("screenshot saved: {}", path.display())),
            Err(e) => self.log(format!("error: screenshot: {e}")),
        }
    }

    fn toggle_recording(&mut self) {
        if let Some((serial, child)) = self.recording.take() {
            self.log("saving recording...".into());
            self.job(move || adb::finish_recording(&serial, child));
        } else if let Some(c) = self.current_running() {
            match adb::start_recording(&c.adb_serial()) {
                Ok(ch) => {
                    self.recording = Some((c.adb_serial(), ch));
                    self.log("recording (max 3 min) - click the stop button to save".into());
                }
                Err(e) => self.log(format!("error: {e}")),
            }
        }
    }

    // ------------------------------------------------------------ tool drawer

    fn tool_panel(&mut self, ui: &mut egui::Ui, tool: Tool, c: &qemu::Config, running: bool) {
        let title = match tool {
            Tool::Apps => "Apps",
            Tool::Proxy => "Proxy & CA",
            Tool::Battery => "Battery",
            Tool::Network => "Network",
            Tool::Identity => "Device identity",
            Tool::Info => "Device info",
        };
        ui.horizontal(|ui| {
            ui.label(RichText::new(title).size(fs(17.0)).strong().family(bold()));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("✖").on_hover_text("Close panel").clicked() {
                    self.tool = None;
                }
            });
        });
        ui.separator();
        if !running && !matches!(tool, Tool::Apps | Tool::Info) {
            ui.label(RichText::new("Start the device to use this tool.").color(pal().muted));
            return;
        }
        match tool {
            Tool::Apps => self.apps_tool(ui, c, running),
            Tool::Proxy => self.proxy_tool(ui, c),
            Tool::Battery => self.battery_tool(ui),
            Tool::Network => self.network_tool(ui, c),
            Tool::Identity => self.identity_tool(ui),
            Tool::Info => self.info_tool(ui, c, running),
        }
    }

    fn apps_tool(&mut self, ui: &mut egui::Ui, c: &qemu::Config, running: bool) {
        ui.horizontal(|ui| {
            if primary_button(ui, "Install APK...").clicked() {
                self.browser = Some(Browser::new(Purpose::InstallApk(c.name.clone()), self.last_dir.clone()));
            }
            if running && ui.button("⟳ Refresh").clicked() {
                self.refresh_packages(c.name.clone(), c.adb_serial());
            }
        });
        ui.label(
            RichText::new(if running {
                "Or drag & drop .apk files onto the screen."
            } else {
                "Device is off: APKs are queued and installed at next boot."
            })
            .small()
            .color(pal().muted),
        );
        ui.add_space(6.0);

        // ARM translation
        let has_houdini = c.catalog_image().is_some_and(|i| i.houdini.is_some());
        ui.horizontal(|ui| {
            ui.label(RichText::new("ARM apps").strong().family(bold()));
            let builtin = c.catalog_image().is_some_and(|i| i.arm_builtin);
            match (running, self.arm.get(&c.name).copied(), has_houdini) {
                _ if builtin => {
                    badge(ui, "built in", pal().ok);
                    ui.label(RichText::new("armeabi-v7a and arm64-v8a").small().color(pal().muted));
                }
                (_, _, false) => {
                    ui.label(RichText::new("not available for this Android version").small().color(pal().muted));
                }
                (true, Some(true), _) => {
                    badge(ui, "enabled", pal().ok);
                }
                (true, _, _) => {
                    if ui.button("Enable").on_hover_text("Downloads Intel Houdini once, so ARM-only apps can run").clicked() {
                        let (name, serial, cfg) = (c.name.clone(), c.adb_serial(), c.clone());
                        let send = self.sender();
                        std::thread::spawn(move || {
                            send(Msg::Busy(name.clone(), true));
                            send(Msg::Log("enabling ARM apps (downloading Houdini if needed)...".into()));
                            let r = qemu::download_houdini(&cfg).and_then(|p| adb::enable_arm(&serial, &p));
                            send(Msg::Log(r.unwrap_or_else(|e| format!("error: {e}"))));
                            send(Msg::Arm(name.clone(), adb::arm_enabled(&serial)));
                            if let Ok(mut cfg) = qemu::load_config(&name) {
                                cfg.arm_bridge = true;
                                let _ = qemu::save_config(&cfg);
                            }
                            send(Msg::Busy(name, false));
                        });
                    }
                }
                (false, _, _) => {
                    ui.label(RichText::new(if c.arm_bridge { "on (applied at boot)" } else { "off" }).small().color(pal().muted));
                }
            }
        });

        if !c.pending_apks.is_empty() {
            ui.add_space(6.0);
            ui.label(RichText::new(format!("Queued for next boot ({})", c.pending_apks.len())).strong().family(bold()));
            for p in &c.pending_apks {
                ui.label(RichText::new(Path::new(p).file_name().unwrap_or_default().to_string_lossy()).small().color(pal().muted));
            }
        }

        if running {
            ui.add_space(8.0);
            let pkgs = self.packages.get(&c.name).cloned().unwrap_or_default();
            ui.label(RichText::new(format!("Installed apps ({})", pkgs.len())).strong().family(bold()));
            if pkgs.is_empty() {
                ui.label(RichText::new("No user apps installed yet.").small().color(pal().muted));
            }
            for p in pkgs {
                egui::Frame::new().fill(pal().card_bg).corner_radius(6).inner_margin(egui::Margin::same(8)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new(&p).monospace().small());
                    ui.horizontal(|ui| {
                        if ui.small_button("Launch").clicked() {
                            let p2 = p.clone();
                            self.adb_job(move |s| adb::launch(&s, &p2));
                        }
                        if ui
                            .small_button("Pull APK")
                            .on_hover_text("Copy the APK to Documents/AfricaHackOn/apks for static analysis (jadx, apktool, MobSF)")
                            .clicked()
                        {
                            let p2 = p.clone();
                            self.adb_job(move |s| adb::pull_apk(&s, &p2));
                        }
                        if ui.small_button(RichText::new("Uninstall").color(pal().err)).clicked() {
                            let (p2, name, serial) = (p.clone(), c.name.clone(), c.adb_serial());
                            let send = self.sender();
                            std::thread::spawn(move || {
                                send(Msg::Log(adb::uninstall(&serial, &p2).unwrap_or_else(|e| format!("error: {e}"))));
                                send(Msg::Packages(name, adb::list_packages(&serial)));
                            });
                        }
                    });
                });
            }
        }
    }

    fn proxy_tool(&mut self, ui: &mut egui::Ui, c: &qemu::Config) {
        ui.label(RichText::new("1. Send traffic to your proxy").strong().family(bold()));
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.proxy).desired_width(150.0));
            if ui.button("Apply").clicked() {
                let p = self.proxy.clone();
                self.adb_job(move |s| adb::shell(&s, &format!("settings put global http_proxy {p}")).map(|_| format!("proxy set to {p}")));
            }
            if ui.button("Clear").clicked() {
                self.adb_job(|s| adb::shell(&s, "settings put global http_proxy :0").map(|_| "proxy cleared".into()));
            }
        });
        ui.label(RichText::new("10.0.2.2 is your computer as seen from Android. In Burp, listen on 127.0.0.1:8080.").small().color(pal().muted));
        ui.add_space(10.0);

        ui.label(RichText::new("2. Trust the proxy's CA certificate").strong().family(bold()));
        egui::ComboBox::from_id_salt("ca_src").selected_text(self.ca_source.clone()).width(200.0).show_ui(ui, |ui| {
            for o in ["Burp Suite", "mitmproxy", "Certificate file"] {
                ui.selectable_value(&mut self.ca_source, o.to_string(), o);
            }
        });
        match self.ca_source.as_str() {
            "Burp Suite" => {
                ui.add(egui::DragValue::new(&mut self.burp_port).prefix("Burp listener port ").range(1..=65535));
                ui.label(RichText::new("Burp must be running; the certificate is fetched from it.").small().color(pal().muted));
            }
            "Certificate file" => {
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.ca_file).hint_text(".pem / .crt / .der").desired_width(170.0));
                    if ui.button("Browse").clicked() {
                        self.browser = Some(Browser::new(Purpose::CaFile, self.last_dir.clone()));
                    }
                });
            }
            _ => {
                ui.label(RichText::new("Uses ~/.mitmproxy/mitmproxy-ca-cert.pem").small().color(pal().muted));
            }
        }
        ui.checkbox(&mut self.ca_every_boot, "Re-install automatically at every boot");
        if primary_button(ui, "Install as system CA").clicked() {
            let (src, file, port, keep, name) = (self.ca_source.clone(), self.ca_file.clone(), self.burp_port, self.ca_every_boot, c.name.clone());
            self.adb_job(move |s| {
                let raw = match src.as_str() {
                    "Burp Suite" => adb::fetch_burp_ca(port)?,
                    "mitmproxy" => std::fs::read(platform::home_dir().join(".mitmproxy").join("mitmproxy-ca-cert.pem"))
                        .map_err(|e| format!("mitmproxy CA: {e}"))?,
                    _ => std::fs::read(&file).map_err(|e| format!("{file}: {e}"))?,
                };
                let der = adb::cert_der(&raw)?;
                let msg = adb::install_system_ca_bytes(&s, &der)?;
                if keep {
                    std::fs::write(qemu::ca_path(&name), &der).map_err(|e| e.to_string())?;
                } else {
                    let _ = std::fs::remove_file(qemu::ca_path(&name));
                }
                Ok(msg)
            });
        }
        if qemu::ca_path(&c.name).exists() {
            ui.horizontal(|ui| {
                badge(ui, "CA re-installed at boot", pal().ok);
                if ui.small_button("Forget").clicked() {
                    let _ = std::fs::remove_file(qemu::ca_path(&c.name));
                }
            });
        }
        ui.add_space(10.0);
        ui.label(RichText::new("Tip").strong().family(bold()));
        ui.label(
            RichText::new("Apps with certificate pinning still refuse the proxy. Use Frida/objection over adb (127.0.0.1:{port}) to bypass pinning while learning.".replace("{port}", &c.adb_port.to_string()))
                .small()
                .color(pal().muted),
        );
    }

    fn battery_tool(&mut self, ui: &mut egui::Ui) {
        ui.add(egui::Slider::new(&mut self.battery_level, 0..=100).text("Level %"));
        egui::ComboBox::from_label("Power source").selected_text(self.charger.clone()).show_ui(ui, |ui| {
            for o in ["AC", "USB", "Wireless", "Battery"] {
                ui.selectable_value(&mut self.charger, o.to_string(), o);
            }
        });
        ui.horizontal(|ui| {
            if primary_button(ui, "Apply").clicked() {
                let (lvl, ch) = (self.battery_level, self.charger.clone());
                self.adb_job(move |s| {
                    let (ac, usb, wl, st) = match ch.as_str() {
                        "AC" => (1, 0, 0, 2),
                        "USB" => (0, 1, 0, 2),
                        "Wireless" => (0, 0, 1, 2),
                        _ => (0, 0, 0, 3),
                    };
                    adb::shell(
                        &s,
                        &format!("dumpsys battery set level {lvl}; dumpsys battery set ac {ac}; dumpsys battery set usb {usb}; dumpsys battery set wireless {wl}; dumpsys battery set status {st}; true"),
                    )
                    .map(|_| format!("battery: {lvl}% ({ch})"))
                });
            }
            if ui.button("Reset").clicked() {
                self.adb_job(|s| adb::shell(&s, "dumpsys battery reset").map(|_| "battery reset".into()));
            }
        });
    }

    fn network_tool(&mut self, ui: &mut egui::Ui, c: &qemu::Config) {
        ui.label("Unplug the virtual network to test how an app behaves offline.");
        ui.horizontal(|ui| {
            for (label, up) in [("Connected", true), ("Offline", false)] {
                if ui.button(label).clicked() {
                    let n = c.name.clone();
                    self.job(move || {
                        qemu::Qmp::connect(&n)?.exec_args("set_link", &format!("{{\"name\":\"net0\",\"up\":{up}}}"))?;
                        Ok(format!("network {}", if up { "connected" } else { "offline (adb reconnects when you go back online)" }))
                    });
                }
            }
        });
        ui.add_space(8.0);
        ui.label(RichText::new("Airplane mode flag").strong().family(bold()));
        ui.label(RichText::new("What apps see. The virtual Ethernet stays up - use Offline above to really cut the network.").small().color(pal().muted));
        ui.horizontal(|ui| {
            for (label, on) in [("On", 1), ("Off", 0)] {
                if ui.button(label).clicked() {
                    self.adb_job(move |s| {
                        adb::root_shell(
                            &s,
                            &format!(
                                "settings put global airplane_mode_on {on}; am broadcast -a android.intent.action.AIRPLANE_MODE --ez state {}",
                                on == 1
                            ),
                        )
                        .map(|_| format!("airplane mode {}", if on == 1 { "on" } else { "off" }))
                    });
                }
            }
        });
    }

    fn identity_tool(&mut self, ui: &mut egui::Ui) {
        ui.label("Android ID");
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.android_id).desired_width(170.0).font(egui::TextStyle::Monospace));
            if ui.button("Random").clicked() {
                self.android_id = platform::rand_hex(16);
            }
        });
        if primary_button(ui, "Apply Android ID").clicked() {
            let id = self.android_id.clone();
            self.adb_job(move |s| adb::shell(&s, &format!("settings put secure android_id {id}")).map(|_| format!("android_id = {id}")));
        }
        ui.label(RichText::new("Useful for testing device-binding and licensing checks.").small().color(pal().muted));
    }

    fn info_tool(&mut self, ui: &mut egui::Ui, c: &qemu::Config, running: bool) {
        egui::Grid::new("info").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
            let row = |ui: &mut egui::Ui, k: &str, v: String| {
                ui.label(RichText::new(k).color(pal().muted));
                ui.label(RichText::new(v).monospace());
                ui.end_row();
            };
            if let Some(i) = c.catalog_image() {
                row(ui, "Android", format!("{} (API {})", i.title, i.api));
                row(ui, "Build", i.build.to_string());
            }
            row(ui, "Device", c.model.clone());
            if let Some((w, h, d)) = c.guest_mode() {
                row(ui, "Screen", format!("{w}×{h} @ {d} dpi"));
            }
            row(ui, "RAM / vCPU", format!("{} MB / {}", c.memory_mb, c.cpus));
            row(ui, "ADB", format!("127.0.0.1:{}", c.adb_port));
            row(ui, "Root shell", format!("127.0.0.1:{}", c.console_port()));
            row(ui, "VNC", format!("127.0.0.1:{}", c.vnc_port()));
            if let Ok(m) = std::fs::metadata(qemu::disk_path(&c.name)) {
                row(ui, "Disk on host", format!("{} MB", m.len() >> 20));
            }
        });
        if ui.small_button("Copy adb connect command").clicked() {
            ui.ctx().copy_text(format!("adb connect 127.0.0.1:{}", c.adb_port));
        }
        ui.add_space(8.0);
        ui.label(RichText::new("Graphics").strong().family(bold()));
        ui.add_enabled_ui(!running, |ui| {
            ui.horizontal(|ui| {
                let mut gpu = c.gpu();
                let before = gpu;
                ui.selectable_value(&mut gpu, false, "Software");
                ui.add_enabled_ui(cfg!(unix), |ui| {
                    ui.selectable_value(&mut gpu, true, "GPU (virgl)");
                });
                if gpu != before {
                    if let Ok(mut cfg) = qemu::load_config(&c.name) {
                        cfg.graphics = if gpu { "gpu".into() } else { "software".into() };
                        let _ = qemu::save_config(&cfg);
                        self.refresh();
                    }
                }
            });
        });
        if running {
            ui.label(RichText::new("Stop the device to change graphics.").small().color(pal().muted));
        }
        if running {
            ui.add_space(8.0);
            ui.label(RichText::new("Disk activity").strong().family(bold()));
            if let Some((r, w)) = qemu::io_counters(&c.name) {
                let now = Instant::now();
                match self.io_last {
                    Some((t, r0, w0)) if now.duration_since(t).as_secs_f64() >= 1.0 => {
                        let dt = now.duration_since(t).as_secs_f64();
                        self.io_rate = (r.saturating_sub(r0) as f64 / dt / 1024.0, w.saturating_sub(w0) as f64 / dt / 1024.0);
                        self.io_last = Some((now, r, w));
                    }
                    None => self.io_last = Some((now, r, w)),
                    _ => {}
                }
            }
            ui.label(format!("read {:.0} KB/s · write {:.0} KB/s", self.io_rate.0, self.io_rate.1));
            self.ctx.request_repaint_after(std::time::Duration::from_secs(1));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.remote_control, true, "Control");
                ui.selectable_value(&mut self.remote_control, false, "View only");
            });
        }
    }
}
