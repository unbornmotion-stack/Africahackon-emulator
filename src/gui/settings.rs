//! "Settings & help" page: acceleration status, folders, tools, updates, about.

use super::widgets::*;
use super::{App, Msg};
use crate::{adb, platform, qemu};
use eframe::egui::{self, RichText};

/// GitHub "owner/repo" that publishes releases (from Cargo.toml `repository`).
pub fn github_repo() -> Option<&'static str> {
    let r = env!("CARGO_PKG_REPOSITORY");
    r.strip_prefix("https://github.com/").map(|s| s.trim_end_matches('/')).filter(|s| s.contains('/'))
}

/// Latest release on GitHub newer than this build: Some((tag, page url)).
fn check_update() -> Result<Option<(String, String)>, String> {
    let repo = github_repo().ok_or("no GitHub repository configured in this build")?;
    let out = platform::cmd("curl")
        .args(["-fsSL", "--max-time", "15", "-H", "Accept: application/vnd.github+json", "-A", "AfricaHackOn-updater"])
        .arg(format!("https://api.github.com/repos/{repo}/releases/latest"))
        .output()
        .map_err(|e| format!("run curl: {e}"))?;
    if !out.status.success() {
        return Err(format!("could not reach GitHub: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).map_err(|e| e.to_string())?;
    let tag = v["tag_name"].as_str().unwrap_or_default().to_string();
    let url = v["html_url"].as_str().unwrap_or_default().to_string();
    Ok(newer(&tag, env!("CARGO_PKG_VERSION")).then_some((tag, url)))
}

fn newer(tag: &str, current: &str) -> bool {
    let parse = |s: &str| -> Vec<u32> { s.trim_start_matches('v').split('.').map(|p| p.parse().unwrap_or(0)).collect() };
    parse(tag) > parse(current)
}

impl App {
    pub(super) fn settings_page(&mut self, ui: &mut egui::Ui) {
        if self.tools_info.is_none() {
            self.tools_info = Some(String::from("checking..."));
            let send = self.sender();
            std::thread::spawn(move || {
                let ver = |bin: &str, arg: &str| {
                    platform::cmd(bin)
                        .arg(arg)
                        .output()
                        .ok()
                        .and_then(|o| String::from_utf8_lossy(&o.stdout).lines().next().map(|l| l.trim().to_string()))
                        .unwrap_or_else(|| "not found".into())
                };
                let q = platform::qemu_bin();
                let a = adb::adb_bin();
                send(Msg::Tools(format!("QEMU: {}\n  {}\nadb: {}\n  {}", ver(&q, "--version"), q, ver(&a, "version"), a)));
            });
        }
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            egui::Frame::new().inner_margin(egui::Margin::symmetric(24, 18)).show(ui, |ui| {
                page_header(ui, "Settings & help", "");

                section(ui, "This computer", |ui| {
                    let h = self.host.clone();
                    ui.label(format!("{} cores · {} RAM ({} free)", h.cores, fmt_mb(h.total_mb), fmt_mb(h.avail_mb)));
                    ui.horizontal(|ui| {
                        status_dot(ui, if h.accel_ok { OK } else { WARN });
                        ui.label(format!("Acceleration: {}", h.accel));
                    });
                    if !h.accel_ok {
                        ui.label(RichText::new("Android will be very slow without acceleration. To fix it:").color(WARN));
                        if cfg!(windows) {
                            ui.label("Turn on \"Windows Hypervisor Platform\" in Windows Features (or re-run the installer) and restart.");
                        } else if let Some(vm) = platform::virtual_machine() {
                            ui.label(format!("AfricaHackOn is running inside {vm} without nested virtualization, so Android is emulated in software (5-20x slower)."));
                            for (n, step) in platform::nested_virt_steps(vm).iter().enumerate() {
                                ui.label(format!("{}. {step}", n + 1));
                            }
                            ui.label(
                                RichText::new("Until then: use Android 7.1 (the lightest), run one device at a time and give the VM 4+ CPU cores. The first boot can take 5-10 minutes.")
                                    .small()
                                    .color(MUTED),
                            );
                        } else {
                            ui.label("1. Enable VT-x / AMD-V (SVM) in your BIOS/UEFI.");
                            ui.label("2. Run in a terminal:");
                            ui.code("sudo usermod -aG kvm $USER");
                            ui.label("3. Log out and back in.");
                        }
                    }
                    if cfg!(windows) {
                        ui.label(RichText::new("Inside VirtualBox/VMware, Windows cannot use WHPX unless nested virtualization is enabled; AfricaHackOn then falls back to slower software emulation.").small().color(MUTED));
                    }
                });

                section(ui, "Folders", |ui| {
                    let rows = [
                        ("Devices & images", qemu::data_root()),
                        ("Screenshots", platform::output_dir("Pictures")),
                        ("Recordings", platform::output_dir("Videos")),
                        ("Pulled APKs", platform::output_dir("Documents").join("apks")),
                    ];
                    egui::Grid::new("folders").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                        for (k, p) in rows {
                            ui.label(RichText::new(k).color(MUTED));
                            if ui.link(p.to_string_lossy()).clicked() {
                                let _ = std::fs::create_dir_all(&p);
                                platform::open(&p.to_string_lossy());
                            }
                            ui.end_row();
                        }
                    });
                });

                section(ui, "Engine", |ui| {
                    ui.label(RichText::new(self.tools_info.clone().unwrap_or_default()).monospace().small());
                    ui.label(RichText::new("Override with the QEMU_BIN, QEMU_IMG and ADB environment variables.").small().color(MUTED));
                });

                section(ui, "Updates", |ui| {
                    ui.label(format!("You have AfricaHackOn {}", env!("CARGO_PKG_VERSION")));
                    match github_repo() {
                        None => {
                            ui.label(RichText::new("This build has no update source configured.").small().color(MUTED));
                        }
                        Some(repo) => {
                            ui.horizontal(|ui| {
                                if ui.add_enabled(!self.checking_update, egui::Button::new("Check for updates")).clicked() {
                                    self.checking_update = true;
                                    let send = self.sender();
                                    std::thread::spawn(move || send(Msg::Update(check_update())));
                                }
                                if self.checking_update {
                                    ui.spinner();
                                }
                                if ui.link(format!("github.com/{repo}")).clicked() {
                                    platform::open(&format!("https://github.com/{repo}"));
                                }
                            });
                            match &self.update {
                                Some(Ok(Some((tag, url)))) => {
                                    ui.horizontal(|ui| {
                                        badge(ui, &format!("{tag} available"), OK);
                                        if primary_button(ui, "Open download page").clicked() {
                                            platform::open(url);
                                        }
                                    });
                                }
                                Some(Ok(None)) => {
                                    ui.label(RichText::new("You are up to date.").color(OK));
                                }
                                Some(Err(e)) => {
                                    ui.label(RichText::new(e).small().color(ERR));
                                }
                                None => {}
                            }
                        }
                    }
                });

                section(ui, "Quick help", |ui| {
                    for (q, a) in [
                        ("Install an app", "Open a device, then drag & drop the .apk onto its screen (or use the 📦 button)."),
                        ("Intercept HTTPS", "Start Burp on 127.0.0.1:8080, open the 🔒 Proxy & CA tool, Apply proxy 10.0.2.2:8080, then Install as system CA."),
                        ("Use adb / Frida / objection", "adb connect 127.0.0.1:<ADB port> (shown in Device info). The device is rooted: adb shell su."),
                        ("Static analysis", "Apps tool > Pull APK copies the installed APK to Documents/AfricaHackOn/apks for jadx, apktool or MobSF."),
                        ("App says 'not installed' / INSTALL_FAILED_NO_MATCHING_ABIS", "The APK is ARM-only. Enable ARM apps (Apps tool) on Android 7.1-9."),
                        ("Laptop is slow", "Use the Light or Standard tier, the Learner Phone profile and Android 7.1-9. Close the browser while testing."),
                    ] {
                        ui.label(RichText::new(q).strong());
                        ui.label(RichText::new(a).small().color(MUTED));
                        ui.add_space(4.0);
                    }
                });

                section(ui, "About", |ui| {
                    ui.label(format!("AfricaHackOn {} - a lightweight Android emulator for mobile security learning.", env!("CARGO_PKG_VERSION")));
                    ui.label(RichText::new("Free software (GPL-3.0-or-later). Built with QEMU, Android-x86, BlissOS, adb and egui.").small().color(MUTED));
                    ui.label(RichText::new("Only test apps and systems you are allowed to test.").small().color(WARN));
                });
            });
        });
    }
}

fn section(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new().fill(CARD_BG).corner_radius(10).inner_margin(egui::Margin::same(14)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new(title).size(16.0).strong());
        ui.add_space(4.0);
        add(ui);
    });
    ui.add_space(10.0);
}

#[cfg(test)]
mod tests {
    #[test]
    fn version_compare() {
        assert!(super::newer("v1.1.0", "1.0.0"));
        assert!(super::newer("1.0.10", "1.0.9"));
        assert!(!super::newer("v1.0.0", "1.0.0"));
        assert!(!super::newer("v0.9", "1.0.0"));
    }
}
