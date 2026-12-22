#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui::{self, Align, Color32, FontFamily, Layout, RichText, Stroke};
use arabic::{reshape as reshape_arabic, Direction as ArabicDirection};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha512};
use std::collections::HashMap;
use std::env;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{mpsc, Arc};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use unicode_bidi::{BidiInfo, Level};

const APP_NAME: &str = "PersianVM";
const APP_VERSION: &str = "0.1.5";
const QEMU_INSTALLER_URL: &str = "https://qemu.weilnetz.de/w64/qemu-w64-setup-20261213.exe";
const QEMU_INSTALLER_NAME: &str = "qemu-w64-setup-20261213.exe";
const QEMU_INSTALLER_SHA512: &str = "ab1bfb3038718415ca20fe1243ed5af6cd5aabd9a20884af003a2398361ce57a238e05377b80a1b0e077886bb26d8dbd162f40b9bd582b0c3b0f2b8cbca73bee";
const RUBIKA_CHANNEL_URL: &str = "https://rubika.ir/joinc/FIGEGEJF0FTUPDXZCERNFQWYSFWVGZYL";
const ACCENT: Color32 = Color32::from_rgb(124, 92, 255);
const ACCENT_SOFT: Color32 = Color32::from_rgb(53, 43, 91);
const BG: Color32 = Color32::from_rgb(13, 15, 22);
const PANEL: Color32 = Color32::from_rgb(21, 24, 34);
const PANEL_ALT: Color32 = Color32::from_rgb(27, 31, 43);
const GREEN: Color32 = Color32::from_rgb(54, 211, 153);
const RED: Color32 = Color32::from_rgb(248, 113, 113);
const MUTED: Color32 = Color32::from_rgb(153, 163, 184);

#[derive(Debug, Clone, Serialize, Deserialize)]
struct VmConfig {
    id: u64,
    name: String,
    os_type: String,
    memory_mb: u32,
    cpu_cores: u32,
    disk_path: String,
    disk_size_gb: u32,
    iso_path: Option<String>,
    acceleration: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct AppData {
    qemu_path: String,
    machines: Vec<VmConfig>,
}

#[derive(Default)]
struct VmDraft {
    name: String,
    os_type: String,
    memory_mb: u32,
    cpu_cores: u32,
    disk_size_gb: u32,
    disk_path: String,
    iso_path: String,
    acceleration: String,
}

impl VmDraft {
    fn fresh() -> Self {
        Self {
            name: "ماشین مجازی جدید".to_owned(),
            os_type: "Windows".to_owned(),
            memory_mb: 4096,
            cpu_cores: 2,
            disk_size_gb: 40,
            disk_path: String::new(),
            iso_path: String::new(),
            acceleration: "tcg".to_owned(),
        }
    }
}

struct RunningVm {
    child: Child,
    qmp_port: u16,
    paused: bool,
    log_path: PathBuf,
}

#[derive(Clone, Copy)]
enum VmAction {
    Start,
    PauseResume,
    Stop,
    Reset,
    OpenLog,
    EjectIso,
}

enum QemuSetupMessage {
    Progress(u64, Option<u64>),
    Finished(Result<PathBuf, String>),
    QemuDetected(PathBuf),
    DetectionTimedOut,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum QemuSetupState {
    Ready,
    Downloading,
    AwaitingInstall,
    Failed,
}

struct PersianVmApp {
    machines: Vec<VmConfig>,
    qemu_path: String,
    selected_id: Option<u64>,
    running: HashMap<u64, RunningVm>,
    show_create: bool,
    show_settings: bool,
    draft: VmDraft,
    delete_target: Option<u64>,
    status: String,
    status_error: bool,
    qemu_setup_state: QemuSetupState,
    qemu_setup_message: String,
    qemu_setup_received: u64,
    qemu_setup_total: Option<u64>,
    qemu_setup_rx: Option<mpsc::Receiver<QemuSetupMessage>>,
    qemu_installer_path: Option<PathBuf>,
}

fn is_valid_font_data(bytes: &[u8]) -> bool {
    if bytes.len() < 10_000 {
        return false;
    }
    bytes.get(0..4).map(|signature| {
        signature == &[0, 1, 0, 0][..]
            || signature == &b"OTTO"[..]
            || signature == &b"true"[..]
            || signature == &b"typ1"[..]
    }).unwrap_or(false)
}

fn contains_arabic_script(text: &str) -> bool {
    text.chars().any(|ch| matches!(
        ch as u32,
        0x0600..=0x06FF | 0x0750..=0x077F | 0x08A0..=0x08FF
            | 0xFB50..=0xFDFF | 0xFE70..=0xFEFF
    ))
}

fn rtl_line(text: &str) -> String {
    if text.is_ascii() || !contains_arabic_script(text) {
        return text.to_owned();
    }

    // Keep the text in logical order while selecting contextual Arabic/Persian
    // forms. Then run UAX #9 exactly once to create the visual order expected by
    // egui's left-to-right text painter. Using Direction::Logical is important:
    // a pre-reversed string followed by BiDi would be reordered a second time.
    let shaped = reshape_arabic(text, ArabicDirection::Logical);
    let bidi = BidiInfo::new(&shaped, Some(Level::rtl()));
    let mut visual = String::with_capacity(shaped.len());

    for paragraph in &bidi.paragraphs {
        visual.push_str(&bidi.reorder_line(paragraph, paragraph.range.clone()));
    }
    visual
}

fn rtl(text: &str) -> String {
    if text.is_ascii() || !contains_arabic_script(text) {
        return text.to_owned();
    }

    // Treat each line as an independent paragraph so a newline never causes
    // the order of multiple lines to be reversed.
    text.split('\n').map(rtl_line).collect::<Vec<_>>().join("\n")
}

fn data_dir() -> PathBuf {
    dirs::data_dir()
        .unwrap_or_else(|| env::current_dir().unwrap_or_else(|_| PathBuf::from(".")))
        .join(APP_NAME)
}

fn config_path() -> PathBuf {
    data_dir().join("config.json")
}

fn load_data() -> AppData {
    let path = config_path();
    match fs::read_to_string(path) {
        Ok(content) => serde_json::from_str(&content).unwrap_or_default(),
        Err(_) => AppData::default(),
    }
}

fn save_data(qemu_path: &str, machines: &[VmConfig]) -> Result<(), String> {
    let dir = data_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("ساخت پوشهٔ تنظیمات ناموفق بود: {e}"))?;
    let data = AppData {
        qemu_path: qemu_path.to_owned(),
        machines: machines.to_vec(),
    };
    let json = serde_json::to_string_pretty(&data)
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

fn configure_hidden(command: &mut Command) {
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
    let path_var = env::var_os("PATH")?;
    for folder in env::split_paths(&path_var) {
        let candidate = folder.join(executable);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn is_valid_windows_installer(path: &Path) -> bool {
    if fs::metadata(path).map(|metadata| metadata.len() < 1_000_000).unwrap_or(true) {
        return false;
    }
    let mut signature = [0_u8; 2];
    File::open(path)
        .and_then(|mut file| file.read_exact(&mut signature))
        .is_ok()
        && &signature == b"MZ"
}

fn expand_windows_environment_variables(value: &str) -> String {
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
        } else if let Some(expanded) = env::var_os(variable) {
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
            if let Ok(output) = Command::new("reg").args(["query", root, "/s", "/f", "QEMU"]).output() {
                let listing = String::from_utf8_lossy(&output.stdout);
                for key in listing.lines().filter(|line| line.trim_start().starts_with("HKEY_")) {
                    if let Ok(details) = Command::new("reg").args(["query", key.trim(), "/v", "InstallLocation"]).output() {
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
                            for candidate in [
                                base.join("qemu-system-x86_64.exe"),
                                base.join("bin").join("qemu-system-x86_64.exe"),
                            ] {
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

fn find_qemu_default() -> Option<PathBuf> {
    let mut folders = vec![
        PathBuf::from(r"C:\Program Files\qemu"),
        PathBuf::from(r"C:\Program Files\QEMU"),
        PathBuf::from(r"C:\QEMU"),
        PathBuf::from(r"D:\Program Files\qemu"),
        PathBuf::from(r"D:\Program Files\QEMU"),
        PathBuf::from(r"D:\QEMU"),
    ];
    for key in ["ProgramFiles", "ProgramW6432", "ProgramFiles(x86)"] {
        if let Some(base) = env::var_os(key) {
            let base_path = PathBuf::from(base);
            folders.push(base_path.join("qemu"));
            folders.push(base_path.join("QEMU"));
        }
    }
    let executable = if cfg!(windows) { "qemu-system-x86_64.exe" } else { "qemu-system-x86_64" };
    for folder in folders {
        for candidate in [folder.join(executable), folder.join("bin").join(executable)] {
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    find_qemu_from_registry()
        .or_else(|| find_in_path("qemu-system-x86_64.exe"))
        .or_else(|| find_in_path("qemu-system-x86_64"))
}

fn download_qemu_installer(sender: &mpsc::Sender<QemuSetupMessage>) -> Result<PathBuf, String> {
    let target = data_dir().join("downloads").join(QEMU_INSTALLER_NAME);
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("ساخت پوشهٔ دانلود ممکن نشد: {e}"))?;
    }

    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(30 * 60))
        .user_agent("PersianVM/0.1.5")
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
        let count = response.read(&mut buffer).map_err(|e| format!("دانلود قطع شد: {e}"))?;
        if count == 0 { break; }
        file.write_all(&buffer[..count]).map_err(|e| format!("ذخیرهٔ فایل نصب ناموفق بود: {e}"))?;
        hasher.update(&buffer[..count]);
        received += count as u64;
        let _ = sender.send(QemuSetupMessage::Progress(received, total));
    }
    file.flush().map_err(|e| format!("نهایی‌سازی فایل نصب ناموفق بود: {e}"))?;

    let mut signature = [0_u8; 2];
    let mut check = File::open(&temporary).map_err(|e| format!("بازخوانی فایل نصب ناموفق بود: {e}"))?;
    check.read_exact(&mut signature).map_err(|e| format!("فایل نصب ناقص است: {e}"))?;
    if &signature != b"MZ" {
        let _ = fs::remove_file(&temporary);
        return Err("فایل دریافت‌شده یک فایل اجرایی معتبر ویندوز نیست؛ لینک یا پاسخ سرور را بررسی کن.".to_owned());
    }
    let digest = hasher.finalize();
    let digest_hex = digest.iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<Vec<_>>()
        .join("");
    if digest_hex != QEMU_INSTALLER_SHA512 {
        let _ = fs::remove_file(&temporary);
        return Err("اعتبارسنجی SHA-512 فایل نصب QEMU ناموفق بود؛ فایل اجرا نشد.".to_owned());
    }
    if target.exists() { let _ = fs::remove_file(&target); }
    fs::rename(&temporary, &target).map_err(|e| format!("انتقال فایل نصب به پوشهٔ نهایی ناموفق بود: {e}"))?;
    Ok(target)
}

fn safe_filename(value: &str) -> String {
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

fn allocate_qmp_port() -> Result<u16, String> {
    let listener = TcpListener::bind(("127.0.0.1", 0))
        .map_err(|e| format!("اختصاص درگاه کنترل QEMU ناموفق بود: {e}"))?;
    let port = listener
        .local_addr()
        .map_err(|e| format!("خواندن درگاه QMP ناموفق بود: {e}"))?
        .port();
    drop(listener);
    Ok(port)
}

fn qmp_command(port: u16, command: &str) -> Result<(), String> {
    let address = format!("127.0.0.1:{port}");
    let socket = TcpStream::connect_timeout(
        &address
            .parse()
            .map_err(|e| format!("نشانی کنترل QEMU نامعتبر است: {e}"))?,
        Duration::from_secs(2),
    )
    .map_err(|e| format!("اتصال به پنل کنترل QEMU برقرار نشد: {e}"))?;

    socket
        .set_read_timeout(Some(Duration::from_secs(2)))
        .map_err(|e| e.to_string())?;
    socket
        .set_write_timeout(Some(Duration::from_secs(2)))
        .map_err(|e| e.to_string())?;

    let writer = socket
        .try_clone()
        .map_err(|e| format!("کپی اتصال QMP ناموفق بود: {e}"))?;
    let mut reader = BufReader::new(socket);
    let mut writer = writer;

    let mut greeting = String::new();
    reader
        .read_line(&mut greeting)
        .map_err(|e| format!("دریافت پیام آغازین QMP ناموفق بود: {e}"))?;
    if !greeting.contains("QMP") {
        return Err("پاسخ QMP معتبر نیست؛ احتمالاً ماشین هنوز آماده نشده است.".to_owned());
    }

    writer
        .write_all(b"{\"execute\":\"qmp_capabilities\"}\r\n")
        .map_err(|e| e.to_string())?;
    let mut capabilities_reply = String::new();
    reader
        .read_line(&mut capabilities_reply)
        .map_err(|e| format!("پاسخ فعال‌سازی QMP دریافت نشد: {e}"))?;
    if capabilities_reply.contains("\"error\"") {
        return Err(format!("QMP نتوانست فعال شود: {capabilities_reply}"));
    }

    let request = format!("{{\"execute\":\"{command}\"}}\r\n");
    writer
        .write_all(request.as_bytes())
        .map_err(|e| format!("ارسال فرمان به QEMU ناموفق بود: {e}"))?;

    let mut reply = String::new();
    match reader.read_line(&mut reply) {
        Ok(0) if command == "quit" => Ok(()),
        Ok(_) if reply.contains("\"error\"") => {
            Err(format!("QEMU فرمان را رد کرد: {reply}"))
        }
        Ok(_) => Ok(()),
        Err(_) if command == "quit" => Ok(()),
        Err(e) => Err(format!("دریافت پاسخ QEMU ناموفق بود: {e}")),
    }
}

impl PersianVmApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut style = (*cc.egui_ctx.style()).clone();
        style.visuals = egui::Visuals::dark();
        style.visuals.window_fill = PANEL;
        style.visuals.panel_fill = BG;
        style.visuals.extreme_bg_color = Color32::from_rgb(10, 12, 18);
        style.visuals.widgets.inactive.bg_fill = PANEL_ALT;
        style.visuals.widgets.hovered.bg_fill = ACCENT_SOFT;
        style.visuals.widgets.active.bg_fill = ACCENT;
        style.visuals.selection.bg_fill = ACCENT;
        style.visuals.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);
        style.spacing.item_spacing = egui::vec2(12.0, 11.0);
        style.spacing.button_padding = egui::vec2(14.0, 10.0);
        style.spacing.interact_size = egui::vec2(40.0, 36.0);
        style.text_styles.insert(egui::TextStyle::Body, egui::FontId::new(14.0, FontFamily::Proportional));
        style.text_styles.insert(egui::TextStyle::Button, egui::FontId::new(13.0, FontFamily::Proportional));
        style.text_styles.insert(egui::TextStyle::Heading, egui::FontId::new(22.0, FontFamily::Proportional));
        style.visuals.window_corner_radius = egui::CornerRadius::same(12);
        style.visuals.menu_corner_radius = egui::CornerRadius::same(10);
        style.visuals.widgets.inactive.corner_radius = egui::CornerRadius::same(8);
        style.visuals.widgets.hovered.corner_radius = egui::CornerRadius::same(8);
        style.visuals.widgets.active.corner_radius = egui::CornerRadius::same(8);
        cc.egui_ctx.set_style(style);

        let mut fonts = egui::FontDefinitions::default();
        // A valid Vazirmatn TTF is embedded by build.rs. Reject HTML/error pages
        // accidentally returned by download mirrors instead of registering them.
        let embedded_vazirmatn = include_bytes!(concat!(env!("OUT_DIR"), "/Vazirmatn-Regular.ttf"));
        let mut selected_font: Option<Vec<u8>> = if is_valid_font_data(embedded_vazirmatn) {
            Some(embedded_vazirmatn.to_vec())
        } else {
            None
        };

        #[cfg(windows)]
        {
            let windows_dir = env::var_os("WINDIR").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
            let fonts_dir = windows_dir.join("Fonts");
            let candidates = ["tahoma.ttf", "segoeui.ttf", "arial.ttf", "seguisym.ttf"];
            if selected_font.is_none() {
                selected_font = candidates.iter().map(|name| fonts_dir.join(name))
                    .find_map(|path| fs::read(path).ok().filter(|bytes| is_valid_font_data(bytes)));
            }
        }
        #[cfg(not(windows))]
        {
            let candidates = [
                PathBuf::from("/usr/share/fonts/truetype/noto/NotoSansArabic-Regular.ttf"),
                PathBuf::from("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"),
            ];
            if selected_font.is_none() {
                selected_font = candidates.into_iter()
                    .find_map(|path| fs::read(path).ok().filter(|bytes| is_valid_font_data(bytes)));
            }
        }

        if let Some(bytes) = selected_font {
            fonts.font_data.insert(
                "persianvm_rtl_font".to_owned(),
                Arc::new(egui::FontData::from_owned(bytes)),
            );
            fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "persianvm_rtl_font".to_owned());
            fonts.families.entry(FontFamily::Monospace).or_default().insert(0, "persianvm_rtl_font".to_owned());
        }        cc.egui_ctx.set_fonts(fonts);

        let data = load_data();
        let selected_id = data.machines.first().map(|vm| vm.id);
        let discovered_qemu = {
            let configured = PathBuf::from(data.qemu_path.trim());
            if configured.is_file() { Some(configured) } else { find_qemu_default() }
        };
        let mut app = Self {
            machines: data.machines,
            qemu_path: discovered_qemu.as_ref().map(|p| p.to_string_lossy().to_string()).unwrap_or(data.qemu_path),
            selected_id,
            running: HashMap::new(),
            show_create: false,
            show_settings: false,
            draft: VmDraft::fresh(),
            delete_target: None,
            status: "به PersianVM خوش آمدید؛ ماشین‌های مجازی خود را مدیریت کنید.".to_owned(),
            status_error: false,
            qemu_setup_state: if discovered_qemu.is_some() { QemuSetupState::Ready } else { QemuSetupState::Downloading },
            qemu_setup_message: String::new(),
            qemu_setup_received: 0,
            qemu_setup_total: None,
            qemu_setup_rx: None,
            qemu_installer_path: None,
        };
        if app.qemu_setup_state == QemuSetupState::Ready {
            app.qemu_setup_message = "موتور QEMU شناسایی شد.".to_owned();
        } else {
            #[cfg(windows)]
            app.start_qemu_setup();
            #[cfg(not(windows))]
            {
                app.qemu_setup_state = QemuSetupState::Failed;
                app.qemu_setup_message = "نصب خودکار QEMU فقط در نسخهٔ ویندوز فعال است.".to_owned();
            }
        }
        app
    }

    fn start_qemu_setup(&mut self) {
        if let Some(found) = find_qemu_default() {
            self.qemu_path = found.to_string_lossy().to_string();
            self.qemu_setup_state = QemuSetupState::Ready;
            self.qemu_setup_message = "موتور QEMU شناسایی شد.".to_owned();
            let _ = save_data(&self.qemu_path, &self.machines);
            return;
        }

        #[cfg(windows)]
        {
            let installer_path = data_dir().join("downloads").join(QEMU_INSTALLER_NAME);
            if is_valid_windows_installer(&installer_path) {
                self.launch_qemu_installer(installer_path);
                return;
            }

            let (tx, rx) = mpsc::channel();
            self.qemu_setup_rx = Some(rx);
            self.qemu_setup_state = QemuSetupState::Downloading;
            self.qemu_setup_message = "QEMU نصب نیست؛ دانلود خودکار آغاز شد…".to_owned();
            self.qemu_setup_received = 0;
            self.qemu_setup_total = None;

            thread::spawn(move || {
                let result = download_qemu_installer(&tx);
                let _ = tx.send(QemuSetupMessage::Finished(result));
            });
        }

        #[cfg(not(windows))]
        {
            self.qemu_setup_state = QemuSetupState::Failed;
            self.qemu_setup_message = "نصب خودکار این نسخه فقط برای ویندوز تنظیم شده است.".to_owned();
        }
    }

    fn launch_qemu_installer(&mut self, installer_path: PathBuf) {
        match Command::new(&installer_path).spawn() {
            Ok(_child) => {
                self.qemu_installer_path = Some(installer_path);
                self.qemu_setup_state = QemuSetupState::AwaitingInstall;
                self.qemu_setup_message = "نصاب QEMU اجرا شد؛ مراحل نصب را کامل کن. PersianVM پس از نصب، مسیر QEMU را خودکار پیدا می‌کند.".to_owned();
                let (tx, rx) = mpsc::channel();
                self.qemu_setup_rx = Some(rx);
                thread::spawn(move || {
                    // Registry scanning may be slow, so keep it off the UI thread.
                    for _ in 0..600 {
                        thread::sleep(Duration::from_secs(2));
                        if let Some(path) = find_qemu_default() {
                            let _ = tx.send(QemuSetupMessage::QemuDetected(path));
                            return;
                        }
                    }
                    let _ = tx.send(QemuSetupMessage::DetectionTimedOut);
                });
            }
            Err(error) => {
                self.qemu_setup_state = QemuSetupState::Failed;
                self.qemu_setup_message = format!("اجرای نصاب QEMU ناموفق بود: {error}");
                self.set_error(self.qemu_setup_message.clone());
            }
        }
    }

    fn poll_qemu_setup(&mut self) {
        let mut events = Vec::new();
        if let Some(receiver) = &self.qemu_setup_rx {
            loop {
                match receiver.try_recv() {
                    Ok(event) => events.push(event),
                    Err(mpsc::TryRecvError::Empty) | Err(mpsc::TryRecvError::Disconnected) => break,
                }
            }
        }

        for event in events {
            match event {
                QemuSetupMessage::Progress(received, total) => {
                    self.qemu_setup_received = received;
                    self.qemu_setup_total = total;
                }
                QemuSetupMessage::Finished(Ok(path)) => {
                    self.qemu_setup_rx = None;
                    self.qemu_setup_message = "دانلود کامل شد؛ در حال اجرای نصاب QEMU…".to_owned();
                    self.launch_qemu_installer(path);
                }
                QemuSetupMessage::Finished(Err(error)) => {
                    self.qemu_setup_rx = None;
                    self.qemu_setup_state = QemuSetupState::Failed;
                    self.qemu_setup_message = format!("دانلود QEMU ناموفق بود: {error}");
                    self.set_error(self.qemu_setup_message.clone());
                }
                QemuSetupMessage::QemuDetected(found) => {
                    self.qemu_setup_rx = None;
                    self.qemu_path = found.to_string_lossy().to_string();
                    self.qemu_setup_state = QemuSetupState::Ready;
                    self.qemu_setup_message = "QEMU با موفقیت شناسایی شد؛ آمادهٔ استفاده هستی.".to_owned();
                    let _ = save_data(&self.qemu_path, &self.machines);
                    self.status = self.qemu_setup_message.clone();
                    self.status_error = false;
                }
                QemuSetupMessage::DetectionTimedOut => {
                    self.qemu_setup_rx = None;
                    if self.qemu_setup_state != QemuSetupState::Ready {
                        self.qemu_setup_state = QemuSetupState::Failed;
                        self.qemu_setup_message = "در این مدت QEMU شناسایی نشد؛ نصب را کامل کن یا مسیر فایل اجرایی را در تنظیمات انتخاب کن.".to_owned();
                    }
                }
            }
        }
    }

    fn draw_qemu_setup_panel(&mut self, ui: &mut egui::Ui) {
        if self.qemu_setup_state == QemuSetupState::Ready {
            return;
        }
        egui::Frame::default()
            .fill(Color32::from_rgb(32, 29, 48))
            .stroke(Stroke::new(1.0_f32, ACCENT))
            .inner_margin(egui::Margin::same(14))
            .corner_radius(egui::CornerRadius::same(12))
            .show(ui, |ui| {
                ui.with_layout(Layout::top_down(Align::Max), |ui| {
                    ui.label(RichText::new(rtl("راه‌اندازی موتور QEMU")).size(16.0).strong().color(Color32::WHITE));
                    ui.label(RichText::new(rtl(&self.qemu_setup_message)).size(11.0).color(MUTED));
                    if self.qemu_setup_state == QemuSetupState::Downloading {
                        if let Some(total) = self.qemu_setup_total.filter(|value| *value > 0) {
                            let ratio = (self.qemu_setup_received as f32 / total as f32).clamp(0.0, 1.0);
                            ui.add(egui::ProgressBar::new(ratio).show_percentage());
                            ui.label(RichText::new(format!("{:.1} / {:.1} MB", self.qemu_setup_received as f64 / 1_048_576.0, total as f64 / 1_048_576.0)).size(10.0).color(MUTED));
                        } else {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label(RichText::new(rtl("در حال دریافت فایل نصب QEMU…")).size(10.0).color(MUTED));
                            });
                        }
                    } else if self.qemu_setup_state == QemuSetupState::AwaitingInstall {
                        ui.horizontal(|ui| {
                            if let Some(path) = self.qemu_installer_path.clone() {
                                if ui.button(rtl("اجرای دوبارهٔ نصاب")).clicked() {
                                    self.launch_qemu_installer(path);
                                }
                            }
                            ui.label(RichText::new(rtl("پس از پایان نصب، برنامه به‌صورت خودکار QEMU را شناسایی می‌کند.")).size(10.0).color(MUTED));
                        });
                    } else if self.qemu_setup_state == QemuSetupState::Failed {
                        if ui.add(egui::Button::new(RichText::new(rtl("تلاش دوباره برای دانلود و نصب")).strong()).fill(ACCENT)).clicked() {
                            self.qemu_setup_rx = None;
                            self.start_qemu_setup();
                        }
                    }
                });
            });
        ui.add_space(14.0);
    }

    fn persist(&mut self) {
        match save_data(&self.qemu_path, &self.machines) {
            Ok(()) => {
                self.status = "تنظیمات با موفقیت ذخیره شد.".to_owned();
                self.status_error = false;
            }
            Err(error) => self.set_error(error),
        }
    }

    fn set_error(&mut self, message: String) {
        self.status = message;
        self.status_error = true;
    }

    fn resolve_qemu(&self) -> Option<PathBuf> {
        if !self.qemu_path.trim().is_empty() {
            let explicit = PathBuf::from(self.qemu_path.trim());
            if explicit.is_file() {
                return Some(explicit);
            }
        }
        find_qemu_default()
    }

    fn resolve_qemu_img(&self) -> Option<PathBuf> {
        if let Some(qemu) = self.resolve_qemu() {
            if let Some(parent) = qemu.parent() {
                let sibling = parent.join(if cfg!(windows) {
                    "qemu-img.exe"
                } else {
                    "qemu-img"
                });
                if sibling.is_file() {
                    return Some(sibling);
                }
            }
        }
        find_in_path(if cfg!(windows) { "qemu-img.exe" } else { "qemu-img" })
    }

    fn create_vm(&mut self) {
        let name = self.draft.name.trim();
        if name.is_empty() {
            self.set_error("نام ماشین مجازی را وارد کنید.".to_owned());
            return;
        }
        if self.draft.disk_path.trim().is_empty() {
            self.set_error("مسیر فایل دیسک مجازی را انتخاب کنید.".to_owned());
            return;
        }
        if self.draft.memory_mb < 512 || self.draft.cpu_cores == 0 || self.draft.disk_size_gb == 0 {
            self.set_error("مقادیر RAM، پردازنده و دیسک باید معتبر باشند.".to_owned());
            return;
        }

        let disk = PathBuf::from(self.draft.disk_path.trim());
        if !disk.exists() {
            let Some(qemu_img) = self.resolve_qemu_img() else {
                self.set_error(
                    "qemu-img پیدا نشد. ابتدا QEMU را نصب کنید یا مسیر qemu-system-x86_64.exe را در تنظیمات مشخص کنید."
                        .to_owned(),
                );
                return;
            };
            if let Some(parent) = disk.parent() {
                if let Err(error) = fs::create_dir_all(parent) {
                    self.set_error(format!("ساخت پوشهٔ دیسک ناموفق بود: {error}"));
                    return;
                }
            }
            let mut command = Command::new(qemu_img);
            command
                .arg("create")
                .arg("-f")
                .arg("qcow2")
                .arg(&disk)
                .arg(format!("{}G", self.draft.disk_size_gb));
            configure_hidden(&mut command);
            match command.output() {
                Ok(output) if output.status.success() => {}
                Ok(output) => {
                    let detail = String::from_utf8_lossy(&output.stderr).trim().to_owned();
                    self.set_error(format!("ساخت دیسک QCOW2 ناموفق بود: {detail}"));
                    return;
                }
                Err(error) => {
                    self.set_error(format!("اجرای qemu-img ناموفق بود: {error}"));
                    return;
                }
            }
        }

        let mut id = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;
        while self.machines.iter().any(|machine| machine.id == id) {
            id = id.saturating_add(1);
        }
        let iso_path = if self.draft.iso_path.trim().is_empty() {
            None
        } else {
            Some(self.draft.iso_path.trim().to_owned())
        };
        let vm = VmConfig {
            id,
            name: name.to_owned(),
            os_type: self.draft.os_type.clone(),
            memory_mb: self.draft.memory_mb,
            cpu_cores: self.draft.cpu_cores,
            disk_path: disk.to_string_lossy().to_string(),
            disk_size_gb: self.draft.disk_size_gb,
            iso_path,
            acceleration: self.draft.acceleration.clone(),
        };
        self.machines.push(vm);
        self.selected_id = Some(id);
        self.show_create = false;
        self.draft = VmDraft::fresh();
        self.persist();
        if !self.status_error {
            self.status = "ماشین مجازی ساخته شد و آمادهٔ اجراست.".to_owned();
        }
    }

    fn start_vm(&mut self, id: u64) {
        if self.running.contains_key(&id) {
            return;
        }
        let Some(vm) = self.machines.iter().find(|vm| vm.id == id).cloned() else {
            return;
        };
        let Some(qemu) = self.resolve_qemu() else {
            self.set_error(
                "QEMU پیدا نشد. از بخش تنظیمات مسیر qemu-system-x86_64.exe را انتخاب کنید."
                    .to_owned(),
            );
            return;
        };
        if !Path::new(&vm.disk_path).is_file() {
            self.set_error("فایل دیسک ماشین پیدا نشد؛ مسیر دیسک را بررسی کنید.".to_owned());
            return;
        }
        if let Some(iso) = &vm.iso_path {
            if !Path::new(iso).is_file() {
                self.set_error("فایل ISO انتخاب‌شده پیدا نشد؛ مسیر ISO را بررسی کنید.".to_owned());
                return;
            }
        }

        let port = match allocate_qmp_port() {
            Ok(port) => port,
            Err(error) => {
                self.set_error(error);
                return;
            }
        };
        let logs_dir = data_dir().join("logs");
        if let Err(error) = fs::create_dir_all(&logs_dir) {
            self.set_error(format!("ساخت پوشهٔ گزارش‌ها ناموفق بود: {error}"));
            return;
        }
        let log_path = logs_dir.join(format!("{}-{}.log", safe_filename(&vm.name), vm.id));
        let log_file = match File::create(&log_path) {
            Ok(file) => file,
            Err(error) => {
                self.set_error(format!("ساخت فایل گزارش ناموفق بود: {error}"));
                return;
            }
        };
        let stderr_file = match log_file.try_clone() {
            Ok(file) => file,
            Err(error) => {
                self.set_error(format!("آماده‌سازی گزارش QEMU ناموفق بود: {error}"));
                return;
            }
        };

        let disk_argument = format!(
            "file={},format=qcow2,if=virtio",
            vm.disk_path.replace('\\', "/")
        );
        let mut command = Command::new(&qemu);
        command
            .arg("-name")
            .arg(&vm.name)
            .arg("-machine")
            .arg("q35")
            .arg("-accel")
            .arg(&vm.acceleration)
            .arg("-m")
            .arg(vm.memory_mb.to_string())
            .arg("-smp")
            .arg(vm.cpu_cores.to_string())
            .arg("-drive")
            .arg(disk_argument)
            .arg("-vga")
            .arg("std")
            .arg("-device")
            .arg("qemu-xhci")
            .arg("-device")
            .arg("usb-tablet")
            .arg("-netdev")
            .arg("user,id=net0")
            .arg("-device")
            .arg("e1000,netdev=net0")
            .arg("-monitor")
            .arg("none")
            .arg("-serial")
            .arg("none")
            .arg("-qmp")
            .arg(format!("tcp:127.0.0.1:{port},server=on,wait=off"));

        if let Some(iso) = &vm.iso_path {
            command
                .arg("-cdrom")
                .arg(iso)
                .arg("-boot")
                .arg("order=d");
        } else {
            command.arg("-boot").arg("order=c");
        }

        command
            .stdin(Stdio::null())
            .stdout(Stdio::from(log_file))
            .stderr(Stdio::from(stderr_file));
        configure_hidden(&mut command);

        match command.spawn() {
            Ok(child) => {
                self.running.insert(
                    id,
                    RunningVm {
                        child,
                        qmp_port: port,
                        paused: false,
                        log_path,
                    },
                );
                self.status = format!("ماشین «{}» اجرا شد. پنجرهٔ QEMU را بررسی کنید.", vm.name);
                self.status_error = false;
            }
            Err(error) => self.set_error(format!("اجرای QEMU ناموفق بود: {error}")),
        }
    }

    fn perform_action(&mut self, id: u64, action: VmAction) {
        match action {
            VmAction::Start => self.start_vm(id),
            VmAction::PauseResume => {
                let Some(runtime) = self.running.get_mut(&id) else {
                    return;
                };
                let command = if runtime.paused { "cont" } else { "stop" };
                match qmp_command(runtime.qmp_port, command) {
                    Ok(()) => {
                        runtime.paused = !runtime.paused;
                        self.status = if runtime.paused {
                            "ماشین مجازی متوقف موقت شد.".to_owned()
                        } else {
                            "اجرای ماشین مجازی ادامه پیدا کرد.".to_owned()
                        };
                        self.status_error = false;
                    }
                    Err(error) => self.set_error(error),
                }
            }
            VmAction::Stop => {
                if let Some(runtime) = self.running.get_mut(&id) {
                    match qmp_command(runtime.qmp_port, "quit") {
                        Ok(()) => {
                            self.status = "فرمان خاموش‌کردن امن به QEMU ارسال شد.".to_owned();
                            self.status_error = false;
                        }
                        Err(error) => {
                            // If QMP is unavailable, fall back to terminating the QEMU process.
                            let _ = runtime.child.kill();
                            self.set_error(format!("کنترل امن QEMU در دسترس نبود؛ پردازش متوقف شد. {error}"));
                        }
                    }
                }
            }
            VmAction::Reset => {
                if let Some(runtime) = self.running.get(&id) {
                    match qmp_command(runtime.qmp_port, "system_reset") {
                        Ok(()) => {
                            self.status = "ماشین مجازی راه‌اندازی مجدد شد.".to_owned();
                            self.status_error = false;
                        }
                        Err(error) => self.set_error(error),
                    }
                }
            }
            VmAction::EjectIso => {
                if let Some(vm) = self.machines.iter_mut().find(|vm| vm.id == id) {
                    vm.iso_path = None;
                }
                match save_data(&self.qemu_path, &self.machines) {
                    Ok(()) => {
                        self.status = "فایل ISO جدا شد؛ بوت بعدی از روی دیسک مجازی انجام می‌شود.".to_owned();
                        self.status_error = false;
                    }
                    Err(error) => self.set_error(error),
                }
            }
            VmAction::OpenLog => {
                if let Some(runtime) = self.running.get(&id) {
                    open_file(&runtime.log_path);
                } else if let Some(vm) = self.machines.iter().find(|vm| vm.id == id) {
                    let path = data_dir()
                        .join("logs")
                        .join(format!("{}-{}.log", safe_filename(&vm.name), vm.id));
                    if path.exists() {
                        open_file(&path);
                    } else {
                        self.set_error("هنوز گزارشی برای این ماشین ساخته نشده است.".to_owned());
                    }
                }
            }
        }
    }

    fn poll_processes(&mut self) {
        let mut finished = Vec::new();
        for (id, runtime) in self.running.iter_mut() {
            match runtime.child.try_wait() {
                Ok(Some(_)) | Err(_) => finished.push(*id),
                Ok(None) => {}
            }
        }
        for id in finished {
            self.running.remove(&id);
            self.status = "پردازش QEMU بسته شد. برای جزئیات، گزارش ماشین را ببینید.".to_owned();
            self.status_error = false;
        }
    }

    fn remove_vm(&mut self, id: u64) {
        if self.running.contains_key(&id) {
            self.set_error("ابتدا ماشین مجازی را خاموش کنید.".to_owned());
            return;
        }
        self.machines.retain(|vm| vm.id != id);
        if self.selected_id == Some(id) {
            self.selected_id = self.machines.first().map(|vm| vm.id);
        }
        self.delete_target = None;
        self.persist();
        if !self.status_error {
            self.status = "پروفایل ماشین حذف شد؛ فایل دیسک آن دست‌نخورده باقی ماند.".to_owned();
        }
    }

    fn draw_header(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("channel_banner")
            .frame(
                egui::Frame::default()
                    .fill(Color32::from_rgb(42, 34, 72))
                    .inner_margin(egui::Margin::symmetric(18, 7)),
            )
            .show(ctx, |ui| {
                ui.set_min_height(28.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new("●").color(Color32::from_rgb(255, 92, 132)).size(10.0));
                    ui.label(
                        RichText::new(rtl("کانال اطلاع‌رسانی ما در روبیکا:"))
                            .size(11.0)
                            .strong()
                            .color(Color32::WHITE),
                    );
                    ui.hyperlink_to(
                        RichText::new("ورود به کانال روبیکا")
                            .size(11.0)
                            .color(Color32::from_rgb(196, 181, 253)),
                        RUBIKA_CHANNEL_URL,
                    );
                });
            });

        egui::TopBottomPanel::top("header")
            .frame(
                egui::Frame::default()
                    .fill(PANEL)
                    .inner_margin(egui::Margin::symmetric(20, 13)),
            )
            .show(ctx, |ui| {
                ui.set_min_height(76.0);
                // Split the header into two independent columns. This avoids
                // nested full-width layouts competing for the same horizontal
                // space (the old layout caused the buttons to cover the logo).
                ui.columns(2, |columns| {
                    columns[0].with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 9.0;
                        if ui
                            .add(
                                egui::Button::new(RichText::new(rtl("＋ ماشین جدید")).strong())
                                    .fill(ACCENT)
                                    .min_size(egui::vec2(128.0, 40.0)),
                            )
                            .clicked()
                        {
                            self.draft = VmDraft::fresh();
                            self.show_create = true;
                        }
                        if ui
                            .add(
                                egui::Button::new(rtl("تنظیمات ⚙"))
                                    .min_size(egui::vec2(104.0, 40.0)),
                            )
                            .clicked()
                        {
                            self.show_settings = true;
                        }
                    });

                    columns[1].with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        ui.label(RichText::new("◈").size(31.0).color(ACCENT));
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(APP_NAME)
                                    .size(24.0)
                                    .strong()
                                    .color(Color32::WHITE),
                            );
                            ui.label(
                                RichText::new(format!("QEMU VIRTUALIZATION STUDIO  ·  v{APP_VERSION}"))
                                    .size(9.0)
                                    .color(MUTED),
                            );
                        });
                    });
                });
            });
    }

    fn draw_machine_sidebar(&mut self, ctx: &egui::Context) {
        egui::SidePanel::right("machine_sidebar")
            .resizable(true)
            .default_width(270.0)
            .min_width(210.0)
            .frame(egui::Frame::default().fill(PANEL).inner_margin(egui::Margin::same(14)))
            .show(ctx, |ui| {
                ui.with_layout(Layout::top_down(Align::Max), |ui| {
                    ui.label(RichText::new(rtl("کتابخانهٔ ماشین‌ها")).size(16.0).strong());
                    ui.label(RichText::new(rtl(&format!("{} ماشین ثبت‌شده", self.machines.len()))).size(11.0).color(MUTED));
                });
                ui.add_space(12.0);
                egui::ScrollArea::vertical()
                    .id_salt("machine_library_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if self.machines.is_empty() {
                            egui::Frame::default().fill(PANEL_ALT)
                                .inner_margin(egui::Margin::same(12))
                                .corner_radius(egui::CornerRadius::same(10))
                                .show(ui, |ui| {
                                    ui.label(RichText::new(rtl("هنوز ماشینی نساخته‌ای.")).color(MUTED));
                                    ui.label(RichText::new(rtl("از دکمهٔ ماشین جدید شروع کن.")).size(11.0).color(MUTED));
                                });
                        }
                        let machines = self.machines.clone();
                        for vm in machines {
                            let is_running = self.running.contains_key(&vm.id);
                            let is_paused = self.running.get(&vm.id).map(|runtime| runtime.paused).unwrap_or(false);
                            let selected = self.selected_id == Some(vm.id);
                            let dot = if is_paused { "Ⅱ" } else if is_running { "●" } else { "○" };
                            let color = if is_running { GREEN } else { MUTED };
                            let frame_fill = if selected { ACCENT_SOFT } else { PANEL_ALT };
                            let response = egui::Frame::default()
                                .fill(frame_fill)
                                .stroke(Stroke::new(if selected { 1.2_f32 } else { 0.5_f32 }, if selected { ACCENT } else { Color32::from_rgb(48, 54, 72) }))
                                .corner_radius(egui::CornerRadius::same(10))
                                .inner_margin(egui::Margin::symmetric(10, 10))
                                .show(ui, |ui| {
                                    ui.set_min_width(ui.available_width());
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        ui.label(RichText::new(dot).color(color).size(15.0));
                                        ui.vertical(|ui| {
                                            ui.label(RichText::new(rtl(&vm.name)).strong());
                                            ui.label(RichText::new(rtl(&format!("{} · {} MB RAM", vm.os_type, vm.memory_mb))).size(10.0).color(MUTED));
                                        });
                                    });
                                });
                            if ui.interact(response.response.rect, ui.id().with(vm.id), egui::Sense::click()).clicked() {
                                self.selected_id = Some(vm.id);
                            }
                            ui.add_space(7.0);
                        }
                    });
                ui.separator();
                ui.with_layout(Layout::bottom_up(Align::Center), |ui| {
                    ui.label(RichText::new("PERSIANVM  •  QEMU FRONTEND").size(9.0).color(MUTED));
                });
            });
    }

    fn draw_vm_cards(&mut self, ui: &mut egui::Ui) {
        ui.with_layout(Layout::top_down(Align::Max), |ui| {
            ui.label(RichText::new(rtl("ماشین‌های من")).size(17.0).strong());
            ui.label(RichText::new(rtl("همهٔ ماشین‌های ذخیره‌شده در این فهرست نمایش داده می‌شوند.")).size(11.0).color(MUTED));
        });
        ui.add_space(9.0);

        let machines = self.machines.clone();
        for vm in machines {
            let is_running = self.running.contains_key(&vm.id);
            let is_paused = self.running.get(&vm.id).map(|runtime| runtime.paused).unwrap_or(false);
            let selected = self.selected_id == Some(vm.id);
            let (state, state_color) = if is_paused {
                ("مکث‌شده", Color32::from_rgb(250, 204, 21))
            } else if is_running {
                ("در حال اجرا", GREEN)
            } else {
                ("خاموش", MUTED)
            };
            let fill = if selected { ACCENT_SOFT } else { PANEL };
            let frame = egui::Frame::default()
                .fill(fill)
                .stroke(Stroke::new(if selected { 1.5_f32 } else { 0.7_f32 }, if selected { ACCENT } else { Color32::from_rgb(45, 51, 69) }))
                .corner_radius(egui::CornerRadius::same(12))
                .inner_margin(egui::Margin::symmetric(14, 11))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.set_min_height(64.0);
                    ui.columns(2, |columns| {
                        columns[0].with_layout(Layout::left_to_right(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 12.0;
                            ui.label(RichText::new("◈").size(27.0).color(ACCENT));
                            ui.vertical(|ui| {
                                ui.label(RichText::new(rtl(&vm.name)).strong().size(15.0));
                                ui.label(
                                    RichText::new(rtl(&format!("{}  ·  {} هستهٔ پردازنده  ·  {} مگابایت RAM", vm.os_type, vm.cpu_cores, vm.memory_mb)))
                                        .size(10.5)
                                        .color(MUTED),
                                );
                            });
                        });
                        columns[1].with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 9.0;
                            egui::Frame::default()
                                .fill(Color32::from_rgba_unmultiplied(state_color.r(), state_color.g(), state_color.b(), 28))
                                .corner_radius(egui::CornerRadius::same(8))
                                .inner_margin(egui::Margin::symmetric(9, 6))
                                .show(ui, |ui| {
                                    ui.label(RichText::new(rtl(state)).size(10.0).color(state_color).strong());
                                });
                            if ui
                                .add(egui::Button::new(rtl(if selected { "انتخاب‌شده" } else { "جزئیات" }))
                                    .min_size(egui::vec2(84.0, 34.0)))
                                .clicked()
                            {
                                self.selected_id = Some(vm.id);
                            }
                        });
                    });
                });
            if ui.interact(frame.response.rect, ui.id().with(("vm-row", vm.id)), egui::Sense::click()).clicked() {
                self.selected_id = Some(vm.id);
            }
            ui.add_space(7.0);
        }
    }

    fn draw_dashboard(&mut self, ctx: &egui::Context) {
        let selected = self
            .selected_id
            .and_then(|id| self.machines.iter().find(|vm| vm.id == id).cloned());
        egui::CentralPanel::default()
            .frame(egui::Frame::default().fill(BG).inner_margin(egui::Margin::same(20)))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("dashboard_vertical_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.with_layout(Layout::top_down(Align::Max), |ui| {
                            ui.label(RichText::new(rtl("مرکز مدیریت ماشین مجازی")).size(23.0).strong());
                            ui.label(RichText::new(rtl("محیطی یکپارچه برای ساخت، اجرا و کنترل ماشین‌های QEMU")).size(12.0).color(MUTED));
                        });
                        ui.add_space(15.0);
                        ui.horizontal_wrapped(|ui| {
                            self.stat_card(ui, "ماشین‌ها", self.machines.len().to_string(), "پروفایل ذخیره‌شده", ACCENT);
                            self.stat_card(ui, "در حال اجرا", self.running.len().to_string(), "پردازش فعال QEMU", GREEN);
                            let qemu_status = if self.resolve_qemu().is_some() { "متصل" } else { "در انتظار نصب" };
                            let qemu_color = if self.resolve_qemu().is_some() { GREEN } else { RED };
                            self.stat_card(ui, "موتور QEMU", qemu_status.to_owned(), "مسیر اجرایی", qemu_color);
                        });
                        ui.add_space(14.0);
                        self.draw_qemu_setup_panel(ui);

                        if self.machines.is_empty() {
                            egui::Frame::default()
                                .fill(PANEL)
                                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(46, 50, 68)))
                                .corner_radius(egui::CornerRadius::same(14))
                                .inner_margin(egui::Margin::same(24))
                                .show(ui, |ui| {
                                    ui.set_min_height(220.0);
                                    ui.vertical_centered(|ui| {
                                        ui.add_space(18.0);
                                        ui.label(RichText::new("◈").size(48.0).color(ACCENT));
                                        ui.label(RichText::new(rtl("هنوز ماشین مجازی‌ای وجود ندارد")).size(20.0).strong());
                                        ui.label(RichText::new(rtl("اولین ماشینت را بساز و سیستم‌عامل موردنظرت را نصب کن.")).color(MUTED));
                                        ui.add_space(10.0);
                                        if ui.add(egui::Button::new(RichText::new(rtl("＋ ساخت اولین ماشین")).strong()).fill(ACCENT)).clicked() {
                                            self.draft = VmDraft::fresh();
                                            self.show_create = true;
                                        }
                                    });
                                });
                        } else {
                            self.draw_vm_cards(ui);
                            if let Some(vm) = selected {
                                ui.separator();
                                ui.label(RichText::new(rtl("جزئیات ماشین انتخاب‌شده")).size(16.0).strong());
                                self.draw_selected_vm(ui, &vm);
                            }
                        }

                        ui.add_space(15.0);
                        let status_color = if self.status_error { RED } else { MUTED };
                        egui::Frame::default()
                            .fill(PANEL)
                            .corner_radius(egui::CornerRadius::same(9))
                            .inner_margin(egui::Margin::symmetric(12, 9))
                            .show(ui, |ui| {
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.label(RichText::new("●").color(status_color));
                                    ui.label(RichText::new(rtl(&self.status)).size(11.0).color(status_color));
                                });
                            });
                    });
            });
    }

    fn stat_card(&self, ui: &mut egui::Ui, title: &str, value: String, caption: &str, color: Color32) {
        egui::Frame::default()
            .fill(PANEL)
            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(43, 48, 65)))
            .inner_margin(egui::Margin::symmetric(14, 12))
            .show(ui, |ui| {
                ui.set_min_width(145.0);
                ui.label(RichText::new(rtl(title)).size(11.0).color(MUTED));
                ui.label(RichText::new(value).size(23.0).strong().color(color));
                ui.label(RichText::new(rtl(caption)).size(10.0).color(MUTED));
            });
    }

    fn draw_selected_vm(&mut self, ui: &mut egui::Ui, vm: &VmConfig) {
        let runtime = self.running.get(&vm.id);
        let is_running = runtime.is_some();
        let is_paused = runtime.map(|r| r.paused).unwrap_or(false);
        let mut pending_action: Option<VmAction> = None;
        egui::Frame::group(ui.style())
            .fill(PANEL)
            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(48, 53, 72)))
            .show(ui, |ui| {
                ui.set_min_height(300.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new("▣").size(36.0).color(ACCENT));
                    ui.vertical(|ui| {
                        ui.label(RichText::new(rtl(&vm.name)).size(21.0).strong());
                        ui.label(RichText::new(rtl(&format!("{}  •  ID: {}", vm.os_type, vm.id))).size(10.0).color(MUTED));
                    });
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        let (state_text, state_color) = if is_paused {
                            ("مکث‌شده", Color32::from_rgb(250, 204, 21))
                        } else if is_running {
                            ("در حال اجرا", GREEN)
                        } else {
                            ("خاموش", MUTED)
                        };
                        ui.label(RichText::new(format!("●  {}", rtl(state_text))).color(state_color).strong());
                    });
                });
                ui.separator();
                ui.columns(2, |columns| {
                    columns[0].label(RichText::new(rtl("منابع سخت‌افزاری")).strong());
                    columns[0].add_space(5.0);
                    info_line(&mut columns[0], "پردازنده", &format!("{} هسته", vm.cpu_cores));
                    info_line(&mut columns[0], "حافظه RAM", &format!("{} MB", vm.memory_mb));
                    info_line(&mut columns[0], "شتاب‌دهنده", if vm.acceleration == "whpx" { "WHPX" } else { "TCG" });
                    info_line(&mut columns[1], "دیسک مجازی", &format!("{} GB · QCOW2", vm.disk_size_gb));
                    info_line(&mut columns[1], "سیستم‌عامل", &vm.os_type);
                    let iso_name = vm
                        .iso_path
                        .as_ref()
                        .and_then(|path| Path::new(path).file_name())
                        .and_then(|name| name.to_str())
                        .unwrap_or("انتخاب نشده");
                    info_line(&mut columns[1], "فایل ISO", iso_name);
                });
                ui.add_space(12.0);
                ui.separator();
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if !is_running {
                        if ui.add(egui::Button::new(RichText::new(rtl("▶  شروع ماشین")).strong()).fill(GREEN)).clicked() {
                            pending_action = Some(VmAction::Start);
                        }
                    } else {
                        let pause_label = if is_paused { "▶ ادامه" } else { "Ⅱ مکث" };
                        if ui.button(rtl(pause_label)).clicked() {
                            pending_action = Some(VmAction::PauseResume);
                        }
                        if ui.button(rtl("↻ راه‌اندازی مجدد")).clicked() {
                            pending_action = Some(VmAction::Reset);
                        }
                        if ui.add(egui::Button::new(rtl("■ خاموش‌کردن")).fill(Color32::from_rgb(125, 42, 55))).clicked() {
                            pending_action = Some(VmAction::Stop);
                        }
                    }
                    if !is_running && vm.iso_path.is_some() && ui.button(rtl("⏏ جدا کردن ISO")).clicked() {
                        pending_action = Some(VmAction::EjectIso);
                    }
                    if ui.button(rtl("▤ گزارش اجرا")).clicked() {
                        pending_action = Some(VmAction::OpenLog);
                    }
                    if !is_running && ui.button(rtl("حذف پروفایل")).clicked() {
                        self.delete_target = Some(vm.id);
                    }
                });
            });
        if let Some(action) = pending_action {
            self.perform_action(vm.id, action);
        }
    }

    fn draw_create_dialog(&mut self, ctx: &egui::Context) {
        if !self.show_create {
            return;
        }
        egui::Window::new(rtl("ساخت ماشین مجازی جدید"))
            .open(&mut self.show_create)
            .collapsible(false)
            .resizable(true)
            .default_width(560.0)
            .max_height(ctx.screen_rect().height() * 0.82)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("create_vm_dialog_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                ui.label(RichText::new(rtl("مشخصات پایه")).strong().color(ACCENT));
                ui.horizontal(|ui| {
                    ui.label(rtl("نام ماشین"));
                    ui.add(egui::TextEdit::singleline(&mut self.draft.name).desired_width(350.0).horizontal_align(egui::Align::Max));
                });
                ui.horizontal(|ui| {
                    ui.label(rtl("نوع سیستم‌عامل"));
                    egui::ComboBox::from_id_salt("os_type")
                        .selected_text(&self.draft.os_type)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.draft.os_type, "Windows".to_owned(), "Windows");
                            ui.selectable_value(&mut self.draft.os_type, "Linux".to_owned(), "Linux");
                            ui.selectable_value(&mut self.draft.os_type, "Other".to_owned(), "Other");
                        });
                });
                ui.separator();
                ui.label(RichText::new(rtl("منابع سخت‌افزاری مجازی")).strong().color(ACCENT));
                ui.horizontal(|ui| {
                    ui.label(rtl("حافظه RAM"));
                    ui.add(egui::Slider::new(&mut self.draft.memory_mb, 512..=32768).step_by(512.0).suffix(" MB"));
                });
                ui.horizontal(|ui| {
                    ui.label(rtl("هسته‌های CPU"));
                    ui.add(egui::Slider::new(&mut self.draft.cpu_cores, 1..=16));
                });
                ui.horizontal(|ui| {
                    ui.label(rtl("اندازه دیسک"));
                    ui.add(egui::Slider::new(&mut self.draft.disk_size_gb, 8..=512).suffix(" GB"));
                });
                ui.horizontal(|ui| {
                    ui.label(rtl("شتاب‌دهنده"));
                    egui::ComboBox::from_id_salt("acceleration")
                        .selected_text(rtl(if self.draft.acceleration == "whpx" { "WHPX · سخت‌افزاری" } else { "TCG · سازگار" }))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.draft.acceleration, "tcg".to_owned(), rtl("TCG · سازگارتر، کندتر"));
                            ui.selectable_value(&mut self.draft.acceleration, "whpx".to_owned(), rtl("WHPX · شتاب سخت‌افزاری ویندوز"));
                        });
                });
                ui.separator();
                ui.label(RichText::new(rtl("فایل‌های ماشین")).strong().color(ACCENT));
                ui.horizontal(|ui| {
                    ui.label(rtl("دیسک QCOW2"));
                    let display = if self.draft.disk_path.is_empty() { "مسیر دیسک را انتخاب کنید" } else { self.draft.disk_path.as_str() };
                    ui.add(egui::Label::new(RichText::new(rtl(display)).size(10.0).color(MUTED)).truncate());
                    if ui.button(rtl("انتخاب مسیر…")).clicked() {
                        if let Some(path) = rfd::FileDialog::new()
                            .add_filter("QEMU QCOW2 disk", &["qcow2"])
                            .set_file_name("PersianVM-Disk.qcow2")
                            .save_file()
                        {
                            self.draft.disk_path = path.to_string_lossy().to_string();
                        }
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(rtl("فایل ISO"));
                    let display = if self.draft.iso_path.is_empty() { "اختیاری؛ برای نصب سیستم‌عامل" } else { self.draft.iso_path.as_str() };
                    ui.add(egui::Label::new(RichText::new(rtl(display)).size(10.0).color(MUTED)).truncate());
                    if ui.button(rtl("انتخاب ISO…")).clicked() {
                        if let Some(path) = rfd::FileDialog::new()
                            .add_filter("ISO image", &["iso"])
                            .pick_file()
                        {
                            self.draft.iso_path = path.to_string_lossy().to_string();
                        }
                    }
                    if !self.draft.iso_path.is_empty() && ui.button(rtl("پاک‌کردن")).clicked() {
                        self.draft.iso_path.clear();
                    }
                });
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.add(egui::Button::new(RichText::new(rtl("ساخت ماشین و دیسک")).strong()).fill(ACCENT)).clicked() {
                        // The flag is stored in egui temporary memory to avoid borrowing the app in the closure.
                        ui.data_mut(|data| data.insert_temp(egui::Id::new("persianvm_create_requested"), true));
                    }
                    ui.label(RichText::new(rtl("در صورت نبودن دیسک، فایل QCOW2 ساخته می‌شود.")).size(10.0).color(MUTED));
                });
                    });
            });
        let create_requested = ctx.data_mut(|data| {
            let requested = data.get_temp::<bool>(egui::Id::new("persianvm_create_requested")).unwrap_or(false);
            data.insert_temp(egui::Id::new("persianvm_create_requested"), false);
            requested
        });
        if create_requested {
            self.create_vm();
        }
    }

    fn draw_settings_dialog(&mut self, ctx: &egui::Context) {
        if !self.show_settings {
            return;
        }
        let mut local_error: Option<String> = None;
        egui::Window::new(rtl("تنظیمات PersianVM"))
            .open(&mut self.show_settings)
            .collapsible(false)
            .resizable(false)
            .default_width(600.0)
            .show(ctx, |ui| {
                ui.label(RichText::new(rtl("مسیر موتور QEMU")).strong().color(ACCENT));
                ui.label(RichText::new(rtl("فایل اجرایی qemu-system-x86_64.exe را انتخاب کن.")).size(11.0).color(MUTED));
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.qemu_path).desired_width(440.0).horizontal_align(egui::Align::Min));
                    if ui.button(rtl("مرور…")).clicked() {
                        if let Some(path) = rfd::FileDialog::new()
                            .add_filter("QEMU executable", &["exe"])
                            .pick_file()
                        {
                            self.qemu_path = path.to_string_lossy().to_string();
                        }
                    }
                });
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button(rtl("ذخیره تنظیمات")).clicked() {
                        ui.data_mut(|data| data.insert_temp(egui::Id::new("persianvm_settings_requested"), true));
                    }
                    if ui.button(rtl("تشخیص خودکار QEMU")).clicked() {
                        if let Some(path) = find_qemu_default() {
                            self.qemu_path = path.to_string_lossy().to_string();
                            ui.data_mut(|data| data.insert_temp(egui::Id::new("persianvm_settings_requested"), true));
                        } else {
                            local_error = Some("QEMU به‌صورت خودکار پیدا نشد؛ مسیر را دستی انتخاب کن.".to_owned());
                        }
                    }
                });
                ui.separator();
                ui.label(RichText::new(rtl("نکته: فایل qemu-img.exe باید کنار QEMU باشد تا ساخت دیسک مجازی فعال شود.")).size(10.0).color(MUTED));
            });
        let save_requested = ctx.data_mut(|data| {
            let requested = data.get_temp::<bool>(egui::Id::new("persianvm_settings_requested")).unwrap_or(false);
            data.insert_temp(egui::Id::new("persianvm_settings_requested"), false);
            requested
        });
        if save_requested {
            self.persist();
        }
        if let Some(error) = local_error {
            self.set_error(error);
        }
    }

    fn draw_delete_dialog(&mut self, ctx: &egui::Context) {
        let Some(id) = self.delete_target else {
            return;
        };
        let vm_name = self
            .machines
            .iter()
            .find(|vm| vm.id == id)
            .map(|vm| vm.name.clone())
            .unwrap_or_else(|| "ماشین".to_owned());
        let mut confirm = false;
        let mut cancel = false;
        egui::Window::new(rtl("حذف پروفایل ماشین"))
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label(rtl(&format!("پروفایل «{vm_name}» حذف شود؟")));
                ui.label(RichText::new(rtl("فایل دیسک مجازی حذف نمی‌شود.")).size(11.0).color(MUTED));
                ui.horizontal(|ui| {
                    if ui.button(rtl("حذف پروفایل")).clicked() {
                        confirm = true;
                    }
                    if ui.button(rtl("انصراف")).clicked() {
                        cancel = true;
                    }
                });
            });
        if confirm {
            self.remove_vm(id);
        } else if cancel {
            self.delete_target = None;
        }
    }
}

impl eframe::App for PersianVmApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_qemu_setup();
        self.poll_processes();
        self.draw_header(ctx);
        self.draw_machine_sidebar(ctx);
        self.draw_dashboard(ctx);
        self.draw_create_dialog(ctx);
        self.draw_settings_dialog(ctx);
        self.draw_delete_dialog(ctx);
        ctx.request_repaint_after(Duration::from_millis(350));
    }
}

fn info_line(ui: &mut egui::Ui, title: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(rtl(title)).size(11.0).color(MUTED));
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            ui.label(RichText::new(rtl(value)).strong().size(11.0));
        });
    });
}

fn open_file(path: &Path) {
    #[cfg(windows)]
    {
        let _ = Command::new("notepad.exe").arg(path).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("open").arg(path).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = Command::new("xdg-open").arg(path).spawn();
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(APP_NAME)
            .with_inner_size([1440.0, 920.0])
            .with_min_inner_size([1040.0, 680.0]),
        ..Default::default()
    };
    eframe::run_native(
        APP_NAME,
        options,
        Box::new(|cc| Ok(Box::new(PersianVmApp::new(cc)))),
    )
}


#[cfg(test)]
mod rtl_tests {
    use super::rtl;

    #[test]
    fn ascii_text_is_unchanged() {
        assert_eq!(rtl("QEMU x86_64"), "QEMU x86_64");
    }

    #[test]
    fn line_breaks_are_preserved() {
        let output = rtl("ماشین اول\nماشین دوم");
        assert_eq!(output.matches('\n').count(), 1);
    }
}
