// PersianVM — Android JNI bridge.
//
// MainActivity.java (android/java/com/persianvm/app/MainActivity.java) loads
// libpersianvm.so on startup and calls startServer() with its writable files
// directory. The Rust side pins the data directory, boots the exact same
// loopback HTTP server used on desktop, and returns the local URL; the
// Activity then renders it inside the system WebView. No QEMU/VM behavior
// changes on Android — the QEMU gate applies exactly like on Linux.

use crate::{api, config, server};
use jni::objects::{JClass, JString};
use jni::sys::jstring;
use jni::JNIEnv;
use std::sync::{Arc, OnceLock};

static STATE: OnceLock<Arc<api::AppState>> = OnceLock::new();

/// Called once by MainActivity.onCreate. Returns the local URL of the
/// embedded server, or a string starting with "ERROR:" on failure.
#[no_mangle]
pub extern "system" fn Java_com_persianvm_app_MainActivity_startServer(
    mut env: JNIEnv,
    _class: JClass,
    files_dir: JString,
) -> jstring {
    let dir: String = env
        .get_string(&files_dir)
        .map(|value| value.into())
        .unwrap_or_default();
    if !dir.trim().is_empty() {
        config::set_data_dir_override(std::path::PathBuf::from(dir));
    }

    let state = STATE.get_or_init(api::new_state).clone();
    let url = match server::start(state) {
        Ok(port) => format!("http://127.0.0.1:{port}/"),
        Err(error) => format!("ERROR: {error}"),
    };

    env.new_string(url)
        .map(|value| value.into_raw())
        .unwrap_or(std::ptr::null_mut())
}
