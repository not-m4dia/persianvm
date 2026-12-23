// PersianVM — building QEMU command lines, launching machines and controlling
// them through the QEMU Machine Protocol (QMP). Extended from PersianVM 0.1.x.

use crate::config::{logs_dir, safe_filename, VmConfig};
use crate::qemu::{configure_hidden, find_qemu};
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

pub struct RunningVm {
    pub child: Child,
    pub qmp_port: u16,
    pub paused: bool,
    pub log_path: PathBuf,
    /// Non-fatal notes for the user (e.g. "audio was disabled automatically").
    pub warnings: Vec<String>,
}

pub fn allocate_qmp_port() -> Result<u16, String> {
    let listener = TcpListener::bind(("127.0.0.1", 0))
        .map_err(|e| format!("اختصاص درگاه کنترل QEMU ناموفق بود: {e}"))?;
    let port = listener
        .local_addr()
        .map_err(|e| format!("خواندن درگاه QMP ناموفق بود: {e}"))?
        .port();
    drop(listener);
    Ok(port)
}

/// Accelerators to try, in order. QEMU accepts several `-accel` flags and
/// falls back automatically when one is unavailable (verified on QEMU >= 6).
/// "auto" therefore tries the hardware accelerator first and always keeps
/// TCG as the last resort, so the machine still starts on locked-down PCs.
fn acceleration_chain(acceleration: &str) -> Vec<&'static str> {
    match acceleration.trim().to_ascii_lowercase().as_str() {
        "kvm" => vec!["kvm"],
        "whpx" => vec!["whpx"],
        "hvf" => vec!["hvf"],
        "tcg" => vec!["tcg"],
        _ => {
            if cfg!(windows) {
                vec!["whpx", "tcg"]
            } else {
                vec!["kvm", "tcg"]
            }
        }
    }
}

/// QEMU does not accept `if=sata` ("unsupported bus type"). On both the q35
/// and the classic pc machine, `if=ide` attaches to the SATA/AHCI controller,
/// so a user-facing SATA selection maps onto it.
fn normalize_interface(interface: &str) -> &'static str {
    match interface.trim().to_ascii_lowercase().as_str() {
        "ide" | "sata" => "ide",
        "scsi" => "scsi",
        _ => "virtio",
    }
}

/// Guess the image format from the file extension.
fn format_from_extension(path: &str) -> Option<String> {
    let lower = path.to_lowercase();
    let extension = lower.rsplit('.').next()?;
    match extension {
        "qcow2" | "qcow" => Some("qcow2".to_owned()),
        "img" | "raw" | "iso" | "bin" => Some("raw".to_owned()),
        "vmdk" => Some("vmdk".to_owned()),
        "vdi" => Some("vdi".to_owned()),
        "vhd" | "vpc" => Some("vpc".to_owned()),
        "vhdx" => Some("vhdx".to_owned()),
        _ => None,
    }
}

/// Resolve the disk format for a drive. When qemu-img can probe the file we
/// trust its answer — a stale/migrated profile that claims `qcow2` for a raw
/// file would otherwise make QEMU exit instantly with a confusing error.
fn resolve_disk_format(configured_qemu: Option<&str>, path: &str, stored: &str) -> String {
    if let Some(configured) = configured_qemu {
        if !path.trim().is_empty() && std::path::Path::new(path.trim()).is_file() {
            if let Some(detected) = crate::qemu::detect_disk_format(configured, path) {
                return detected;
            }
        }
    }
    if !stored.trim().is_empty() {
        return stored.trim().to_owned();
    }
    format_from_extension(path).unwrap_or_else(|| "qcow2".to_owned())
}

/// Build the full qemu-system argument list for a machine profile.
/// The same builder is used for launching (`strict = true` validates file
/// paths) and for the UI command preview (`strict = false`).
pub fn build_launch_args(
    qemu_path: &PathBuf,
    configured_qemu: Option<&str>,
    vm: &VmConfig,
    strict: bool,
) -> Result<Vec<String>, String> {
    if vm.name.trim().is_empty() {
        return Err("نام ماشین مجازی خالی است.".to_owned());
    }
    if vm.disks.is_empty() || vm.disks.iter().all(|disk| disk.path.trim().is_empty()) {
        return Err("هیچ درایو دیسکی به ماشین متصل نشده است؛ یک دیسک بساز یا انتخاب کن.".to_owned());
    }
    if vm.memory_mb < 128 {
        return Err("حجم رم باید حداقل ۱۲۸ مگابایت باشد.".to_owned());
    }
    if vm.cpu_cores == 0 {
        return Err("تعداد پردازنده نمی‌تواند صفر باشد.".to_owned());
    }
    if strict {
        for disk in &vm.disks {
            if disk.path.trim().is_empty() {
                continue;
            }
            if !std::path::Path::new(disk.path.trim()).is_file() {
                return Err(format!("فایل دیسک «{}» پیدا نشد؛ مسیر را بررسی کن.", disk.path));
            }
        }
        if let Some(iso) = &vm.iso_path {
            if !iso.trim().is_empty() && !std::path::Path::new(iso.trim()).is_file() {
                return Err("فایل ISO انتخاب‌شده پیدا نشد؛ مسیر ISO را بررسی کن.".to_owned());
            }
        }
    }

    let port = allocate_qmp_port()?;
    let mut args: Vec<String> = Vec::new();
    args.push("-name".to_owned());
    args.push(vm.name.trim().to_owned());
    args.push("-machine".to_owned());
    args.push(if vm.machine.trim().is_empty() {
        "q35".to_owned()
    } else {
        vm.machine.trim().to_owned()
    });
    for accelerator in acceleration_chain(&vm.acceleration) {
        args.push("-accel".to_owned());
        args.push(accelerator.to_owned());
    }
    args.push("-m".to_owned());
    args.push(vm.memory_mb.to_string());
    args.push("-smp".to_owned());
    args.push(vm.cpu_cores.to_string());

    let mut attached_index = 0_u32;
    for disk in &vm.disks {
        let path = disk.path.trim();
        if path.is_empty() {
            continue;
        }
        let interface = normalize_interface(&disk.interface);
        let format = resolve_disk_format(configured_qemu, path, &disk.format);
        args.push("-drive".to_owned());
        args.push(format!(
            "file={},format={},if={},index={}",
            path.replace('\\', "/"),
            format,
            interface,
            attached_index
        ));
        attached_index += 1;
    }

    args.push("-vga".to_owned());
    if vm.vga.trim().is_empty() {
        args.push("std".to_owned());
    } else {
        args.push(vm.vga.trim().to_owned());
    }

    if vm.vnc {
        args.push("-display".to_owned());
        args.push("none".to_owned());
        let display_port = if vm.vnc_port == 0 { 5900 } else { vm.vnc_port };
        args.push("-vnc".to_owned());
        args.push(format!("127.0.0.1:{}", display_port - 5900));
    } else if !vm.display.trim().is_empty() && vm.display.trim() != "default" {
        args.push("-display".to_owned());
        args.push(vm.display.trim().to_owned());
    }

    if vm.usb_tablet {
        args.push("-device".to_owned());
        args.push("qemu-xhci".to_owned());
        args.push("-device".to_owned());
        args.push("usb-tablet".to_owned());
    }

    if vm.network {
        args.push("-netdev".to_owned());
        args.push("user,id=net0".to_owned());
        args.push("-device".to_owned());
        args.push("e1000,netdev=net0".to_owned());
    }

    if vm.audio {
        args.push("-audiodev".to_owned());
        if cfg!(windows) {
            args.push("dsound,id=snd0".to_owned());
        } else {
            args.push("pa,id=snd0".to_owned());
        }
        args.push("-device".to_owned());
        args.push("intel-hda".to_owned());
        args.push("-device".to_owned());
        args.push("hda-duplex".to_owned());
    }

    let iso = vm
        .iso_path
        .as_ref()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty());
    if let Some(iso) = iso {
        args.push("-cdrom".to_owned());
        args.push(iso);
    }

    match vm.boot_order.trim() {
        "c" => {
            args.push("-boot".to_owned());
            args.push("order=c".to_owned());
        }
        "d" => {
            args.push("-boot".to_owned());
            args.push("order=d".to_owned());
        }
        _ => {
            // auto: boot from the ISO when one is attached (fresh install),
            // otherwise boot from the disk.
            args.push("-boot".to_owned());
            if vm.iso_path.as_ref().map(|v| !v.trim().is_empty()).unwrap_or(false) {
                args.push("order=d".to_owned());
            } else {
                args.push("order=c".to_owned());
            }
        }
    }

    args.push("-monitor".to_owned());
    args.push("none".to_owned());
    args.push("-serial".to_owned());
    args.push("none".to_owned());
    args.push("-qmp".to_owned());
    args.push(format!("tcp:127.0.0.1:{port},server=on,wait=off"));

    for extra in vm.extra_args.split_whitespace() {
        args.push(extra.to_owned());
    }

    let _ = qemu_path; // kept for signature symmetry and future per-version tweaks
    Ok(args)
}

/// Remove every audio-related flag from a launch argument list. Used for the
/// automatic retry when the host has no usable audio backend: a failing
/// `-audiodev` makes QEMU exit instantly, and losing sound is much better
/// than losing the whole machine.
fn strip_audio_args(args: &[String]) -> Vec<String> {
    const AUDIO_DEVICES: [&str; 2] = ["intel-hda", "hda-duplex"];
    let mut cleaned = Vec::with_capacity(args.len());
    let mut index = 0;
    while index < args.len() {
        let value = &args[index];
        if value == "-audiodev" {
            // Drop the flag together with its backend value.
            index += 2;
            continue;
        }
        if value == "-device"
            && index + 1 < args.len()
            && AUDIO_DEVICES.contains(&args[index + 1].as_str())
        {
            // Drop the flag together with the audio device name.
            index += 2;
            continue;
        }
        cleaned.push(value.clone());
        index += 1;
    }
    cleaned
}

fn looks_like_audio_error(log_text: &str) -> bool {
    let lower = log_text.to_lowercase();
    ["audiodev", "audio", "dsound", "directsound", "pulse", "pa_", "hda", "wasapi", "sound"]
        .iter()
        .any(|needle| lower.contains(needle))
}

/// Wait up to `window` for the freshly spawned QEMU to exit. QEMU that dies
/// immediately returns the log tail so the real cause reaches the UI instead
/// of a silent "it does not run".
fn verify_alive(child: &mut Child, window: Duration) -> Option<std::process::ExitStatus> {
    let deadline = std::time::Instant::now() + window;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Some(status),
            Ok(None) => {
                if std::time::Instant::now() >= deadline {
                    return None;
                }
                std::thread::sleep(Duration::from_millis(150));
            }
            Err(_) => return None,
        }
    }
}

fn log_tail(path: &std::path::Path, max_chars: usize) -> String {
    match std::fs::read(path) {
        Ok(bytes) => {
            let text = String::from_utf8_lossy(&bytes);
            let trimmed = text.trim();
            if trimmed.chars().count() <= max_chars {
                trimmed.to_owned()
            } else {
                let start = trimmed
                    .char_indices()
                    .rev()
                    .nth(max_chars)
                    .map(|(index, _)| index)
                    .unwrap_or(0);
                trimmed[start..].to_owned()
            }
        }
        Err(_) => String::new(),
    }
}

fn spawn_qemu(qemu: &PathBuf, args: &[String], log_path: &std::path::Path) -> Result<Child, String> {
    let log_file = File::create(log_path)
        .map_err(|error| format!("ساخت فایل گزارش ناموفق بود: {error}"))?;
    let stderr_file = log_file
        .try_clone()
        .map_err(|error| format!("آماده‌سازی گزارش QEMU ناموفق بود: {error}"))?;
    let mut command = Command::new(qemu);
    command.args(args);
    command.stdin(Stdio::null());
    command.stdout(Stdio::from(log_file));
    command.stderr(Stdio::from(stderr_file));
    configure_hidden(&mut command);
    command
        .spawn()
        .map_err(|error| format!("اجرای QEMU ناموفق بود: {error}"))
}

/// Launch a QEMU process for the profile. Returns the tracked runtime handle.
/// If QEMU exits immediately the log is inspected: an audio-backend failure
/// triggers one automatic retry without sound, and everything else is
/// reported verbatim to the caller so the user sees the true cause.
pub fn start_vm(configured_qemu: &str, vm: &VmConfig) -> Result<RunningVm, String> {
    let Some(qemu) = find_qemu(configured_qemu) else {
        return Err("QEMU پیدا نشد. از بخش تنظیمات مسیر qemu-system-x86_64 را انتخاب کن.".to_owned());
    };
    let args = build_launch_args(&qemu, Some(configured_qemu), vm, true)?;

    if let Err(error) = std::fs::create_dir_all(logs_dir()) {
        return Err(format!("ساخت پوشهٔ گزارش‌ها ناموفق بود: {error}"));
    }
    let log_path = logs_dir().join(format!("{}-{}.log", safe_filename(&vm.name), vm.id));
    let mut child = spawn_qemu(&qemu, &args, &log_path)?;

    // Give QEMU a moment; a machine that dies in the first seconds never
    // really "started", so treat it as a launch failure with its real error.
    if verify_alive(&mut child, Duration::from_millis(2500)).is_some() {
        let tail = log_tail(&log_path, 1200);
        let detail = if tail.is_empty() {
            String::new()
        } else {
            format!("\n\nپیام QEMU:\n{tail}")
        };
        let audio_used = args.windows(2).any(|pair| pair[0] == "-audiodev");
        if audio_used && looks_like_audio_error(&tail) {
            // Retry once without sound: a missing/broken audio backend must
            // not take the whole machine down with it.
            let cleaned_args = strip_audio_args(&args);
            let mut retry = spawn_qemu(&qemu, &cleaned_args, &log_path)?;
            if verify_alive(&mut retry, Duration::from_millis(2000)).is_none() {
                return Ok(RunningVm {
                    child: retry,
                    qmp_port: extract_qmp_port(&cleaned_args),
                    paused: false,
                    log_path,
                    warnings: vec![
                        "صدای سیستم در این رایانه در دسترس نبود؛ ماشین بدون صدا اجرا شد.".to_owned(),
                    ],
                });
            }
        }
        return Err(format!("QEMU بلافاصله بعد از اجرا بسته شد.{detail}"));
    }

    Ok(RunningVm {
        child,
        qmp_port: extract_qmp_port(&args),
        paused: false,
        log_path,
        warnings: Vec::new(),
    })
}

/// Extract the QMP port from a completed argument list.
fn extract_qmp_port(args: &[String]) -> u16 {
    args.iter()
        .position(|value| value == "-qmp")
        .and_then(|index| args.get(index + 1))
        .and_then(|value| value.split("tcp:127.0.0.1:").nth(1))
        .and_then(|value| value.split(',').next())
        .and_then(|value| value.parse::<u16>().ok())
        .unwrap_or(0)
}

/// Last chunk of a machine's QEMU log, for showing errors inside the app.
pub fn read_log_tail(log_path: &std::path::Path, max_chars: usize) -> String {
    log_tail(log_path, max_chars)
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
        Ok(_) if reply.contains("\"error\"") => Err(format!("QEMU فرمان را رد کرد: {reply}")),
        Ok(_) => Ok(()),
        Err(_) if command == "quit" => Ok(()),
        Err(e) => Err(format!("دریافت پاسخ QEMU ناموفق بود: {e}")),
    }
}

pub enum VmAction {
    Pause,
    Resume,
    Stop,
    Reset,
}

/// Apply a control action to a running machine. `running` is the shared map of
/// live QEMU processes keyed by the VM profile id.
pub fn perform_action(
    running: &mut HashMap<u64, RunningVm>,
    id: u64,
    action: VmAction,
) -> Result<String, String> {
    let Some(runtime) = running.get_mut(&id) else {
        return Err("این ماشین در حال اجرا نیست.".to_owned());
    };
    match action {
        VmAction::Pause => {
            qmp_command(runtime.qmp_port, "stop")?;
            runtime.paused = true;
            Ok("ماشین مجازی متوقف موقت شد.".to_owned())
        }
        VmAction::Resume => {
            qmp_command(runtime.qmp_port, "cont")?;
            runtime.paused = false;
            Ok("اجرای ماشین مجازی ادامه پیدا کرد.".to_owned())
        }
        VmAction::Stop => match qmp_command(runtime.qmp_port, "quit") {
            Ok(()) => Ok("فرمان خاموش‌کردن امن به QEMU ارسال شد.".to_owned()),
            Err(error) => {
                let _ = runtime.child.kill();
                Err(format!("کنترل امن QEMU در دسترس نبود؛ پردازش متوقف شد. {error}"))
            }
        },
        VmAction::Reset => {
            qmp_command(runtime.qmp_port, "system_reset")?;
            Ok("ماشین مجازی راه‌اندازی مجدد شد.".to_owned())
        }
    }
}

/// Remove finished QEMU processes from the tracking map.
/// Returns the ids that just finished so the UI can be refreshed.
pub fn poll_processes(running: &mut HashMap<u64, RunningVm>) -> Vec<u64> {
    let mut finished = Vec::new();
    for (id, runtime) in running.iter_mut() {
        match runtime.child.try_wait() {
            Ok(Some(_)) | Err(_) => finished.push(*id),
            Ok(None) => {}
        }
    }
    for id in &finished {
        running.remove(id);
    }
    finished
}

pub fn open_in_file_manager(path: &PathBuf) -> Result<(), String> {
    #[cfg(windows)]
    {
        Command::new("explorer.exe")
            .arg(path)
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open").arg(path).spawn().map(|_| ()).map_err(|e| e.to_string())
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        Command::new("xdg-open")
            .arg(path)
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
}

pub fn open_url(url: &str) -> Result<(), String> {
    if !url.starts_with("http://") && !url.starts_with("https://") {
        return Err("نشانی فقط می‌تواند یک لینک وب باشد.".to_owned());
    }
    #[cfg(windows)]
    {
        Command::new("rundll32")
            .args(["url.dll,FileProtocolHandler", url])
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("باز کردن لینک ناموفق بود: {e}"))
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg(url)
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("باز کردن لینک ناموفق بود: {e}"))
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        Command::new("xdg-open")
            .arg(url)
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("باز کردن لینک ناموفق بود: {e}"))
    }
}

pub fn open_text_file(path: &PathBuf) -> Result<(), String> {
    #[cfg(windows)]
    {
        Command::new("notepad.exe").arg(path).spawn().map(|_| ()).map_err(|e| e.to_string())
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open").arg(path).spawn().map(|_| ()).map_err(|e| e.to_string())
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        Command::new("xdg-open").arg(path).spawn().map(|_| ()).map_err(|e| e.to_string())
    }
}
