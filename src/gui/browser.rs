//! Built-in file chooser (no GTK/portal dependency, same on Linux and Windows).

use super::{App, Page};
use crate::platform;
use super::widgets::pal;
use eframe::egui::{self, RichText};
use std::path::{Path, PathBuf};

#[derive(Clone)]
pub enum Purpose {
    InstallApk(String),
    WizardApk,
    CaFile,
    BaseImage,
    ImportImage,
}

pub struct Browser {
    dir: PathBuf,
    path_text: String,
    purpose: Purpose,
    exts: &'static [&'static str],
    entries: Vec<(String, bool)>, // (name, is_dir)
}

impl Browser {
    pub fn new(purpose: Purpose, start: PathBuf) -> Self {
        let exts: &'static [&'static str] = match purpose {
            Purpose::InstallApk(_) | Purpose::WizardApk => &[".apk"],
            Purpose::CaFile => &[".pem", ".crt", ".cer", ".der"],
            Purpose::BaseImage => &[".img", ".qcow2", ".raw"],
            Purpose::ImportImage => &[".iso"],
        };
        let mut b = Browser { dir: start, path_text: String::new(), purpose, exts, entries: vec![] };
        b.load();
        b
    }

    fn load(&mut self) {
        self.path_text = self.dir.to_string_lossy().into_owned();
        let mut v: Vec<(String, bool)> = std::fs::read_dir(&self.dir)
            .map(|rd| {
                rd.flatten()
                    .filter_map(|e| {
                        let n = e.file_name().to_string_lossy().into_owned();
                        if n.starts_with('.') {
                            return None;
                        }
                        let is_dir = e.path().is_dir();
                        let lower = n.to_lowercase();
                        (is_dir || self.exts.iter().any(|x| lower.ends_with(x))).then_some((n, is_dir))
                    })
                    .collect()
            })
            .unwrap_or_default();
        v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.to_lowercase().cmp(&b.0.to_lowercase())));
        self.entries = v;
    }
}

impl App {
    pub(super) fn file_browser(&mut self, ctx: &egui::Context) {
        let Some(b) = &mut self.browser else { return };
        let mut open = true;
        let mut chosen: Option<PathBuf> = None;
        let mut nav: Option<PathBuf> = None;
        let title = match b.purpose {
            Purpose::InstallApk(_) | Purpose::WizardApk => "Choose APK files",
            Purpose::CaFile => "Choose a CA certificate",
            Purpose::BaseImage => "Choose a disk image",
            Purpose::ImportImage => "Choose an Android .iso to import",
        };
        egui::Window::new(title).open(&mut open).default_size([560.0, 480.0]).collapsible(false).show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui.button("⬆ Up").clicked() {
                    nav = b.dir.parent().map(Path::to_path_buf);
                }
                if ui.button("Home").clicked() {
                    nav = Some(platform::home_dir());
                }
                for d in ["Downloads", "Desktop", "Documents"] {
                    let p = platform::home_dir().join(d);
                    if p.is_dir() && ui.button(d).clicked() {
                        nav = Some(p);
                    }
                }
                #[cfg(windows)]
                for d in b'C'..=b'H' {
                    let root = format!("{}:\\", d as char);
                    if Path::new(&root).exists() && ui.small_button(&root).clicked() {
                        nav = Some(PathBuf::from(root));
                    }
                }
            });
            let r = ui.add(egui::TextEdit::singleline(&mut b.path_text).desired_width(f32::INFINITY));
            if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                let p = PathBuf::from(&b.path_text);
                if p.is_dir() {
                    nav = Some(p);
                } else if p.is_file() {
                    chosen = Some(p);
                }
            }
            ui.separator();
            egui::ScrollArea::vertical().max_height(340.0).auto_shrink([false, false]).show(ui, |ui| {
                if b.entries.is_empty() {
                    ui.label(RichText::new("No matching files here.").weak());
                }
                for (name, is_dir) in &b.entries {
                    let label = if *is_dir { format!("📁  {name}") } else { format!("📄  {name}") };
                    let resp = ui.selectable_label(false, RichText::new(label).color(if *is_dir { pal().link } else { pal().text }));
                    if resp.clicked() {
                        let p = b.dir.join(name);
                        if *is_dir {
                            nav = Some(p);
                        } else {
                            chosen = Some(p);
                        }
                    }
                }
            });
            ui.label(RichText::new("Tip: you can also drag & drop files onto the window.").small().weak());
        });
        if let Some(d) = nav {
            b.dir = d;
            b.load();
        }
        if !open {
            self.browser = None;
            return;
        }
        let Some(p) = chosen else { return };
        let purpose = b.purpose.clone();
        if let Some(d) = p.parent() {
            self.last_dir = d.to_path_buf();
        }
        // APK pickers stay open so several files can be added in a row
        let keep_open = matches!(purpose, Purpose::WizardApk);
        if !keep_open {
            self.browser = None;
        }
        match purpose {
            Purpose::InstallApk(name) => {
                self.page = Page::Device(name.clone());
                self.install_apks(&name, vec![p]);
            }
            Purpose::WizardApk => {
                if let Some(w) = &mut self.wizard {
                    if !w.apks.contains(&p) {
                        w.apks.push(p);
                    }
                }
            }
            Purpose::CaFile => self.ca_file = p.to_string_lossy().into_owned(),
            Purpose::BaseImage => {
                if let Some(w) = &mut self.wizard {
                    w.base = p.to_string_lossy().into_owned();
                }
            }
            Purpose::ImportImage => self.import_image(p),
        }
    }
}
