// PersianVM — QEMU discovery, version probing and qemu-img disk operations.

use crate::config::{data_dir, disks_dir};
use sha2::{Digest, Sha512};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

pub const QEMU_INSTALLER_URL: &str = "https://qemu.weilnetz.de/w64/qemu-w64-setup-20261213.exe";
pub const QEMU_INSTALLER_NAME: &str = "qemu-w64-setup-20261213.exe";
pub const QEMU_INSTALLER_SHA512: &str =
    "ab1bfb3038718415ca20fe1243ed5af6cd5aabd9a20884af003a2398361ce57a238e05377b80a1b0e077886bb26d8dbd162f40b9bd582b0c3b0f2b8cbca73bee";
pub const QEMU_DOWNLOAD_PAGE: &str = "https://qemu.org/download/#windows";
pub const QEMU_LINUX_PAGE: &str = "https://qemu.org/download/#linux";

pub fn qemu_executable_name() -> &'static str {
    if cfg!(windows) {
        "qemu-system-x86_64.exe"
    } else {
        "qemu-system-x86_64"
    }
}

pub fn qemu_img_executable_name() -> &'static str {
    if cfg!(windows) {
        "qemu-img.exe"
    } else {
        "qemu-img"
    }
}

pub fn configure_hidden(command: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    let _ = command;
}

fn find_in_path(executable: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for folder in std::env::split_paths(&path_var) {
        let candidate = folder.join(executable);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn is_valid_windows_installer(path: &Path) -> bool {
    if fs::metadata(path)
        .map(|metadata| metadata.len() < 1_000_000)
        .unwrap_or(true)
    {
        return false;
    }
    let mut signature = [0_u8; 2];
    File::open(path)
        .and_then(|mut file| file.read_exact(&mut signature))
        .is_ok()
        && &signature == b"MZ"
}

pub fn expand_windows_environment_variables(value: &str) -> String {
    let mut output = String::with_capacity(value.len());
    let mut rest = value;
    while let Some(start) = rest.find('%') {
        output.push_str(&rest[..start]);
        let after_start = &rest[start + 1..];
        let Some(end) = after_start.find('%') else {
            output.push_str(&rest[start..]);
            return output;
        };
        let variable = &after_start[..end];
        if variable.is_empty() {
            output.push_str("%%");
        } else if let Some(expanded) = std::env::var_os(variable) {
            output.push_str(&expanded.to_string_lossy());
        } else {
            output.push('%');
            output.push_str(variable);
            output.push('%');
        }
        rest = &after_start[end + 1..];
    }
    output.push_str(rest);
    output
}

fn find_qemu_from_registry() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        let uninstall_roots = [
            r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
            r"HKLM\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
            r"HKCU\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
        ];
        for root in uninstall_roots {
            let mut query = Command::new("reg");
            query.args(["query", root, "/s", "/f", "QEMU"]);
            configure_hidden(&mut query);
            if let Ok(output) = query.output() {
                let listing = String::from_utf8_lossy(&output.stdout);
                for key in listing.lines().filter(|line| line.trim_start().starts_with("HKEY_")) {
                    let mut details_cmd = Command::new("reg");
                    details_cmd.args(["query", key.trim(), "/v", "InstallLocation"]);
                    configure_hidden(&mut details_cmd);
                    if let Ok(details) = details_cmd.output() {
                        let text = String::from_utf8_lossy(&details.stdout);
                        let install_dir = text.lines().find_map(|line| {
                            line.split_once("REG_SZ")
                                .or_else(|| line.split_once("REG_EXPAND_SZ"))
                                .map(|(_, value)| value.trim())
                                .filter(|value| !value.is_empty())
                        });
                        if let Some(value) = install_dir {
                            let expanded = expand_windows_environment_variables(value.trim_matches('"'));
                            let base = PathBuf::from(expanded);
                            let exe = qemu_executable_name();
                            for candidate in [base.join(exe), base.join("bin").join(exe)] {
                                if candidate.is_file() {
                                    return Some(candidate);
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    None
}

fn common_qemu_folders() -> Vec<PathBuf> {
    let mut folders = Vec::new();
    if cfg!(windows) {
        folders.push(PathBuf::from(r"C:\Program Files\qemu"));
        folders.push(PathBuf::from(r"C:\Program Files\QEMU"));
        folders.push(PathBuf::from(r"C:\QEMU"));
        folders.push(PathBuf::from(r"D:\Program Files\qemu"));
        folders.push(PathBuf::from(r"D:\Program Files\QEMU"));
        folders.push(PathBuf::from(r"D:\QEMU"));
        for key in ["ProgramFiles", "ProgramW6432", "ProgramFiles(x86)"] {
            if let Some(base) = std::env::var_os(key) {
                let base_path = PathBuf::from(base);
                folders.push(base_path.join("qemu"));
                folders.push(base_path.join("QEMU"));
            }
        }
    } else {
        for folder in ["/usr/bin", "/usr/local/bin", "/snap/bin", "/opt/homebrew/bin"] {
            folders.push(PathBuf::from(folder));
        }
    }
    folders
}

/// Look for QEMU in the configured path, common folders, the Windows registry
/// and PATH. Returns the path to qemu-system-x86_64(.exe).
pub fn find_qemu(configured: &str) -> Option<PathBuf> {
    let configured = configured.trim();
    if !configured.is_empty() {
        let explicit = PathBuf::from(configured);
        let exe = qemu_executable_name();
        let candidates = [
            explicit.clone(),
            explicit.join(exe),
            explicit.join("bin").join(exe),
        ];
        for candidate in candidates {
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    let exe = qemu_executable_name();
    for folder in common_qemu_folders() {
        for candidate in [folder.join(exe), folder.join("bin").join(exe)] {
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    find_qemu_from_registry()
        .or_else(|| find_in_path(exe))
        .or_else(|| {
            if cfg!(windows) {
                None
            } else {
                find_in_path(qemu_executable_name())
            }
        })
}

pub fn resolve_qemu_img(configured_qemu: &str) -> Option<PathBuf> {
    if let Some(qemu) = find_qemu(configured_qemu) {
        if let Some(parent) = qemu.parent() {
            let sibling = parent.join(qemu_img_executable_name());
            if sibling.is_file() {
                return Some(sibling);
            }
        }
    }
    find_in_path(qemu_img_executable_name())
}

/// Run `qemu-system-x86_64 --version` and return the reported version string.
pub fn qemu_version(qemu: &Path) -> Option<String> {
    let mut command = Command::new(qemu);
    command.arg("--version");
    configure_hidden(&mut command);
    let output = command.output().ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    text.lines().next().map(|line| line.trim().to_owned())
}

/// Accept a user-supplied path that may point to the executable itself, its
/// folder, or its `bin` folder. Returns the verified executable path.
pub fn verify_qemu_path(input: &str) -> Option<PathBuf> {
    let input = input.trim();
    if input.is_empty() {
        return None;
    }
    let candidate = PathBuf::from(input);
    let exe = qemu_executable_name();
    let options = [
        candidate.clone(),
        candidate.join(exe),
        candidate.join("bin").join(exe),
    ];
    for option in options {
        if option.is_file() && qemu_version(&option).is_some() {
            return Some(option);
        }
    }
    None
}

pub struct QemuImgOutput {
    pub success: bool,
    pub stdout: String,
    pub stderr: String,
}

pub fn run_qemu_img(configured_qemu: &str, args: &[String]) -> Result<QemuImgOutput, String> {
    let Some(img) = resolve_qemu_img(configured_qemu) else {
        return Err("qemu-img پیدا نشد. ابتدا QEMU را نصب کنید یا مسیر آن را در تنظیمات مشخص کنید.".to_owned());
    };
    let mut command = Command::new(img);
    command.args(args);
    command.stdin(Stdio::null());
    configure_hidden(&mut command);
    match command.output() {
        Ok(output) => Ok(QemuImgOutput {
            success: output.status.success(),
            stdout: String::from_utf8_lossy(&output.stdout).to_string(),
            stderr: String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        }),
        Err(error) => Err(format!("اجرای qemu-img ناموفق بود: {error}")),
    }
}

const SUPPORTED_FORMATS: &[&str] = &["qcow2", "raw", "vmdk", "vdi", "vpc", "vhdx"];

/// Image types the built-in v86 engine (Android) can consume: raw disks,
/// generic .img files and CD-ROM ISOs.
#[cfg(target_os = "android")]
const V86_IMAGE_FORMATS: &[&str] = &["raw", "img", "iso"];

pub fn is_supported_format(format: &str) -> bool {
    SUPPORTED_FORMATS.contains(&format.to_ascii_lowercase().as_str())
}

/// Create a new virtual disk with qemu-img. Returns the created path.
#[cfg(not(target_os = "android"))]
pub fn create_disk(
    configured_qemu: &str,
    name: &str,
    format: &str,
    size_gb: u32,
    preallocation: &str,
) -> Result<PathBuf, String> {
    let format = format.to_ascii_lowercase();
    if !is_supported_format(&format) {
        return Err(format!("قالب دیسک پشتیبانی نمی‌شود: {format}"));
    }
    if size_gb == 0 {
        return Err("حجم دیسک باید بیشتر از صفر باشد.".to_owned());
    }
    let name = name.trim();
    if name.is_empty() {
        return Err("نام فایل دیسک را وارد کنید.".to_owned());
    }
    let mut file_name = safe_disk_filename(name);
    if !file_name
        .to_lowercase()
        .ends_with(&format!(".{format}"))
    {
        file_name = format!("{file_name}.{format}");
    }

    let dir = disks_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("ساخت پوشهٔ دیسک‌ها ناموفق بود: {e}"))?;
    let mut target = dir.join(&file_name);
    let mut counter = 1_u32;
    while target.exists() {
        let stem = target
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "disk".to_owned());
        target = dir.join(format!("{stem}-{counter}.{format}"));
        counter += 1;
    }

    let mut args: Vec<String> = vec![
        "create".to_owned(),
        "-f".to_owned(),
        format.clone(),
    ];
    let prealloc = preallocation.trim().to_ascii_lowercase();
    if format == "qcow2" && matches!(prealloc.as_str(), "off" | "metadata" | "full") {
        args.push("-o".to_owned());
        args.push(format!("preallocation={prealloc}"));
    } else if format == "raw" && prealloc == "full" {
        args.push("-S".to_owned());
        args.push("0".to_owned());
    }
    args.push(target.to_string_lossy().to_string());
    args.push(format!("{size_gb}G"));

    let output = run_qemu_img(configured_qemu, &args)?;
    if !output.success {
        return Err(format!("ساخت دیسک ناموفق بود: {}", output.stderr));
    }
    Ok(target)
}

/// Android: the v86 engine reads raw images only and there is no qemu-img on
/// the device, so a sparse raw file is created directly (set_len). Very cheap
/// on flash storage: the file only grows with the data actually written.
#[cfg(target_os = "android")]
pub fn create_disk(
    _configured_qemu: &str,
    name: &str,
    _format: &str,
    size_gb: u32,
    _preallocation: &str,
) -> Result<PathBuf, String> {
    // v86 guests are lightweight; the frontend offers megabyte sizes.
    // size_gb is kept for signature compatibility and interpreted in GB.
    create_disk_mb(_configured_qemu, name, size_gb.saturating_mul(1024))
}

/// Android variant that accepts the size in megabytes (what the v86 UI uses).
#[allow(dead_code)] // the Android UI path calls this; desktop keeps it unused
pub fn create_disk_mb(_configured_qemu: &str, name: &str, size_mb: u32) -> Result<PathBuf, String> {
    const MAX_MB: u32 = 8 * 1024;
    if size_mb == 0 || size_mb > MAX_MB {
        return Err(format!("حجم دیسک باید بین ۱ و {MAX_MB} مگابایت باشد."));
    }
    let name = name.trim();
    if name.is_empty() {
        return Err("نام فایل دیسک را وارد کنید.".to_owned());
    }
    let mut file_name = safe_disk_filename(name);
    if !file_name.to_lowercase().ends_with(".raw") && !file_name.to_lowercase().ends_with(".img") {
        file_name = format!("{file_name}.raw");
    }

    let dir = disks_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("ساخت پوشهٔ دیسک‌ها ناموفق بود: {e}"))?;
    let mut target = dir.join(&file_name);
    let mut counter = 1_u32;
    while target.exists() {
        let stem = target
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "disk".to_owned());
        let ext = target
            .extension()
            .map(|e| e.to_string_lossy().to_string())
            .unwrap_or_else(|| "raw".to_owned());
        target = dir.join(format!("{stem}-{counter}.{ext}"));
        counter += 1;
    }

    let file = File::create(&target).map_err(|e| format!("ساخت فایل دیسک ناموفق بود: {e}"))?;
    file.set_len(size_mb as u64 * 1024 * 1024)
        .map_err(|e| format!("تخصیص حجم دیسک ناموفق بود: {e}"))?;
    Ok(target)
}

fn safe_disk_filename(value: &str) -> String {
    let cleaned: String = value
        .trim()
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
        "disk".to_owned()
    } else {
        cleaned
    }
}

/// Probe an image file with qemu-img and report its real format. Used before
/// launching a machine so a mismatched stored format cannot kill QEMU.
pub fn detect_disk_format(configured_qemu: &str, path: &str) -> Option<String> {
    let args = vec![
        "info".to_owned(),
        "--output=json".to_owned(),
        path.to_owned(),
    ];
    let output = run_qemu_img(configured_qemu, &args).ok()?;
    if !output.success {
        return None;
    }
    let value: serde_json::Value = serde_json::from_str(&output.stdout).ok()?;
    value
        .get("format")
        .and_then(|item| item.as_str())
        .map(|item| item.to_ascii_lowercase())
}

/// Read qemu-img info --output=json for one disk image.
#[cfg(not(target_os = "android"))]
pub fn disk_info_json(configured_qemu: &str, path: &str) -> Result<serde_json::Value, String> {
    let args = vec![
        "info".to_owned(),
        "--output=json".to_owned(),
        path.to_owned(),
    ];
    let output = run_qemu_img(configured_qemu, &args)?;
    if !output.success {
        return Err(format!("خواندن اطلاعات دیسک ناموفق بود: {}", output.stderr));
    }
    serde_json::from_str(&output.stdout)
        .map_err(|e| format!("پاسخ qemu-img معتبر نبود: {e}"))
}

/// Android: without qemu-img the "info" is simply the file size; every image
/// managed on Android is raw by construction.
#[cfg(target_os = "android")]
pub fn disk_info_json(_configured_qemu: &str, path: &str) -> Result<serde_json::Value, String> {
    let target = PathBuf::from(path);
    let metadata = fs::metadata(&target).map_err(|e| format!("خواندن فایل دیسک ناموفق بود: {e}"))?;
    let size = metadata.len();
    let format = target
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_else(|| "raw".to_owned());
    Ok(serde_json::json!({
        "filename": target.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
        "format": if format == "img" { "raw" } else { format.as_str() },
        "virtual-size": size,
        "actual-size": size,
        "cluster-size": 0,
    }))
}

/// List every disk that exists in the managed disks folder.
#[cfg(not(target_os = "android"))]
pub fn list_managed_disks(configured_qemu: &str) -> Vec<serde_json::Value> {
    let mut result = Vec::new();
    let dir = disks_dir();
    if fs::read_dir(&dir).is_err() {
        return result;
    }
    let mut entries: Vec<PathBuf> = fs::read_dir(&dir)
        .map(|read| {
            read.filter_map(|entry| entry.ok().map(|e| e.path()))
                .filter(|path| path.is_file())
                .collect()
        })
        .unwrap_or_default();
    entries.sort();
    for path in entries {
        let extension = path
            .extension()
            .map(|e| e.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();
        if !is_supported_format(&extension) {
            continue;
        }
        let path_string = path.to_string_lossy().to_string();
        match disk_info_json(configured_qemu, &path_string) {
            Ok(info) => result.push(serde_json::json!({
                "path": path_string,
                "name": path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
                "ok": true,
                "info": info,
            })),
            Err(_) => result.push(serde_json::json!({
                "path": path_string,
                "name": path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
                "ok": false,
            })),
        }
    }
    result
}

/// Android listing: no qemu-img probing, just size reporting for the image
/// types the v86 engine understands (raw / img / iso).
#[cfg(target_os = "android")]
pub fn list_managed_disks(_configured_qemu: &str) -> Vec<serde_json::Value> {
    let mut result = Vec::new();
    let dir = disks_dir();
    let Ok(read) = fs::read_dir(&dir) else {
        return result;
    };
    let mut entries: Vec<PathBuf> = read
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|path| path.is_file())
        .collect();
    entries.sort();
    for path in entries {
        let extension = path
            .extension()
            .map(|e| e.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();
        if !V86_IMAGE_FORMATS.contains(&extension.as_str()) {
            continue;
        }
        let size = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        let path_string = path.to_string_lossy().to_string();
        result.push(serde_json::json!({
            "path": path_string,
            "name": path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
            "ok": true,
            "info": {
                "format": if extension == "img" { "raw" } else { extension.as_str() },
                "virtual-size": size,
                "actual-size": size,
            },
        }));
    }
    result
}

pub fn resize_disk(configured_qemu: &str, path: &str, add_gb: u32) -> Result<(), String> {
    if add_gb == 0 {
        return Err("میزان افزایش حجم باید بیشتر از صفر باشد.".to_owned());
    }
    #[cfg(target_os = "android")]
    {
        // v86 raw images grow by extending the sparse file.
        let target = PathBuf::from(path);
        let current = fs::metadata(&target)
            .map(|m| m.len())
            .map_err(|e| format!("خواندن فایل دیسک ناموفق بود: {e}"))?;
        let added = add_gb as u64 * 1024 * 1024 * 1024;
        if current + added > 8 * 1024 * 1024 * 1024 {
            return Err("حجم نهایی دیسک در اندروید حداکثر ۸ گیگابایت می‌تواند باشد.".to_owned());
        }
        let file = File::options()
            .append(true)
            .open(&target)
            .map_err(|e| format!("باز کردن فایل دیسک ناموفق بود: {e}"))?;
        file.set_len(current + added)
            .map_err(|e| format!("تغییر حجم دیسک ناموفق بود: {e}"))?;
        return Ok(());
    }
    #[cfg(not(target_os = "android"))]
    {
        let args = vec![
            "resize".to_owned(),
            path.to_owned(),
            format!("+{add_gb}G"),
        ];
        let output = run_qemu_img(configured_qemu, &args)?;
        if !output.success {
            return Err(format!("تغییر حجم دیسک ناموفق بود: {}", output.stderr));
        }
        Ok(())
    }
}

pub fn delete_disk_file(path: &str) -> Result<(), String> {
    let target = PathBuf::from(path.trim());
    if !target.exists() {
        return Err("فایل دیسک پیدا نشد.".to_owned());
    }
    fs::remove_file(&target).map_err(|e| format!("حذف فایل دیسک ناموفق بود: {e}"))
}

/// Snapshots of a qcow2 disk (`qemu-img snapshot -l`).
pub fn list_snapshots(configured_qemu: &str, disk_path: &str) -> Result<Vec<serde_json::Value>, String> {
    #[cfg(target_os = "android")]
    {
        let _ = (configured_qemu, disk_path);
        return Err("اسنپ‌شات qcow2 در اندروید پشتیبانی نمی‌شود.".to_owned());
    }
    #[cfg(not(target_os = "android"))]
    {
        let args = vec![
            "snapshot".to_owned(),
            "-l".to_owned(),
            disk_path.to_owned(),
        ];
        let output = run_qemu_img(configured_qemu, &args)?;
        if !output.success {
            return Err(format!("خواندن اسنپ‌شات‌ها ناموفق بود: {}", output.stderr));
        }
        let mut snapshots = Vec::new();
        for line in output.stdout.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty()
                || trimmed.starts_with('#')
                || trimmed.starts_with("Snapshot")
                || trimmed.starts_with("ID")
            {
                continue;
            }
            let tokens: Vec<&str> = trimmed.split_whitespace().collect();
            // ID TAG VM-SIZE(one or two tokens) DATE TIME VM-CLOCK
            // qemu-img prints e.g. `1 snap1 0 B 2026-12-23 10:00:00 00:00:00.000`.
            if tokens.len() >= 6 {
                let clock = tokens[tokens.len() - 1];
                let time = tokens[tokens.len() - 2];
                let date = tokens[tokens.len() - 3];
                let size = tokens[2..tokens.len() - 3].join(" ");
                snapshots.push(serde_json::json!({
                    "id": tokens[0],
                    "tag": tokens[1],
                    "size": size,
                    "date": format!("{date} {time}"),
                    "clock": clock,
                }));
            }
        }
        Ok(snapshots)
    }
}

fn snapshot_action(configured_qemu: &str, disk_path: &str, flag: &str, tag: &str) -> Result<(), String> {
    let args = vec![
        "snapshot".to_owned(),
        flag.to_owned(),
        tag.to_owned(),
        disk_path.to_owned(),
    ];
    let output = run_qemu_img(configured_qemu, &args)?;
    if !output.success {
        return Err(format!("عملیات اسنپ‌شات ناموفق بود: {}", output.stderr));
    }
    Ok(())
}

pub fn snapshot_create(configured_qemu: &str, disk_path: &str, tag: &str) -> Result<(), String> {
    let tag = tag.trim();
    if tag.is_empty() {
        return Err("نام اسنپ‌شات را وارد کنید.".to_owned());
    }
    if tag.split_whitespace().count() != 1 {
        return Err("نام اسنپ‌شات باید یک کلمه و بدون فاصله باشد.".to_owned());
    }
    snapshot_action(configured_qemu, disk_path, "-c", tag)
}

// ------------------------------------------------------- v86 state snapshots

/// Folder where Android v86 machine states (RAM snapshots) are stored.
/// (Defined on every target: the JSON API routes exist on all platforms.)
pub fn v86_states_dir() -> PathBuf {
    data_dir().join("v86-states")
}

pub fn snapshot_restore(configured_qemu: &str, disk_path: &str, tag: &str) -> Result<(), String> {
    snapshot_action(configured_qemu, disk_path, "-a", tag.trim())
}

pub fn snapshot_delete(configured_qemu: &str, disk_path: &str, tag: &str) -> Result<(), String> {
    snapshot_action(configured_qemu, disk_path, "-d", tag.trim())
}

// ---------------------------------------------------------------- installer

pub fn is_valid_windows_installer_file(path: &Path) -> bool {
    is_valid_windows_installer(path)
}

pub fn installer_target_path() -> PathBuf {
    data_dir().join("downloads").join(QEMU_INSTALLER_NAME)
}

/// Download the QEMU Windows installer with SHA-512 verification, reporting
/// progress through the given closure. Returns the verified installer path.
pub fn download_qemu_installer(
    progress: &dyn Fn(u64, Option<u64>),
) -> Result<PathBuf, String> {
    let target = installer_target_path();
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("ساخت پوشهٔ دانلود ممکن نشد: {e}"))?;
    }

    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(30 * 60))
        .user_agent(concat!("PersianVM/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| format!("ساخت اتصال دانلود ناموفق بود: {e}"))?;
    let mut response = client
        .get(QEMU_INSTALLER_URL)
        .send()
        .and_then(|response| response.error_for_status())
        .map_err(|e| format!("دریافت فایل نصب ناموفق بود: {e}"))?;
    let total = response.content_length();
    let temporary = target.with_extension("exe.part");
    let mut file = File::create(&temporary).map_err(|e| format!("ساخت فایل دانلود ناموفق بود: {e}"))?;
    let mut received = 0_u64;
    let mut hasher = Sha512::new();
    let mut buffer = [0_u8; 64 * 1024];

    loop {
        let count = response
            .read(&mut buffer)
            .map_err(|e| format!("دانلود قطع شد: {e}"))?;
        if count == 0 {
            break;
        }
        file.write_all(&buffer[..count])
            .map_err(|e| format!("ذخیرهٔ فایل نصب ناموفق بود: {e}"))?;
        hasher.update(&buffer[..count]);
        received += count as u64;
        progress(received, total);
    }
    file.flush()
        .map_err(|e| format!("نهایی‌سازی فایل نصب ناموفق بود: {e}"))?;

    let mut signature = [0_u8; 2];
    let mut check = File::open(&temporary).map_err(|e| format!("بازخوانی فایل نصب ناموفق بود: {e}"))?;
    check
        .read_exact(&mut signature)
        .map_err(|e| format!("فایل نصب ناقص است: {e}"))?;
    if &signature != b"MZ" {
        let _ = fs::remove_file(&temporary);
        return Err("فایل دریافت‌شده یک فایل اجرایی معتبر ویندوز نیست؛ لینک یا پاسخ سرور را بررسی کن.".to_owned());
    }
    let digest = hasher.finalize();
    let digest_hex: String = digest
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    if digest_hex != QEMU_INSTALLER_SHA512 {
        let _ = fs::remove_file(&temporary);
        return Err("اعتبارسنجی SHA-512 فایل نصب QEMU ناموفق بود؛ فایل اجرا نشد.".to_owned());
    }
    if target.exists() {
        let _ = fs::remove_file(&target);
    }
    fs::rename(&temporary, &target)
        .map_err(|e| format!("انتقال فایل نصب به پوشهٔ نهایی ناموفق بود: {e}"))?;
    Ok(target)
}

/// Launch the downloaded installer in its normal visible mode.
pub fn launch_installer(path: &Path) -> Result<(), String> {
    Command::new(path)
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("اجرای نصاب QEMU ناموفق بود: {error}"))
}
