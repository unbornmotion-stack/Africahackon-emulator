//! AfricaHackOn desktop UI (egui/eframe), Linux (KVM) and Windows (WHPX).
//!
//! Layout (Genymotion-style):
//!   top    tab bar: Devices, Android images, Settings + running devices
//!   centre the selected page (device list, device screen, images, settings)
//!   bottom status bar with the last log line (click to show the full log)
//!
//! All slow work (QEMU, adb, downloads, process checks) runs on background
//! threads and reports back through `Msg`, so the UI never blocks.

mod appearance;
mod browser;
mod devices;
mod images;
mod player;
mod settings;
mod setup;
mod widgets;
mod wizard;

use crate::{adb, platform, qemu, vnc};
use eframe::egui::{self, RichText};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Child;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};
use widgets::*;

pub(crate) enum Msg {
    Log(String),
    State(Vec<qemu::Config>, HashMap<String, bool>, HostInfo),
    Download(String, u64, u64),
    DownloadEnd(String),
    Snapshots(String, Result<Vec<qemu::Snapshot>, String>),
    Packages(String, Result<Vec<String>, String>),
    Arm(String, bool),
    Busy(String, bool),
    Tools(String),
    Update(Result<Option<(String, String)>, String>),
    /// A device was started from the UI: show its screen.
    Open(String),
    /// Setup check results.
    Checks(Vec<crate::doctor::Check>),
}

#[derive(Clone, Default)]
pub(crate) struct HostInfo {
    pub total_mb: u64,
    pub avail_mb: u64,
    pub cores: u32,
    pub accel: String,
    pub accel_ok: bool,
}

#[derive(Clone, PartialEq)]
enum Page {
    Devices,
    Device(String),
    Images,
    Settings,
}

#[derive(Clone, Copy, PartialEq)]
enum Tool {
    Apps,
    Proxy,
    Battery,
    Network,
    Identity,
    Info,
}

struct SnapWin {
    name: String,
    list: Result<Vec<qemu::Snapshot>, String>,
    new_tag: String,
}

pub struct App {
    page: Page,
    instances: Vec<qemu::Config>,
    running: HashMap<String, bool>,
    host: HostInfo,
    tools_info: Option<String>,
    checks: Option<Vec<crate::doctor::Check>>,
    appearance: appearance::Appearance,
    applied_style: Option<(bool, f32)>,
    checking_setup: bool,
    setup_hidden: bool,
    log: Vec<String>,
    show_log: bool,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    ctx: egui::Context,
    refresh_tx: Sender<()>,

    wizard: Option<wizard::Wizard>,
    snap_win: Option<SnapWin>,
    confirm: Option<(String, String, String)>, // kind, name, tag
    browser: Option<browser::Browser>,
    last_dir: PathBuf,
    search: String,

    downloads: HashMap<String, (u64, u64)>,
    /// per download: (last sample time, bytes at that time, smoothed bytes/s)
    dl_rate: HashMap<String, (std::time::Instant, u64, f64)>,
    busy: HashSet<String>,
    /// Devices being shut down (cleared once they are no longer running).
    stopping: std::collections::HashSet<String>,
    /// devices being created in the background (download + create + boot)
    pending: HashMap<String, String>,

    vnc: Option<vnc::VncClient>,
    tex: Option<egui::TextureHandle>,
    tex_size: [usize; 2],
    tex_gen: u64,
    remote_control: bool,
    buttons: u8,
    rotation: u8,
    recording: Option<(String, Child)>,
    logo: Option<egui::TextureHandle>,

    packages: HashMap<String, Vec<String>>,
    arm: HashMap<String, bool>,
    tool: Option<Tool>,

    battery_level: u32,
    charger: String,
    android_id: String,
    proxy: String,
    ca_source: String,
    ca_file: String,
    ca_every_boot: bool,
    burp_port: u16,
    io_last: Option<(Instant, u64, u64)>,
    io_rate: (f64, f64),

    update: Option<Result<Option<(String, String)>, String>>,
    checking_update: bool,
}

pub fn run() -> Result<(), String> {
    let mut vp = egui::ViewportBuilder::default()
        .with_title("AfricaHackOn")
        .with_app_id("africahackon")
        .with_inner_size([1280.0, 840.0])
        .with_min_inner_size([960.0, 600.0])
        .with_drag_and_drop(true);
    if let Some(icon) = decode_png(include_bytes!("../../assets/icon.png")) {
        vp = vp.with_icon(egui::IconData { rgba: icon.2, width: icon.0 as u32, height: icon.1 as u32 });
    }
    let opts = eframe::NativeOptions { viewport: vp, ..Default::default() };
    eframe::run_native("AfricaHackOn", opts, Box::new(|cc| Ok(Box::new(App::new(cc))))).map_err(|e| e.to_string())
}

/// Background thread: instance list, running state and host stats every 2 s
/// (or right away when poked through `refresh_tx`).
fn spawn_refresher(tx: Sender<Msg>, ctx: egui::Context) -> Sender<()> {
    let (poke_tx, poke_rx) = mpsc::channel::<()>();
    std::thread::spawn(move || loop {
        let list = qemu::list_instances();
        let running = list.iter().map(|c| (c.name.clone(), qemu::is_running(&c.name))).collect();
        let (total_mb, avail_mb) = platform::host_mem_mb().unwrap_or((0, 0));
        let (accel, accel_ok) = platform::accel_label();
        let host = HostInfo { total_mb, avail_mb, cores: platform::cpu_cores(), accel: accel.into(), accel_ok };
        if tx.send(Msg::State(list, running, host)).is_err() {
            return;
        }
        ctx.request_repaint();
        match poke_rx.recv_timeout(Duration::from_secs(2)) {
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
            _ => while poke_rx.try_recv().is_ok() {},
        }
    });
    poke_tx
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let ctx = cc.egui_ctx.clone();
        install_fonts(&ctx);
        let logo = decode_png(include_bytes!("../../assets/icon.png"))
            .map(|(w, h, rgba)| ctx.load_texture("ah-logo", egui::ColorImage::from_rgba_unmultiplied([w, h], &rgba), Default::default()));
        let (tx, rx) = mpsc::channel();
        let refresh_tx = spawn_refresher(tx.clone(), ctx.clone());
        let downloads = platform::home_dir().join("Downloads");
        let mut app = App {
            page: Page::Devices,
            instances: vec![],
            running: HashMap::new(),
            host: HostInfo::default(),
            tools_info: None,
            checks: None,
            appearance: appearance::load(),
            applied_style: None,
            checking_setup: false,
            setup_hidden: false,
            log: vec![],
            show_log: false,
            tx,
            rx,
            ctx,
            refresh_tx,
            wizard: None,
            snap_win: None,
            confirm: None,
            browser: None,
            last_dir: if downloads.is_dir() { downloads } else { platform::home_dir() },
            search: String::new(),
            downloads: HashMap::new(),
            dl_rate: HashMap::new(),
            busy: HashSet::new(),
            stopping: Default::default(),
            pending: HashMap::new(),
            vnc: None,
            tex: None,
            tex_size: [0, 0],
            tex_gen: 0,
            remote_control: true,
            buttons: 0,
            rotation: 0,
            recording: None,
            logo,
            packages: HashMap::new(),
            arm: HashMap::new(),
            tool: Some(Tool::Apps),
            battery_level: 100,
            charger: "AC".into(),
            android_id: platform::rand_hex(16),
            proxy: "10.0.2.2:8080".into(),
            ca_source: "Burp Suite".into(),
            ca_file: String::new(),
            ca_every_boot: true,
            burp_port: 8080,
            io_last: None,
            io_rate: (0.0, 0.0),
            update: None,
            checking_update: false,
        };
        let (acc, good) = platform::accel_label();
        if !good {
            match platform::virtual_machine() {
                Some(vm) => app.log(format!(
                    "warning: running inside {vm} without nested virtualization, so Android will be slow (first boot 5-10 min). Settings & help shows how to turn it on."
                )),
                None => app.log(format!("warning: acceleration = {acc}. See Settings for how to fix it.")),
            }
        }
        app.log(format!("AfricaHackOn {} ready", env!("CARGO_PKG_VERSION")));
        app.run_setup_check();
        app
    }

    fn log(&mut self, s: String) {
        for l in s.lines() {
            self.log.push(l.to_string());
        }
        let n = self.log.len();
        if n > 500 {
            self.log.drain(..n - 500);
        }
    }

    fn refresh(&self) {
        let _ = self.refresh_tx.send(());
    }

    fn cfg(&self, name: &str) -> Option<qemu::Config> {
        self.instances.iter().find(|c| c.name == name).cloned()
    }

    fn is_running(&self, name: &str) -> bool {
        *self.running.get(name).unwrap_or(&false)
    }

    /// Device whose screen is open (if it is running).
    fn current_running(&self) -> Option<qemu::Config> {
        match &self.page {
            Page::Device(n) if self.is_running(n) => self.cfg(n),
            _ => None,
        }
    }

    fn sender(&self) -> impl Fn(Msg) + Send + Clone + 'static {
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        move |m| {
            let _ = tx.send(m);
            ctx.request_repaint();
        }
    }

    /// Run `f` on a worker thread, log its result, then refresh the device list.
    fn job(&self, f: impl FnOnce() -> Result<String, String> + Send + 'static) {
        let send = self.sender();
        let poke = self.refresh_tx.clone();
        std::thread::spawn(move || {
            send(Msg::Log(f().unwrap_or_else(|e| format!("error: {e}"))));
            let _ = poke.send(());
        });
    }

    /// Like `job`, with the adb serial of the device on screen.
    fn adb_job(&self, f: impl FnOnce(String) -> Result<String, String> + Send + 'static) {
        if let Some(c) = self.current_running() {
            let serial = c.adb_serial();
            self.job(move || f(serial));
        }
    }

    fn poll(&mut self) {
        while let Ok(m) = self.rx.try_recv() {
            match m {
                Msg::Log(s) => self.log(s),
                Msg::State(list, running, host) => {
                    self.instances = list;
                    self.running = running;
                    self.host = host;
                    self.pending.retain(|n, _| !self.instances.iter().any(|c| &c.name == n) || self.busy.contains(n));
                }
                Msg::Download(id, a, b) => {
                    let now = std::time::Instant::now();
                    let r = self.dl_rate.entry(id.clone()).or_insert((now, a, 0.0));
                    let dt = now.duration_since(r.0).as_secs_f64();
                    if dt >= 1.0 {
                        let inst = a.saturating_sub(r.1) as f64 / dt;
                        r.2 = if r.2 == 0.0 { inst } else { r.2 * 0.7 + inst * 0.3 };
                        *r = (now, a, r.2);
                    }
                    self.downloads.insert(id, (a, b));
                }
                Msg::DownloadEnd(id) => {
                    self.downloads.remove(&id);
                    self.dl_rate.remove(&id);
                }
                Msg::Snapshots(n, l) => {
                    if let Some(w) = self.snap_win.as_mut().filter(|w| w.name == n) {
                        w.list = l;
                    }
                }
                Msg::Packages(n, r) => match r {
                    Ok(v) => {
                        self.packages.insert(n, v);
                    }
                    Err(e) => self.log(format!("error: {e}")),
                },
                Msg::Arm(n, on) => {
                    self.arm.insert(n, on);
                }
                Msg::Busy(n, on) => {
                    if on {
                        self.busy.insert(n);
                    } else {
                        self.busy.remove(&n);
                        self.pending.remove(&n);
                    }
                }
                Msg::Tools(s) => self.tools_info = Some(s),
                Msg::Checks(c) => {
                    for f in c.iter().filter(|c| c.level == crate::doctor::Level::Fail) {
                        self.log(format!("setup: {} - {}", f.title, f.status));
                    }
                    self.checks = Some(c);
                    self.checking_setup = false;
                }
                Msg::Update(r) => {
                    self.checking_update = false;
                    self.update = Some(r);
                }
                Msg::Open(n) => {
                    if matches!(self.page, Page::Devices) {
                        self.page = Page::Device(n);
                    }
                }
            }
        }
        // the device on screen was deleted
        if let Page::Device(n) = &self.page {
            if !self.instances.is_empty() && !self.instances.iter().any(|c| &c.name == n) && !self.pending.contains_key(n) {
                self.page = Page::Devices;
            }
        }
    }

    // ------------------------------------------------------------ lifecycle

    /// Start a device, open its screen, then wait for boot and provision it.
    fn start_device(&mut self, cfg: qemu::Config) {
        self.page = Page::Device(cfg.name.clone());
        let send = self.sender();
        let poke = self.refresh_tx.clone();
        std::thread::spawn(move || {
            send(Msg::Log(format!("starting '{}'...", cfg.name)));
            match qemu::start(&cfg) {
                Ok(s) => send(Msg::Log(s)),
                Err(e) => {
                    send(Msg::Log(format!("error: {e}")));
                    if cfg.gpu() {
                        send(Msg::Log("tip: GPU graphics could not start on this computer - switch the device to Software graphics (open the device, Info tab).".into()));
                    }
                    return;
                }
            }
            let _ = poke.send(());
            provision(&cfg.name, &send);
            let _ = poke.send(());
        });
    }

    fn stop_device(&mut self, name: &str) {
        if let Some((serial, child)) = self.recording.take() {
            let _ = adb::finish_recording(&serial, child);
        }
        let n = name.to_string();
        if !self.stopping.insert(n.clone()) {
            return; // already stopping
        }
        self.log(format!("stopping '{n}'..."));
        self.job(move || qemu::stop(&n));
    }

    fn refresh_packages(&self, name: String, serial: String) {
        let send = self.sender();
        std::thread::spawn(move || {
            send(Msg::Arm(name.clone(), adb::arm_enabled(&serial)));
            send(Msg::Packages(name, adb::list_packages(&serial)));
        });
    }

    fn load_snapshots(&self, name: String) {
        let send = self.sender();
        std::thread::spawn(move || {
            let l = qemu::snapshots(&name);
            send(Msg::Snapshots(name, l));
        });
    }

    /// Install APKs on `name` now (running) or queue them for its next boot.
    fn install_apks(&mut self, name: &str, files: Vec<PathBuf>) {
        let apks: Vec<PathBuf> = files.into_iter().filter(|p| is_apk(p)).collect();
        if apks.is_empty() {
            self.log("error: only .apk files can be installed".into());
            return;
        }
        let Some(c) = self.cfg(name) else {
            self.log("error: create a device first".into());
            return;
        };
        if !self.is_running(name) {
            for a in apks {
                let r = qemu::queue_apk(&c.name, &a);
                self.log(r.unwrap_or_else(|e| format!("error: {e}")));
            }
            self.refresh();
            return;
        }
        let send = self.sender();
        let (name, serial) = (c.name.clone(), c.adb_serial());
        std::thread::spawn(move || {
            send(Msg::Busy(name.clone(), true));
            for a in apks {
                send(Msg::Log(format!("installing {}...", a.file_name().unwrap_or_default().to_string_lossy())));
                send(Msg::Log(adb::install_apk(&serial, &a).unwrap_or_else(|e| format!("error: {e}"))));
            }
            send(Msg::Packages(name.clone(), adb::list_packages(&serial)));
            send(Msg::Busy(name, false));
        });
    }

    // ------------------------------------------------------------ frame layout

    /// Top bar: logo, page tabs, one tab per running device, host status, "+ New device".
    fn top_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_centered(|ui| {
            if let Some(l) = &self.logo {
                ui.add(egui::Image::new((l.id(), egui::vec2(26.0, 26.0))));
            }
            // gradient brand strip along the bottom edge of the bar
            let bar = ui.clip_rect();
            gradient_h(
                ui.painter(),
                egui::Rect::from_min_max(egui::pos2(bar.left(), bar.bottom() - 3.0), bar.right_bottom()),
                pal().accent,
                pal().accent2,
            );
            ui.add_space(2.0);
            ui.label(RichText::new("Africa").family(bold()).size(fs(17.0)).color(pal().text));
            ui.add_space(-ui.spacing().item_spacing.x);
            ui.label(RichText::new("HackOn").family(bold()).size(fs(17.0)).color(pal().accent));
            ui.add_space(18.0);

            let n_dev = self.instances.len();
            if top_tab(ui, matches!(self.page, Page::Devices), "Devices", Some(n_dev)).clicked() {
                self.page = Page::Devices;
            }
            let n_img = crate::catalog::IMAGES.iter().filter(|i| qemu::image_ready(i)).count();
            if top_tab(ui, self.page == Page::Images, "Android images", Some(n_img)).clicked() {
                self.page = Page::Images;
            }
            if top_tab(ui, self.page == Page::Settings, "Settings & help", None).clicked() {
                self.page = Page::Settings;
            }

            // running devices, like browser tabs
            let running: Vec<String> = self.instances.iter().filter(|c| self.is_running(&c.name)).map(|c| c.name.clone()).collect();
            if !running.is_empty() {
                ui.add_space(6.0);
                ui.separator();
                for n in running {
                    let sel = self.page == Page::Device(n.clone());
                    if device_tab(ui, sel, &n).on_hover_text("Open this device").clicked() {
                        self.page = Page::Device(n);
                    }
                }
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if primary_button(ui, "+ New device").clicked() {
                    self.open_wizard();
                }
                ui.add_space(4.0);
                self.theme_toggle(ui);
                ui.add_space(6.0);
                let h = &self.host;
                if h.total_mb > 0 {
                    let used = 1.0 - h.avail_mb as f32 / h.total_mb as f32;
                    ui.add(egui::ProgressBar::new(used).desired_width(70.0).desired_height(6.0).fill(if used > 0.85 { pal().warn } else { pal().accent }))
                        .on_hover_text(format!("{} of {} RAM in use", fmt_mb(h.total_mb - h.avail_mb), fmt_mb(h.total_mb)));
                    ui.label(RichText::new(format!("RAM {} free", fmt_mb(h.avail_mb))).small().color(pal().muted));
                    ui.add_space(8.0);
                }
                ui.label(RichText::new(format!("{} · {} cores", h.accel, h.cores)).small().color(pal().muted))
                    .on_hover_text("Hardware acceleration. KVM (Linux) or WHPX (Windows) makes Android run at near-native speed.");
                status_dot(ui, if h.accel_ok { pal().ok } else { pal().warn });
            });
        });
    }

    fn status_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_centered(|ui| {
            let last = self.log.last().cloned().unwrap_or_default();
            let col = if last.starts_with("error") {
                pal().err
            } else if last.starts_with("warning") {
                pal().warn
            } else {
                pal().muted
            };
            let label = if self.show_log { "Hide log" } else { "Log" };
            if ui.small_button(label).clicked() {
                self.show_log = !self.show_log;
            }
            for (id, (a, b)) in &self.downloads {
                let what = match crate::catalog::image(id) {
                    Some(i) => format!("Downloading {}", i.title),
                    None => format!("Importing {}", id.trim_start_matches("import:")),
                };
                ui.label(RichText::new(what).small());
                ui.add(egui::ProgressBar::new(*a as f32 / (*b).max(1) as f32).desired_width(260.0).text(self.dl_label(id)));
            }
            ui.label(RichText::new(last).small().color(col));
        });
    }

    fn log_panel(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Log").strong().family(bold()));
            if ui.small_button("Copy").clicked() {
                ui.ctx().copy_text(self.log.join("\n"));
            }
            if ui.small_button("Clear").clicked() {
                self.log.clear();
            }
        });
        egui::ScrollArea::vertical().stick_to_bottom(true).auto_shrink([false, false]).show(ui, |ui| {
            for l in &self.log {
                let col = if l.starts_with("error") {
                    pal().err
                } else if l.starts_with("warning") {
                    pal().warn
                } else {
                    pal().muted
                };
                ui.label(RichText::new(l).small().monospace().color(col));
            }
        });
    }

    fn windows(&mut self, ctx: &egui::Context) {
        self.wizard_window(ctx);
        self.snapshot_window(ctx);
        self.confirm_window(ctx);
        self.file_browser(ctx);
    }
}

/// After boot: re-apply the proxy CA, enable ARM translation, install queued APKs.
fn provision(name: &str, send: &(impl Fn(Msg) + Send + Clone + 'static)) {
    send(Msg::Busy(name.into(), true));
    let log = |m: String| send(Msg::Log(m));
    match crate::provision::run(name, &log) {
        Ok(true) => {
            if let Ok(cfg) = qemu::load_config(name) {
                let serial = cfg.adb_serial();
                send(Msg::Arm(name.into(), adb::arm_enabled(&serial)));
                send(Msg::Packages(name.into(), adb::list_packages(&serial)));
            }
        }
        Ok(false) => {}
        Err(e) => send(Msg::Log(format!("error: {e}"))),
    }
    send(Msg::Busy(name.into(), false));
}

impl App {
    /// "312 MB / 921 MB · 2.4 MB/s · 4 min left"
    pub(super) fn dl_label(&self, id: &str) -> String {
        let Some(&(a, b)) = self.downloads.get(id) else { return String::new() };
        let mut t = format!("{} / {}", fmt_bytes(a), fmt_bytes(b));
        match self.dl_rate.get(id).map(|r| r.2).filter(|r| *r > 1.0) {
            Some(r) if a < b => {
                let left = (b - a) as f64 / r;
                let eta = if left < 90.0 {
                    format!("{left:.0} s")
                } else if left < 5400.0 {
                    format!("{:.0} min", left / 60.0)
                } else {
                    format!("{:.1} h", left / 3600.0)
                };
                t += &format!(" · {}/s · {eta} left", fmt_bytes(r as u64));
            }
            _ if a >= b && b > 0 => t = "verifying...".into(),
            _ => t += " · finding fastest mirrors...",
        }
        t
    }
}

/// Log line for a download that ended without finishing.
fn download_error(title: &str, e: &str) -> String {
    match e {
        crate::fetch::STOPPED => format!("{title}: download paused. Resume it on the Android images page."),
        crate::fetch::CANCELLED => format!("{title}: download cancelled"),
        _ => format!("error: {e}"),
    }
}

fn is_apk(p: &Path) -> bool {
    p.extension().map(|e| e.eq_ignore_ascii_case("apk")).unwrap_or(false)
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.sync_appearance(&ctx);
        self.poll();
        let running: Vec<String> = self.running.iter().filter(|(_, r)| **r).map(|(n, _)| n.clone()).collect();
        self.stopping.retain(|n| running.contains(n));
        self.sync_vnc();

        // drag & drop APKs anywhere on the window
        let dropped: Vec<PathBuf> =
            ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).filter(|p| !p.as_os_str().is_empty()).collect());
        if !dropped.is_empty() {
            if let Some(w) = &mut self.wizard {
                w.apks.extend(dropped.into_iter().filter(|p| is_apk(p)));
            } else if let Page::Device(n) = self.page.clone() {
                self.install_apks(&n, dropped);
            } else {
                self.log("Open a device first, then drop APKs on its screen.".into());
            }
        }

        egui::Panel::top("topbar")
            .exact_size(52.0)
            .resizable(false)
            .frame(egui::Frame::new().fill(pal().nav_bg).inner_margin(egui::Margin::symmetric(14, 0)))
            .show(ui, |ui| self.top_bar(ui));
        egui::Panel::bottom("status")
            .exact_size(28.0)
            .resizable(false)
            .frame(egui::Frame::new().fill(pal().nav_bg).inner_margin(egui::Margin::symmetric(10, 2)))
            .show(ui, |ui| self.status_bar(ui));
        if self.show_log {
            egui::Panel::bottom("log").default_size(180.0).resizable(true).show(ui, |ui| self.log_panel(ui));
        }
        egui::CentralPanel::default().frame(egui::Frame::new().fill(pal().page_bg).inner_margin(egui::Margin::same(0))).show(ui, |ui| {
            match self.page.clone() {
                Page::Devices => self.devices_page(ui),
                Page::Device(n) => self.device_page(ui, &n),
                Page::Images => self.images_page(ui),
                Page::Settings => self.settings_page(ui),
            }
        });
        self.windows(&ctx);

        if !self.downloads.is_empty() || !self.busy.is_empty() {
            ctx.request_repaint_after(Duration::from_millis(400));
        }
    }
}
