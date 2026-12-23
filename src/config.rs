// PersianVM — configuration, VM profiles and settings persistence.
// The data model stays compatible with PersianVM 0.1.x config.json files:
// existing "qemu_path" and "machines" entries are migrated automatically.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::sync::OnceLock;

/// Platform-provided data directory (Android passes its files dir through
/// JNI before any config access; desktop code never sets this).
static DATA_DIR_OVERRIDE: OnceLock<PathBuf> = OnceLock::new();

/// Pin the writable data directory. Must be called before the first
/// load_data()/save_data()/data_dir() call to take effect.
pub fn set_data_dir_override(path: PathBuf) {
    let _ = DATA_DIR_OVERRIDE.set(path);
}

pub const APP_NAME: &str = "PersianVM";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const RUBIKA_CHANNEL_URL: &str = "https://rubika.ir/joinc/FIGEGEJF0FTUPDXZCERNFQWYSFWVGZYL";
pub const RELEASES_PAGE: &str = "https://github.com/not-m4dia/persianvm/releases";

/// One disk attached to a virtual machine.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct VmDisk {
    pub path: String,
    pub format: String,    // qcow2 | raw
    pub interface: String, // virtio | ide | sata | scsi
}

impl Default for VmDisk {
    fn default() -> Self {
        Self {
            path: String::new(),
            format: "qcow2".to_owned(),
            interface: "virtio".to_owned(),
        }
    }
}

/// A virtual machine profile.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct VmConfig {
    pub id: u64,
    pub name: String,
    pub os_type: String,
    pub memory_mb: u32,
    pub cpu_cores: u32,
    // Legacy single-disk fields (kept in sync with disks[0] for compatibility
    // with PersianVM 0.1.x configuration files).
    pub disk_path: String,
    pub disk_size_gb: u32,
    pub iso_path: Option<String>,
    pub acceleration: String, // auto | kvm | whpx | hvf | tcg
    // New settings introduced in 0.2.0
    pub machine: String,   // q35 | pc
    pub disks: Vec<VmDisk>,
    pub network: bool,
    pub audio: bool,
    pub usb_tablet: bool,
    pub vga: String,        // std | virtio | qxl | none
    pub display: String,    // default | gtk | sdl
    pub vnc: bool,
    pub vnc_port: u16,
    pub boot_order: String, // auto | c | d
    pub extra_args: String,
    pub created_at: u64,
}

impl Default for VmConfig {
    fn default() -> Self {
        Self {
            id: 0,
            name: "ماشین مجازی جدید".to_owned(),
            os_type: "Windows".to_owned(),
            memory_mb: 4096,
            cpu_cores: 2,
            disk_path: String::new(),
            disk_size_gb: 40,
            iso_path: None,
            acceleration: "auto".to_owned(),
            machine: "q35".to_owned(),
            disks: Vec::new(),
            network: true,
            audio: true,
            usb_tablet: true,
            vga: "std".to_owned(),
            display: "default".to_owned(),
            vnc: false,
            vnc_port: 5900,
            boot_order: "auto".to_owned(),
            extra_args: String::new(),
            created_at: 0,
        }
    }
}

impl VmConfig {
    /// Fill legacy fields from the new multi-disk list (and the reverse).
    pub fn sync_legacy_disk_fields(&mut self) {
        if self.disks.is_empty() && !self.disk_path.trim().is_empty() {
            // 0.1.x profile: migrate the single disk into the new list.
            let format = if self.disk_path.to_lowercase().ends_with(".qcow2") {
                "qcow2"
            } else if self.disk_path.to_lowercase().ends_with(".raw") {
                "raw"
            } else {
                "qcow2"
            };
            self.disks.push(VmDisk {
                path: self.disk_path.clone(),
                format: format.to_owned(),
                interface: "virtio".to_owned(),
            });
        }
        if let Some(first) = self.disks.first().cloned() {
            self.disk_path = first.path;
        }
    }
}

/// User preferences (theme, defaults, updates).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: String, // light | dark  — light is the default
    pub auto_check_updates: bool,
    pub default_cpu: u32,
    pub default_ram_mb: u32,
    pub default_disk_gb: u32,
    pub last_update_check: u64,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: "light".to_owned(),
            auto_check_updates: true,
            default_cpu: 2,
            default_ram_mb: 4096,
            default_disk_gb: 40,
            last_update_check: 0,
        }
    }
}

/// Root configuration document stored in config.json.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AppData {
    pub qemu_path: String,
    pub machines: Vec<VmConfig>,
    pub settings: Settings,
}

impl AppData {
    /// Normalize every profile after load / before save.
    pub fn normalize(&mut self) {
        for machine in &mut self.machines {
            machine.sync_legacy_disk_fields();
        }
    }
}

pub fn data_dir() -> PathBuf {
    if let Some(dir) = DATA_DIR_OVERRIDE.get() {
        return dir.clone();
    }
    dirs::data_dir()
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")))
        .join(APP_NAME)
}

pub fn config_path() -> PathBuf {
    data_dir().join("config.json")
}

pub fn disks_dir() -> PathBuf {
    data_dir().join("disks")
}

pub fn logs_dir() -> PathBuf {
    data_dir().join("logs")
}

pub fn load_data() -> AppData {
    let path = config_path();
    match fs::read_to_string(path) {
        Ok(content) => {
            let mut data: AppData = serde_json::from_str(&content).unwrap_or_default();
            // Settings written by PersianVM 0.1.x did not exist; force the new
            // white default theme for old configurations that lack the block.
            if data.settings.theme.is_empty() {
                data.settings.theme = "light".to_owned();
            }
            data.normalize();
            data
        }
        Err(_) => AppData::default(),
    }
}

pub fn save_data(data: &AppData) -> Result<(), String> {
    let dir = data_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("ساخت پوشهٔ تنظیمات ناموفق بود: {e}"))?;
    let json = serde_json::to_string_pretty(data)
        .map_err(|e| format!("ذخیره‌سازی اطلاعات ناموفق بود: {e}"))?;
    let target = config_path();
    let temporary = target.with_extension("json.tmp");
    let backup = target.with_extension("json.bak");
    fs::write(&temporary, json).map_err(|e| format!("نوشتن فایل موقت تنظیمات ناموفق بود: {e}"))?;

    // Windows does not replace an existing destination with std::fs::rename.
    // Keep a backup while swapping the fully-written config into place.
    if backup.exists() {
        let _ = fs::remove_file(&backup);
    }
    if target.exists() {
        fs::rename(&target, &backup)
            .map_err(|e| format!("تهیهٔ نسخهٔ پشتیبان تنظیمات ناموفق بود: {e}"))?;
    }
    if let Err(error) = fs::rename(&temporary, &target) {
        if backup.exists() {
            let _ = fs::rename(&backup, &target);
        }
        let _ = fs::remove_file(&temporary);
        return Err(format!("جایگزینی فایل تنظیمات ناموفق بود: {error}"));
    }
    if backup.exists() {
        let _ = fs::remove_file(backup);
    }
    Ok(())
}

pub fn safe_filename(value: &str) -> String {
    let cleaned: String = value
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
                ch
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.trim_matches('_').is_empty() {
        "virtual-machine".to_owned()
    } else {
        cleaned
    }
}

pub fn new_machine_id(existing: &[VmConfig]) -> u64 {
    let mut id = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64;
    while existing.iter().any(|machine| machine.id == id) {
        id = id.saturating_add(1);
    }
    id
}

pub fn now_unix() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
