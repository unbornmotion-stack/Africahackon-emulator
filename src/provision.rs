//! First-boot / every-boot setup shared by the GUI and the CLI:
//! wait for Android, re-install the saved proxy CA, enable ARM apps, install queued APKs.

use crate::{adb, platform, qemu};
use std::path::PathBuf;
use std::time::Duration;

/// Google apps that Android-x86 7.1-9 ship (Android 10 has none) and that, without KVM, keep the CPU and
/// RAM busy (Play services recompiles itself in a loop). Paused in software mode,
/// switched back on once the computer has KVM.
const HEAVY_GOOGLE_APPS: &[&str] = &[
    "com.google.android.gms",
    "com.android.vending",
    "com.google.android.googlequicksearchbox",
    "com.google.android.youtube",
    "com.google.android.gm",
];

/// Returns false if there was nothing to do.
pub fn run(name: &str, log: &dyn Fn(String)) -> Result<bool, String> {
    let cfg = qemu::load_config(name)?;
    let has_ca = qemu::ca_path(name).exists();
    let bliss = cfg.catalog_image().is_some_and(|i| i.family == crate::catalog::Family::Bliss);
    let sw = platform::software_emulation() && !bliss;
    let paused = qemu::instance_dir(name).join("google-apps-paused");
    if !cfg.arm_bridge && !bliss && cfg.pending_apks.is_empty() && !has_ca && !sw && !paused.exists() {
        return Ok(false);
    }
    let serial = cfg.adb_serial();
    log(format!("'{name}': waiting for Android to finish booting..."));
    adb::wait_for_boot(&serial, Duration::from_secs(900))?;
    log(format!("'{name}' is ready"));
    if sw && !paused.exists() {
        let cmds: Vec<String> = HEAVY_GOOGLE_APPS.iter().map(|p| format!("pm disable-user {p} >/dev/null 2>&1")).collect();
        let _ = adb::root_shell(&serial, &format!("{}; true", cmds.join("; ")));
        if adb::shell(&serial, "pm list packages -d").is_ok_and(|o| o.contains("com.google.android.gms")) {
            let _ = std::fs::write(&paused, "");
            log("software emulation (no KVM): paused Google Play services, Play Store, Google, YouTube and Gmail to keep the phone responsive".into());
        }
    } else if !sw && paused.exists() {
        let cmds: Vec<String> = HEAVY_GOOGLE_APPS.iter().map(|p| format!("pm enable {p} >/dev/null 2>&1")).collect();
        let _ = adb::root_shell(&serial, &format!("{}; true", cmds.join("; ")));
        if adb::shell(&serial, "pm list packages -d").is_ok_and(|o| !o.contains("com.google.android.gms")) {
            let _ = std::fs::remove_file(&paused);
            log("KVM available: Google apps switched back on".into());
        }
    }
    if bliss {
        // BlissOS ships three launchers and asks which one to use; pick the phone launcher.
        let _ = adb::shell(&serial, "cmd package set-home-activity com.android.launcher3/com.bliss.launcher.BlissLauncher && input keyevent HOME");
    } else if !adb::shell(&serial, "pm list packages -e com.farmerbb.taskbar").unwrap_or_default().trim().is_empty() {
        // Android-x86 also ships Taskbar, a desktop-PC launcher that shows a small floating
        // start menu instead of a phone home screen. Switch it off and use the phone launcher.
        let _ = adb::root_shell(
            &serial,
            "for p in $(pm list packages com.farmerbb.taskbar | cut -d: -f2); do pm disable-user $p >/dev/null 2>&1; done; \
             cmd package set-home-activity com.android.launcher3/com.android.launcher3.Launcher >/dev/null 2>&1; \
             input keyevent HOME; true",
        );
        log("using the phone launcher (desktop-style Taskbar switched off)".into());
    }
    if has_ca {
        let r = std::fs::read(qemu::ca_path(name)).map_err(|e| e.to_string()).and_then(|der| adb::install_system_ca_bytes(&serial, &der));
        log(r.unwrap_or_else(|e| format!("error: proxy CA: {e}")));
    }
    if cfg.arm_bridge && cfg.catalog_image().is_some_and(|i| i.houdini.is_some()) && !adb::arm_enabled(&serial) {
        log("enabling ARM apps...".into());
        let r = qemu::download_houdini(&cfg).and_then(|p| adb::enable_arm(&serial, &p));
        log(r.unwrap_or_else(|e| format!("error: {e}")));
    }
    let mut left = vec![];
    for apk in &cfg.pending_apks {
        let p = PathBuf::from(apk);
        log(format!("installing {}...", p.file_name().unwrap_or_default().to_string_lossy()));
        match adb::install_apk(&serial, &p) {
            Ok(m) => {
                log(m);
                let _ = std::fs::remove_file(&p);
            }
            Err(e) => {
                log(format!("error: {e}"));
                left.push(apk.clone());
            }
        }
    }
    let mut c = qemu::load_config(name)?;
    c.pending_apks = left;
    qemu::save_config(&c)?;
    Ok(true)
}
