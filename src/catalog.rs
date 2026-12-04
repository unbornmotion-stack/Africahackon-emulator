//! Built-in catalog: downloadable Android images, device profiles, hardware tiers.
//!
//! Every image here is a public x86_64 Android build (Android-x86 / BlissOS,
//! Apache-2.0 / GPL) fetched from its official SourceForge project on demand.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Family {
    /// android-x86.org releases: kernel + initrd + system.sfs on an ISO.
    AndroidX86,
    /// BlissOS (android-x86 based, newer Android, needs more RAM/GPU).
    Bliss,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stability {
    /// Boots, ADB, APK install, root, proxy/CA and ARM tested by us.
    Tested,
    /// Boots and works for basic use; some features may need manual steps.
    #[allow(dead_code)] // kept for future images that are not fully tested yet
    Experimental,
}

pub struct Image {
    pub id: &'static str,
    /// e.g. "Android 9.0 (Pie)"
    pub title: &'static str,
    pub version: &'static str,
    pub api: u32,
    pub build: &'static str,
    pub family: Family,
    pub file: &'static str,
    pub url: &'static str,
    pub bytes: u64,
    /// Official MD5 (from the SourceForge file listing); checked after download/import.
    pub md5: &'static str,
    pub stability: Stability,
    pub min_ram_mb: u32,
    /// Houdini (ARM -> x86) pack for this Android version, if any: (url, local file, bytes)
    pub houdini: Option<(&'static str, &'static str, u64)>,
    /// The image ships its own ARM translator (BlissOS: armeabi-v7a + arm64-v8a).
    pub arm_builtin: bool,
    pub gpu_recommended: bool,
    /// Shown in the wizard and image list. Retired images stay here so existing
    /// devices keep booting and their files can still be deleted.
    pub listed: bool,
    pub summary: &'static str,
}

pub static IMAGES: &[Image] = &[
    Image {
        id: "android-10",
        title: "Android 10",
        version: "10",
        api: 29,
        build: "Android-x86 10 (q-x86 userdebug, community build)",
        family: Family::AndroidX86,
        file: "android-x86_64-10-userdebug.iso",
        // Android-x86 never released 10 officially; this is a build of the project's
        // q-x86 branch by Deboniet (https://github.com/deboniet/android-x86-iso).
        url: "https://archive.org/download/androidx86-10-isos/Android%2010%20x64%20%28Userdebug%29.iso",
        bytes: 783_286_272,
        md5: "1b1010630542bdeba3e873360fd14601",
        stability: Stability::Tested,
        min_ram_mb: 2048,
        // No working ARM translator: q-x86 looks for houdini9_y.sfs, but that pack fails to load
        // on Android 10 ("cannot locate symbol android_get_application_target_sdk_version").
        // ARM-only APKs: use Android 11-13 (BlissOS, translator built in).
        houdini: None,
        arm_builtin: false,
        gpu_recommended: false,
        listed: true,
        summary: "The lightest current Android here (runs in 2 GB). Scoped storage arrives here (opt-out), \
                  and user CAs are not trusted by apps, so install your proxy CA as a system CA.",
    },
    Image {
        id: "bliss-14",
        title: "Android 11",
        version: "11",
        api: 30,
        build: "BlissOS 14.10.3 (FOSS)",
        family: Family::Bliss,
        file: "Bliss-v14.10.3-x86_64-OFFICIAL-foss-20241012.iso",
        url: concat!(
            "https://downloads.sourceforge.net/project",
            "/blissos-x86/Official/BlissOS14/FOSS/Generic/Bliss-v14.10.3-x86_64-OFFICIAL-foss-20241012.iso"
        ),
        bytes: 2_040_528_896,
        md5: "d77c2d1cde102c9edee314f101a746f0",
        stability: Stability::Tested,
        min_ram_mb: 3072,
        houdini: None,
        arm_builtin: true,
        gpu_recommended: true,
        listed: true,
        summary: "Newer Android for modern apps (scoped storage, Android 11 permission model). \
                  ARM and ARM64 apps run out of the box. Needs 3 GB+ RAM; GPU graphics makes it smoother on Linux.",
    },
    Image {
        id: "bliss-15",
        title: "Android 12",
        version: "12",
        api: 32,
        build: "BlissOS 15.9.2 (Android 12L, FOSS)",
        family: Family::Bliss,
        file: "Bliss-v15.9.2-x86_64-OFFICIAL-foss-20241011.iso",
        url: concat!(
            "https://downloads.sourceforge.net/project",
            "/blissos-x86/Official/BlissOS15/FOSS/Generic/Bliss-v15.9.2-x86_64-OFFICIAL-foss-20241011.iso"
        ),
        bytes: 2_019_557_376,
        md5: "7473f738d56f6652c7061d9bcb10f5f6",
        stability: Stability::Tested,
        min_ram_mb: 3072,
        houdini: None,
        arm_builtin: true,
        gpu_recommended: true,
        listed: true,
        summary: "Android 12 privacy changes (approximate location, clipboard and camera/mic indicators, \
                  exported-component rules). ARM and ARM64 apps run out of the box. Needs 3 GB+ RAM.",
    },
    Image {
        id: "bliss-16",
        title: "Android 13",
        version: "13",
        api: 33,
        build: "BlissOS 16.9.7 (FOSS)",
        family: Family::Bliss,
        file: "Bliss-v16.9.7-x86_64-OFFICIAL-foss-20241011.iso",
        url: concat!(
            "https://downloads.sourceforge.net/project",
            "/blissos-x86/Official/BlissOS16/FOSS/Generic/Bliss-v16.9.7-x86_64-OFFICIAL-foss-20241011.iso"
        ),
        bytes: 2_342_518_784,
        md5: "25bb76902df3aa2fca2aebf69699728d",
        stability: Stability::Tested,
        min_ram_mb: 4096,
        houdini: None,
        arm_builtin: true,
        gpu_recommended: true,
        listed: true,
        summary: "The newest Android here, for apps that need Android 12+ (targetSdk 33). \
                  ARM and ARM64 apps run out of the box. Needs 4 GB+ RAM and a stronger laptop.",
    },
    Image {
        id: "android-x86-7.1",
        title: "Android 7.1 (Nougat)",
        version: "7.1",
        api: 25,
        build: "Android-x86 7.1-r5",
        family: Family::AndroidX86,
        file: "android-x86_64-7.1-r5.iso",
        url: concat!("https://downloads.sourceforge.net/project", "/android-x86/Release%207.1/android-x86_64-7.1-r5.iso"),
        bytes: 921_698_304,
        md5: "df88cdebf2cda94c3ec1bfc6d201b11f",
        stability: Stability::Tested,
        min_ram_mb: 1024,
        houdini: Some(("http://dl.android-x86.org/houdini/7_y/houdini.sfs", "houdini7_y.sfs", 0)),
        arm_builtin: false,
        gpu_recommended: false,
        listed: false,
        summary: "The lightest image (runs in 1 GB). The first Android version with Network Security Config, \
                  which makes it a good starting point for learning certificate pinning and CA trust.",
    },
    Image {
        id: "android-x86-9.0",
        title: "Android 9.0 (Pie)",
        version: "9.0",
        api: 28,
        build: "Android-x86 9.0-r2",
        family: Family::AndroidX86,
        file: "android-x86_64-9.0-r2.iso",
        url: concat!("https://downloads.sourceforge.net/project", "/android-x86/Release%209.0/android-x86_64-9.0-r2.iso"),
        bytes: 965_738_496,
        md5: "e9ba997cede7bf3514d2ba3e624ff767",
        stability: Stability::Tested,
        min_ram_mb: 1536,
        houdini: Some(("http://dl.android-x86.org/houdini/9_y/houdini.sfs", "houdini9_y.sfs", 42_778_624)),
        arm_builtin: false,
        gpu_recommended: false,
        listed: false,
        summary: "Runs most training apps (InsecureBankv2, DIVA, InjuredAndroid, drozer). \
                  Rooted. User CAs are not trusted by apps, so install your proxy CA as a system CA.",
    },
    Image {
        id: "android-x86-8.1",
        title: "Android 8.1 (Oreo)",
        version: "8.1",
        api: 27,
        build: "Android-x86 8.1-r6",
        family: Family::AndroidX86,
        file: "android-x86_64-8.1-r6.iso",
        url: concat!("https://downloads.sourceforge.net/project", "/android-x86/Release%208.1/android-x86_64-8.1-r6.iso"),
        bytes: 888_143_872,
        md5: "01dc4055d0f848e2dc8bfb113d381e35",
        stability: Stability::Tested,
        min_ram_mb: 1536,
        houdini: Some(("http://dl.android-x86.org/houdini/8_y/houdini.sfs", "houdini8_y.sfs", 0)),
        arm_builtin: false,
        gpu_recommended: false,
        listed: false,
        summary: "Light and fast. Good for older lab apps and low-RAM laptops.",
    },
];

pub fn image(id: &str) -> Option<&'static Image> {
    IMAGES.iter().find(|i| i.id == id)
}

pub fn default_image() -> &'static Image {
    &IMAGES[0]
}

/// Images offered for new devices.
pub fn listed() -> impl Iterator<Item = (usize, &'static Image)> {
    IMAGES.iter().enumerate().filter(|(_, i)| i.listed)
}

/// Best starting image for this computer: Android 11 when there is hardware
/// acceleration and enough RAM, otherwise the light Android 10.
pub fn recommended_image(total_mb: u64, accelerated: bool) -> usize {
    if accelerated && total_mb >= 7500 {
        IMAGES.iter().position(|i| i.id == "bliss-14").unwrap_or(0)
    } else {
        0
    }
}

/// Map an ISO file name (older configs only stored the path) to a catalog image.
pub fn image_for_file(path: &str) -> Option<&'static Image> {
    let f = std::path::Path::new(path).file_name()?.to_str()?;
    IMAGES.iter().find(|i| i.file == f)
}

// ---------------------------------------------------------------- device profiles

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Phone,
    Tablet,
}

pub struct Profile {
    pub id: &'static str,
    pub maker: &'static str,
    pub name: &'static str,
    pub kind: Kind,
    pub width: u32,
    pub height: u32,
    pub dpi: u32,
    /// Screen diagonal in inches (display only).
    pub inches: f32,
}

pub static PROFILES: &[Profile] = &[
    Profile { id: "learner", maker: "AfricaHackOn", name: "Learner Phone", kind: Kind::Phone, width: 720, height: 1280, dpi: 320, inches: 5.0 },
    Profile { id: "tecno-spark-10", maker: "Tecno", name: "Spark 10", kind: Kind::Phone, width: 720, height: 1612, dpi: 280, inches: 6.6 },
    Profile { id: "nokia-g21", maker: "Nokia", name: "G21", kind: Kind::Phone, width: 720, height: 1600, dpi: 280, inches: 6.5 },
    Profile { id: "infinix-hot-30", maker: "Infinix", name: "Hot 30", kind: Kind::Phone, width: 1080, height: 2460, dpi: 400, inches: 6.78 },
    Profile { id: "redmi-note-12", maker: "Xiaomi", name: "Redmi Note 12", kind: Kind::Phone, width: 1080, height: 2400, dpi: 400, inches: 6.67 },
    Profile { id: "galaxy-a14", maker: "Samsung", name: "Galaxy A14", kind: Kind::Phone, width: 1080, height: 2408, dpi: 400, inches: 6.6 },
    Profile { id: "galaxy-s10", maker: "Samsung", name: "Galaxy S10", kind: Kind::Phone, width: 1440, height: 3040, dpi: 560, inches: 6.1 },
    Profile { id: "galaxy-s23", maker: "Samsung", name: "Galaxy S23", kind: Kind::Phone, width: 1080, height: 2340, dpi: 420, inches: 6.1 },
    Profile { id: "nexus-5x", maker: "Google", name: "Nexus 5X", kind: Kind::Phone, width: 1080, height: 1920, dpi: 420, inches: 5.2 },
    Profile { id: "pixel-3a", maker: "Google", name: "Pixel 3a", kind: Kind::Phone, width: 1080, height: 2220, dpi: 440, inches: 5.6 },
    Profile { id: "pixel-5", maker: "Google", name: "Pixel 5", kind: Kind::Phone, width: 1080, height: 2340, dpi: 440, inches: 6.0 },
    Profile { id: "pixel-7", maker: "Google", name: "Pixel 7", kind: Kind::Phone, width: 1080, height: 2400, dpi: 420, inches: 6.3 },
    Profile { id: "pixel-8-pro", maker: "Google", name: "Pixel 8 Pro", kind: Kind::Phone, width: 1344, height: 2992, dpi: 480, inches: 6.7 },
    Profile { id: "tablet-10", maker: "Generic", name: "10\" Tablet (light)", kind: Kind::Tablet, width: 1280, height: 800, dpi: 160, inches: 10.1 },
    Profile { id: "galaxy-tab-a8", maker: "Samsung", name: "Galaxy Tab A8", kind: Kind::Tablet, width: 1920, height: 1200, dpi: 240, inches: 10.5 },
    Profile { id: "nexus-9", maker: "Google", name: "Nexus 9", kind: Kind::Tablet, width: 1536, height: 2048, dpi: 320, inches: 8.9 },
    Profile { id: "pixel-tablet", maker: "Google", name: "Pixel Tablet", kind: Kind::Tablet, width: 2560, height: 1600, dpi: 320, inches: 10.95 },
];

pub fn profile(id: &str) -> Option<&'static Profile> {
    PROFILES.iter().find(|p| p.id == id)
}

// ---------------------------------------------------------------- hardware tiers

pub struct Tier {
    pub name: &'static str,
    pub memory_mb: u32,
    pub cpus: u32,
    pub for_hosts: &'static str,
}

pub static TIERS: &[Tier] = &[
    Tier { name: "Light", memory_mb: 1536, cpus: 1, for_hosts: "4 GB laptops" },
    Tier { name: "Standard", memory_mb: 2048, cpus: 2, for_hosts: "8 GB laptops" },
    Tier { name: "Performance", memory_mb: 4096, cpus: 4, for_hosts: "16 GB laptops" },
    Tier { name: "Maximum", memory_mb: 8192, cpus: 6, for_hosts: "32 GB workstations" },
];

/// Best tier for this computer: leaves at least half the host RAM free.
pub fn recommended_tier(host_total_mb: Option<u64>, min_ram_mb: u32) -> usize {
    let total = host_total_mb.unwrap_or(8192);
    let cores = std::thread::available_parallelism().map(|n| n.get() as u32).unwrap_or(4);
    let mut best = 0;
    for (i, t) in TIERS.iter().enumerate() {
        if (t.memory_mb as u64) * 2 <= total && t.cpus <= cores.max(1) {
            best = i;
        }
    }
    // never below the image's minimum
    while best + 1 < TIERS.len() && TIERS[best].memory_mb < min_ram_mb {
        best += 1;
    }
    best.min(2) // "Maximum" only when chosen on purpose
}

pub fn human_bytes(b: u64) -> String {
    if b >= 1 << 30 {
        format!("{:.1} GB", b as f64 / (1u64 << 30) as f64)
    } else {
        format!("{} MB", b >> 20)
    }
}
