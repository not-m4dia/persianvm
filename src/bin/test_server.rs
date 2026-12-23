// PersianVM — headless host helper for smoke-testing the HTTP server and the
// embedded frontend in a desktop browser, without building the tao/wry shell
// (which needs GTK/WebKit development packages):
//
//   cargo run --bin persianvm-test-server --no-default-features
//
// It boots the exact same server + API the desktop and Android builds use and
// prints the local URL. Data lives in ./tmp-persianvm-test/ while running.

use persianvm::{api, server};
use std::time::Duration;

fn main() {
    let manifest = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let data_dir = manifest.join("tmp-persianvm-test");
    std::fs::create_dir_all(&data_dir).expect("create test data dir");
    persianvm::config::set_data_dir_override(data_dir);

    // PERSIANVM_FAKE_OS=android simulates the Android UI in a desktop browser.
    if let Ok(os) = std::env::var("PERSIANVM_FAKE_OS") {
        if !os.is_empty() {
            persianvm::api::set_os_override(&os);
            println!("PERSIANVM_FAKE_OS={os}");
        }
    }

    let state = api::new_state();
    let port = match server::start(state) {
        Ok(port) => port,
        Err(error) => {
            eprintln!("server failed to start: {error}");
            std::process::exit(1);
        }
    };
    println!("PERSIANVM_TEST_URL=http://127.0.0.1:{port}/");
    loop {
        std::thread::sleep(Duration::from_secs(3600));
    }
}
