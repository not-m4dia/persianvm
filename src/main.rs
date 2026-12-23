// PersianVM 0.2.x — the desktop shell (Windows / Linux / macOS).
// The user interface is a WebView (WebView2 on Windows, WebKitGTK on Linux)
// rendered from embedded HTML/CSS/JS files and talking to the Rust backend
// through a local loopback HTTP API. The Android APK renders the same UI in
// the system WebView and boots the same server through src/android.rs.

use persianvm::{api, server};

use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoop};
use tao::window::{Icon, WindowBuilder};

fn main() {
    // On Linux, fail with a clear message instead of a GTK panic when the
    // program is started on a headless machine (SSH session, server, cron).
    if cfg!(target_os = "linux") {
        let has_display = std::env::var_os("WAYLAND_DISPLAY").is_some()
            || std::env::var_os("DISPLAY").is_some();
        if !has_display {
            eprintln!("PersianVM needs a graphical desktop session.");
            eprintln!("این برنامه باید داخل میزکار گرافیکی اجرا شود (متغیر DISPLAY یا WAYLAND_DISPLAY تنظیم نیست).");
            return;
        }
    }

    let state = api::new_state();
    let port = match server::start(state) {
        Ok(port) => port,
        Err(error) => {
            eprintln!("PersianVM could not start its local API server: {error}");
            return;
        }
    };
    let url = format!("http://127.0.0.1:{port}/");

    let event_loop = EventLoop::new();

    let icon_bytes = include_bytes!("../assets/icon256.rgba");
    let icon = Icon::from_rgba(icon_bytes.to_vec(), 256, 256).ok();

    let builder = WindowBuilder::new()
        .with_title("PersianVM")
        .with_inner_size(LogicalSize::new(1200.0_f64, 780.0_f64))
        .with_min_inner_size(LogicalSize::new(960.0_f64, 620.0_f64))
        .with_resizable(true);
    let builder = match icon {
        Some(icon) => builder.with_window_icon(Some(icon)),
        None => builder,
    };
    let window = match builder.build(&event_loop) {
        Ok(window) => window,
        Err(error) => {
            eprintln!("PersianVM could not create its window: {error}");
            return;
        }
    };

    // Keep the WebView alive for the whole lifetime of the window.
    let _webview = match wry::WebViewBuilder::new()
        .with_url(&url)
        .with_devtools(cfg!(debug_assertions))
        .build(&window)
    {
        Ok(webview) => webview,
        Err(error) => {
            eprintln!("PersianVM could not create its WebView: {error}");
            return;
        }
    };

    event_loop.run(move |event, _target, control_flow| {
        *control_flow = ControlFlow::Wait;
        if let Event::WindowEvent {
            event: WindowEvent::CloseRequested,
            ..
        } = event
        {
            *control_flow = ControlFlow::Exit;
        }
    });
}
