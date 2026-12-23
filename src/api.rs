// PersianVM — shared application state and the JSON command handlers exposed
// to the WebView frontend through the local HTTP API (see server.rs).

use crate::config::{self, AppData, Settings, VmConfig, VmDisk};
use crate::qemu;
use crate::updater;
use crate::vmrun::{self, RunningVm, VmAction};
use serde_json::json;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::Duration;

pub struct GateState {
    pub open: bool,
    pub qemu: Option<PathBuf>,
    pub version: Option<String>,
}

#[derive(Default)]
pub struct DownloadState {
    pub state: String, // idle | downloading | installing | ready | error
    pub received: u64,
    pub total: Option<u64>,
    pub message: String,
}

pub struct AppState {
    pub data: Mutex<AppData>,
    pub running: Mutex<HashMap<u64, RunningVm>>,
    pub gate: Mutex<GateState>,
    pub download: Mutex<DownloadState>,
    pub update: Mutex<Option<serde_json::Value>>,
}

pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    match mutex.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

pub fn os_name() -> &'static str {
    if cfg!(windows) {
        "windows"
    } else if cfg!(target_os = "linux") {
        "linux"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else {
        "other"
    }
}

/// Commands that stay available while the QEMU gate is still closed.
const ALWAYS_ALLOWED: &[&str] = &[
    "app_state",
    "unlock_check",
    "set_qemu_path",
    "download_qemu",
    "launch_installer",
    "open_installer_page",
    "open_url",
    "open_data_dir",
    "pick_path",
    "check_updates",
];

pub fn new_state() -> Arc<AppState> {
    let data = config::load_data();
    let state = Arc::new(AppState {
        data: Mutex::new(data),
        running: Mutex::new(HashMap::new()),
        gate: Mutex::new(GateState {
            open: false,
            qemu: None,
            version: None,
        }),
        download: Mutex::new(DownloadState::default()),
        update: Mutex::new(None),
    });

    refresh_gate(&state);

    let locked = !lock(&state.gate).open;
    if locked && cfg!(windows) {
        // PersianVM Windows keeps its 0.1.x behavior: download the QEMU
        // installer automatically right after the program starts.
        start_qemu_download(state.clone());
    }

    if lock(&state.data).settings.auto_check_updates {
        let state_clone = state.clone();
        thread::spawn(move || {
            let report = updater::check_for_update();
            *lock(&state_clone.update) = Some(report);
        });
    }

    state
}

/// Re-scan for QEMU and open the gate when a working installation is found.
pub fn refresh_gate(state: &AppState) {
    let configured = lock(&state.data).qemu_path.clone();
    let Some(found) = qemu::find_qemu(&configured) else {
        return;
    };
    let version = qemu::qemu_version(&found);
    let newly_opened = {
        let mut gate = lock(&state.gate);
        gate.qemu = Some(found.clone());
        gate.version = version.clone();
        if !gate.open {
            gate.open = true;
            true
        } else {
            false
        }
    };
    if newly_opened {
        let mut data = lock(&state.data);
        data.qemu_path = found.to_string_lossy().to_string();
        let _ = config::save_data(&data);
    }
}

pub fn start_install_scan(state: Arc<AppState>) {
    thread::spawn(move || {
        for _ in 0..600 {
            thread::sleep(Duration::from_secs(2));
            refresh_gate(&state);
            let open = lock(&state.gate).open;
            if open {
                let mut download = lock(&state.download);
                if download.state == "installing" {
                    download.state = "ready".to_owned();
                    download.message = "QEMU شناسایی شد؛ آمادهٔ استفاده هستی.".to_owned();
                }
                break;
            }
        }
    });
}

pub fn start_qemu_download(state: Arc<AppState>) {
    // A previously downloaded installer can be reused without a new download.
    let target = qemu::installer_target_path();
    if qemu::is_valid_windows_installer_file(&target) {
        {
            let mut download = lock(&state.download);
            download.state = "installing".to_owned();
            download.message = "نصاب دانلودشده پیدا شد؛ در حال اجرای نصاب QEMU…".to_owned();
        }
        match qemu::launch_installer(&target) {
            Ok(()) => start_install_scan(state),
            Err(error) => {
                let mut download = lock(&state.download);
                download.state = "error".to_owned();
                download.message = error;
            }
        }
        return;
    }

    {
        let mut download = lock(&state.download);
        if download.state == "downloading" || download.state == "installing" {
            return;
        }
        download.state = "downloading".to_owned();
        download.message = "QEMU نصب نیست؛ دانلود خودکار آغاز شد…".to_owned();
        download.received = 0;
        download.total = None;
    }

    thread::spawn(move || {
        let result = qemu::download_qemu_installer(&|received, total| {
            let mut download = lock(&state.download);
            download.received = received;
            download.total = total;
        });
        match result {
            Ok(path) => {
                {
                    let mut download = lock(&state.download);
                    download.state = "installing".to_owned();
                    download.message = "دانلود کامل شد؛ در حال اجرای نصاب QEMU…".to_owned();
                }
                match qemu::launch_installer(&path) {
                    Ok(()) => start_install_scan(state),
                    Err(error) => {
                        let mut download = lock(&state.download);
                        download.state = "error".to_owned();
                        download.message = error;
                    }
                }
            }
            Err(error) => {
                let mut download = lock(&state.download);
                download.state = "error".to_owned();
                download.message = format!("دانلود QEMU ناموفق بود: {error}");
            }
        }
    });
}

fn ok(data: serde_json::Value) -> (u16, serde_json::Value) {
    (200, json!({"ok": true, "data": data}))
}

fn fail(error: String) -> (u16, serde_json::Value) {
    (200, json!({"ok": false, "error": error}))
}

fn get_str(payload: &serde_json::Value, key: &str) -> Option<String> {
    payload.get(key).and_then(|value| value.as_str()).map(|s| s.to_owned())
}

fn get_u64(payload: &serde_json::Value, key: &str) -> Option<u64> {
    payload.get(key).and_then(|value| value.as_u64())
}

fn get_bool(payload: &serde_json::Value, key: &str) -> Option<bool> {
    payload.get(key).and_then(|value| value.as_bool())
}

fn native_pick(kind: &str) -> Option<PathBuf> {
    #[cfg(windows)]
    {
        match kind {
            "folder" => rfd::FileDialog::new().set_title("انتخاب پوشه").pick_folder(),
            _ => rfd::FileDialog::new().set_title("انتخاب فایل").pick_file(),
        }
    }
    #[cfg(not(windows))]
    {
        let directory = kind == "folder";
        // zenity (GNOME and friends), then kdialog (KDE).
        let mut zenity = std::process::Command::new("zenity");
        zenity.arg("--file-selection");
        if directory {
            zenity.arg("--directory");
        }
        if let Ok(output) = zenity.output() {
            if output.status.success() {
                let text = String::from_utf8_lossy(&output.stdout).trim().to_owned();
                if !text.is_empty() {
                    return Some(PathBuf::from(text));
                }
            }
        }
        let mut kdialog = std::process::Command::new("kdialog");
        if directory {
            kdialog.arg("--getexistingdirectory").arg(".");
        } else {
            kdialog.arg("--getopenfilename").arg(".");
        }
        if let Ok(output) = kdialog.output() {
            if output.status.success() {
                let text = String::from_utf8_lossy(&output.stdout).trim().to_owned();
                if !text.is_empty() {
                    return Some(PathBuf::from(text));
                }
            }
        }
        None
    }
}

fn build_qemu_payload(state: &AppState) -> serde_json::Value {
    let gate = lock(&state.gate);
    let configured = lock(&state.data).qemu_path.clone();
    let img_found = qemu::resolve_qemu_img(&configured).is_some();
    json!({
        "found": gate.qemu.is_some(),
        "path": gate.qemu.as_ref().map(|p| p.to_string_lossy().to_string()).unwrap_or_default(),
        "version": gate.version.clone().unwrap_or_default(),
        "img_found": img_found,
        "os": os_name(),
    })
}

fn build_state_payload(state: &AppState) -> serde_json::Value {
    // Reap finished QEMU processes before reporting the status.
    vmrun::poll_processes(&mut lock(&state.running));

    // Lock ordering rule: always gate before data, never hold one lock while
    // requesting it again (std Mutex is not reentrant).
    let qemu_payload = build_qemu_payload(state);
    let locked = !lock(&state.gate).open;

    let data = lock(&state.data);
    let download = lock(&state.download);
    let update = lock(&state.update).clone();
    let running_map: serde_json::Map<String, serde_json::Value> = lock(&state.running)
        .iter()
        .map(|(id, runtime)| (id.to_string(), json!({"paused": runtime.paused})))
        .collect();
    let disks = qemu::list_managed_disks(&data.qemu_path);

    json!({
        "ok": true,
        "locked": locked,
        "os": os_name(),
        "version": config::APP_VERSION,
        "data_dir": config::data_dir().to_string_lossy(),
        "rubika_url": config::RUBIKA_CHANNEL_URL,
        "releases_url": config::RELEASES_PAGE,
        "qemu": qemu_payload,
        "settings": data.settings,
        "machines": data.machines,
        "running": running_map,
        "disks": disks,
        "download": {
            "state": download.state,
            "received": download.received,
            "total": download.total,
            "message": download.message,
        },
        "update": update,
    })
}

fn machine_by_id(data: &AppData, id: u64) -> Option<VmConfig> {
    data.machines.iter().find(|vm| vm.id == id).cloned()
}

/// Entry point used by the HTTP server for every /api request.
pub fn handle_command(
    state: &Arc<AppState>,
    cmd: &str,
    payload: &serde_json::Value,
) -> (u16, serde_json::Value) {
    let locked = !lock(&state.gate).open;
    if locked && !ALWAYS_ALLOWED.contains(&cmd) {
        return fail("برنامه قفل است؛ ابتدا QEMU را نصب و مسیر آن را وارد کن.".to_owned());
    }

    match cmd {
        "app_state" => (200, build_state_payload(state)),

        "unlock_check" => {
            refresh_gate(state);
            let locked = !lock(&state.gate).open;
            let qemu = build_qemu_payload(state);
            ok(json!({
                "locked": locked,
                "qemu": qemu,
            }))
        }

        "set_qemu_path" => {
            let path = get_str(payload, "path").unwrap_or_default();
            match qemu::verify_qemu_path(&path) {
                Some(found) => {
                    let version = qemu::qemu_version(&found);
                    {
                        let mut gate = lock(&state.gate);
                        gate.open = true;
                        gate.qemu = Some(found.clone());
                        gate.version = version.clone();
                    }
                    {
                        let mut data = lock(&state.data);
                        data.qemu_path = found.to_string_lossy().to_string();
                        if let Err(error) = config::save_data(&data) {
                            return fail(error);
                        }
                    }
                    ok(json!({"locked": false, "qemu": build_qemu_payload(state)}))
                }
                None => fail(
                    "این مسیر قابل قبول نیست: qemu-system-x86_64 در آن اجرا نشد. پوشهٔ bin نصب QEMU یا خود فایل اجرایی را انتخاب کن.".to_owned(),
                ),
            }
        }

        "download_qemu" => {
            if !cfg!(windows) {
                return fail("دانلود خودکار فقط در نسخهٔ ویندوز فعال است. در لینوکس ابتدا QEMU را با مدیر بستهٔ سیستم نصب کن.".to_owned());
            }
            start_qemu_download(state.clone());
            let download = lock(&state.download);
            ok(json!({"state": download.state, "message": download.message}))
        }

        "launch_installer" => {
            if !cfg!(windows) {
                return fail("این کار فقط در نسخهٔ ویندوز معنا دارد.".to_owned());
            }
            let target = qemu::installer_target_path();
            if !qemu::is_valid_windows_installer_file(&target) {
                return fail("نصاب دانلودشده‌ای پیدا نشد. ابتدا دانلود را انجام بده.".to_owned());
            }
            match qemu::launch_installer(&target) {
                Ok(()) => {
                    start_install_scan(state.clone());
                    ok(json!({"started": true}))
                }
                Err(error) => fail(error),
            }
        }

        "open_installer_page" => {
            let url = if cfg!(windows) {
                qemu::QEMU_DOWNLOAD_PAGE
            } else {
                qemu::QEMU_LINUX_PAGE
            };
            match vmrun::open_url(url) {
                Ok(()) => ok(json!({"opened": true})),
                Err(error) => fail(error),
            }
        }

        "pick_path" => {
            let kind = get_str(payload, "kind").unwrap_or_else(|| "file".to_owned());
            ok(json!({
                "path": native_pick(&kind).map(|p| p.to_string_lossy().to_string()),
            }))
        }

        "save_settings" => {
            let Some(settings_value) = payload.get("settings") else {
                return fail("پارامتر settings ارسال نشده است.".to_owned());
            };
            let Ok(new_settings) = serde_json::from_value::<Settings>(settings_value.clone()) else {
                return fail("تنظیمات ارسالی معتبر نیست.".to_owned());
            };
            let theme_changed = {
                let mut data = lock(&state.data);
                let changed = data.settings.theme != new_settings.theme;
                data.settings = new_settings;
                data.settings.theme = data.settings.theme.trim().to_owned();
                if data.settings.theme != "dark" && data.settings.theme != "light" {
                    data.settings.theme = "light".to_owned();
                }
                let _ = config::save_data(&data);
                changed
            };
            ok(json!({"settings": lock(&state.data).settings.clone(), "theme_changed": theme_changed}))
        }

        "save_vm" => {
            let Some(vm_value) = payload.get("vm") else {
                return fail("اطلاعات ماشین ارسال نشده است.".to_owned());
            };
            let mut vm: VmConfig = match serde_json::from_value::<VmConfig>(vm_value.clone()) {
                Ok(vm) => vm,
                Err(error) => return fail(format!("اطلاعات ماشین معتبر نیست: {error}")),
            };
            vm.sync_legacy_disk_fields();
            if vm.name.trim().is_empty() {
                return fail("نام ماشین مجازی را وارد کن.".to_owned());
            }
            if vm.memory_mb < 128 || vm.cpu_cores == 0 {
                return fail("مقادیر رم و پردازنده باید معتبر باشند.".to_owned());
            }

            // Optionally create a brand-new disk image for this machine.
            if let Some(create) = payload.get("create_disk").filter(|value| !value.is_null()) {
                let name = get_str(create, "name").unwrap_or_else(|| vm.name.clone());
                let format = get_str(create, "format").unwrap_or_else(|| "qcow2".to_owned());
                let size_gb = get_u64(create, "size_gb").unwrap_or(vm.disk_size_gb as u64) as u32;
                let preallocation = get_str(create, "preallocation").unwrap_or_else(|| "off".to_owned());
                let created = match qemu::create_disk(&lock(&state.data).qemu_path, &name, &format, size_gb, &preallocation) {
                    Ok(path) => path,
                    Err(error) => return fail(error),
                };
                vm.disks = vec![VmDisk {
                    path: created.to_string_lossy().to_string(),
                    format: format.trim().to_ascii_lowercase(),
                    interface: "virtio".to_owned(),
                }];
                vm.disk_size_gb = size_gb;
            }
            vm.sync_legacy_disk_fields();
            if vm.disks.is_empty() {
                return fail("یک درایو دیسک به ماشین متصل کن یا برایش دیسک جدید بساز.".to_owned());
            }

            let machines_result = {
                let mut data = lock(&state.data);
                if vm.id == 0 || !data.machines.iter().any(|machine| machine.id == vm.id) {
                    vm.id = config::new_machine_id(&data.machines);
                    vm.created_at = config::now_unix();
                    data.machines.push(vm.clone());
                } else {
                    let existing = data.machines.iter_mut().find(|machine| machine.id == vm.id);
                    if let Some(existing) = existing {
                        vm.created_at = existing.created_at;
                        *existing = vm.clone();
                    }
                }
                if let Err(error) = config::save_data(&data) {
                    Err(error)
                } else {
                    Ok(data.machines.clone())
                }
            };
            match machines_result {
                Ok(machines) => ok(json!({"machines": machines, "id": vm.id})),
                Err(error) => fail(error),
            }
        }

        "delete_vm" => {
            let Some(id) = get_u64(payload, "id") else {
                return fail("شناسهٔ ماشین ارسال نشده است.".to_owned());
            };
            let result = {
                let mut data = lock(&state.data);
                data.machines.retain(|machine| machine.id != id);
                if let Err(error) = config::save_data(&data) {
                    Err(error)
                } else {
                    Ok(())
                }
            };
            match result {
                Ok(()) => ok(json!({"deleted": id})),
                Err(error) => fail(error),
            }
        }

        "start_vm" => {
            let Some(id) = get_u64(payload, "id") else {
                return fail("شناسهٔ ماشین ارسال نشده است.".to_owned());
            };
            let vm = {
                let data = lock(&state.data);
                machine_by_id(&data, id)
            };
            let Some(vm) = vm else {
                return fail("ماشین مجازی پیدا نشد.".to_owned());
            };
            {
                let running = lock(&state.running);
                if running.contains_key(&id) {
                    return ok(json!({"already_running": true}));
                }
            }
            let configured = lock(&state.data).qemu_path.clone();
            match vmrun::start_vm(&configured, &vm) {
                Ok(runtime) => {
                    let warnings = runtime.warnings.clone();
                    lock(&state.running).insert(id, runtime);
                    ok(json!({"started": true, "name": vm.name, "warnings": warnings}))
                }
                Err(error) => fail(error),
            }
        }

        "vm_action" => {
            let Some(id) = get_u64(payload, "id") else {
                return fail("شناسهٔ ماشین ارسال نشده است.".to_owned());
            };
            let action_name = get_str(payload, "action").unwrap_or_default();
            let action = match action_name.as_str() {
                "pause" => VmAction::Pause,
                "resume" => VmAction::Resume,
                "stop" => VmAction::Stop,
                "reset" => VmAction::Reset,
                _ => return fail("عملیات نامعتبر است.".to_owned()),
            };
            let result = vmrun::perform_action(&mut lock(&state.running), id, action);
            match result {
                Ok(message) => ok(json!({"message": message})),
                Err(error) => fail(error),
            }
        }

        "open_log" => {
            let Some(id) = get_u64(payload, "id") else {
                return fail("شناسهٔ ماشین ارسال نشده است.".to_owned());
            };
            let vm = {
                let data = lock(&state.data);
                machine_by_id(&data, id)
            };
            let Some(vm) = vm else {
                return fail("ماشین مجازی پیدا نشد.".to_owned());
            };
            let path = config::logs_dir().join(format!("{}-{}.log", config::safe_filename(&vm.name), vm.id));
            if !path.exists() {
                return fail("هنوز گزارشی برای این ماشین ساخته نشده است.".to_owned());
            }
            match vmrun::open_text_file(&path) {
                Ok(()) => ok(json!({"opened": true})),
                Err(error) => fail(error),
            }
        }

        "read_log" => {
            let Some(id) = get_u64(payload, "id") else {
                return fail("شناسهٔ ماشین ارسال نشده است.".to_owned());
            };
            let vm = {
                let data = lock(&state.data);
                machine_by_id(&data, id)
            };
            let Some(vm) = vm else {
                return fail("ماشین مجازی پیدا نشد.".to_owned());
            };
            let path = config::logs_dir().join(format!("{}-{}.log", config::safe_filename(&vm.name), vm.id));
            if !path.exists() {
                return ok(json!({"log": String::new(), "path": path.to_string_lossy()}));
            }
            ok(json!({
                "log": vmrun::read_log_tail(&path, 24_000),
                "path": path.to_string_lossy(),
            }))
        }

        "preview_vm_args" => {
            let Some(vm_value) = payload.get("vm") else {
                return fail("اطلاعات ماشین ارسال نشده است.".to_owned());
            };
            let vm: VmConfig = match serde_json::from_value::<VmConfig>(vm_value.clone()) {
                Ok(vm) => vm,
                Err(error) => return fail(format!("اطلاعات ماشین معتبر نیست: {error}")),
            };
            let fake_path = PathBuf::from("qemu-system-x86_64");
            match vmrun::build_launch_args(&fake_path, None, &vm, false) {
                Ok(args) => ok(json!({"args": args})),
                Err(error) => fail(error),
            }
        }

        "vm_snapshots" => {
            let Some(id) = get_u64(payload, "id") else {
                return fail("شناسهٔ ماشین ارسال نشده است.".to_owned());
            };
            let configured = lock(&state.data).qemu_path.clone();
            let vm = {
                let data = lock(&state.data);
                machine_by_id(&data, id)
            };
            let Some(vm) = vm else {
                return fail("ماشین مجازی پیدا نشد.".to_owned());
            };
            let Some(disk) = vm.disks.first() else {
                return fail("این ماشین دیسکی ندارد.".to_owned());
            };
            match qemu::list_snapshots(&configured, &disk.path) {
                Ok(snapshots) => ok(json!({"snapshots": snapshots, "disk": disk.path})),
                Err(error) => fail(error),
            }
        }

        "snapshot_create" | "snapshot_restore" | "snapshot_delete" => {
            let Some(id) = get_u64(payload, "id") else {
                return fail("شناسهٔ ماشین ارسال نشده است.".to_owned());
            };
            let Some(tag) = get_str(payload, "tag") else {
                return fail("نام اسنپ‌شات ارسال نشده است.".to_owned());
            };
            let configured = lock(&state.data).qemu_path.clone();
            let vm = {
                let data = lock(&state.data);
                machine_by_id(&data, id)
            };
            let Some(vm) = vm else {
                return fail("ماشین مجازی پیدا نشد.".to_owned());
            };
            let Some(disk) = vm.disks.first() else {
                return fail("این ماشین دیسکی ندارد.".to_owned());
            };
            let result = match cmd {
                "snapshot_create" => qemu::snapshot_create(&configured, &disk.path, &tag),
                "snapshot_restore" => qemu::snapshot_restore(&configured, &disk.path, &tag),
                _ => qemu::snapshot_delete(&configured, &disk.path, &tag),
            };
            match result {
                Ok(()) => ok(json!({"done": true, "tag": tag})),
                Err(error) => fail(error),
            }
        }

        "create_disk" => {
            let name = get_str(payload, "name").unwrap_or_default();
            let format = get_str(payload, "format").unwrap_or_else(|| "qcow2".to_owned());
            let size_gb = get_u64(payload, "size_gb").unwrap_or(40) as u32;
            let preallocation = get_str(payload, "preallocation").unwrap_or_else(|| "off".to_owned());
            let configured = lock(&state.data).qemu_path.clone();
            match qemu::create_disk(&configured, &name, &format, size_gb, &preallocation) {
                Ok(path) => {
                    let disks = qemu::list_managed_disks(&configured);
                    ok(json!({"created": path.to_string_lossy(), "disks": disks}))
                }
                Err(error) => fail(error),
            }
        }

        "disk_info" => {
            let Some(path) = get_str(payload, "path") else {
                return fail("مسیر دیسک ارسال نشده است.".to_owned());
            };
            let configured = lock(&state.data).qemu_path.clone();
            match qemu::disk_info_json(&configured, &path) {
                Ok(info) => ok(json!({"info": info})),
                Err(error) => fail(error),
            }
        }

        "resize_disk" => {
            let Some(path) = get_str(payload, "path") else {
                return fail("مسیر دیسک ارسال نشده است.".to_owned());
            };
            let add_gb = get_u64(payload, "add_gb").unwrap_or(0) as u32;
            let configured = lock(&state.data).qemu_path.clone();
            match qemu::resize_disk(&configured, &path, add_gb) {
                Ok(()) => {
                    let disks = qemu::list_managed_disks(&configured);
                    ok(json!({"resized": true, "disks": disks}))
                }
                Err(error) => fail(error),
            }
        }

        "delete_disk" => {
            let Some(path) = get_str(payload, "path") else {
                return fail("مسیر دیسک ارسال نشده است.".to_owned());
            };
            match qemu::delete_disk_file(&path) {
                Ok(()) => {
                    let configured = lock(&state.data).qemu_path.clone();
                    let disks = qemu::list_managed_disks(&configured);
                    ok(json!({"deleted": true, "disks": disks}))
                }
                Err(error) => fail(error),
            }
        }

        "check_updates" => {
            let report = updater::check_for_update();
            {
                let mut data = lock(&state.data);
                data.settings.last_update_check = updater::now_unix();
                let _ = config::save_data(&data);
            }
            *lock(&state.update) = Some(report.clone());
            ok(report)
        }

        "open_url" => {
            let Some(url) = get_str(payload, "url") else {
                return fail("لینک ارسال نشده است.".to_owned());
            };
            match vmrun::open_url(&url) {
                Ok(()) => ok(json!({"opened": true})),
                Err(error) => fail(error),
            }
        }

        "open_data_dir" => match vmrun::open_in_file_manager(&config::data_dir()) {
            Ok(()) => ok(json!({"opened": true})),
            Err(error) => fail(error),
        },

        _ => fail(format!("فرمان ناشناخته: {cmd}")),
    }
}
