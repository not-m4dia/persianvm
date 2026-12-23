// PersianVM — shared library crate.
// The local HTTP server (server.rs), the JSON API (api.rs), configuration
// (config.rs), QEMU helpers (qemu.rs), VM runner (vmrun.rs) and the update
// checker (updater.rs) are platform-independent and live here.
//
// Platform shells:
//   * Desktop (Windows / Linux / macOS): src/main.rs creates a tao window
//     with a wry WebView pointing at the local server URL.
//   * Android: MainActivity.java loads libpersianvm.so and calls the JNI
//     entry point in src/android.rs, then renders the same URL in the system
//     android.webkit.WebView.

pub mod api;
pub mod config;
pub mod qemu;
pub mod server;
pub mod updater;
pub mod vmrun;

#[cfg(target_os = "android")]
pub mod android;
