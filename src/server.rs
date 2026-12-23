// PersianVM — a small local HTTP server that serves the embedded frontend and
// dispatches JSON API commands. Binding happens on 127.0.0.1 with a random
// port, so the UI never touches the network beyond the local machine.
//
// The Android build additionally exposes the embedded v86 engine files
// (WebAssembly x86 emulator) plus streaming routes that let the frontend load
// disk images and save/load full machine states without buffering a whole
// image in memory.

use crate::{api, config};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::Arc;
use std::thread;

const INDEX_HTML: &[u8] = include_bytes!("../assets/frontend/index.html");
const STYLE_CSS: &[u8] = include_bytes!("../assets/frontend/style.css");
const APP_JS: &[u8] = include_bytes!("../assets/frontend/app.js");
const VM86_JS: &[u8] = include_bytes!("../assets/frontend/vm86.js");
const ROOYIN_TTF: &[u8] = include_bytes!("../assets/frontend/fonts/rooyin.ttf");
const ICON_PNG: &[u8] = include_bytes!("../assets/icon.png");

// v86 engine (BSD-2 licensed, https://github.com/copy/v86)
const V86_LIB_JS: &[u8] = include_bytes!("../assets/v86/libv86.js");
const V86_WASM: &[u8] = include_bytes!("../assets/v86/v86.wasm");
const V86_SEABIOS: &[u8] = include_bytes!("../assets/v86/seabios.bin");
const V86_VGABIOS: &[u8] = include_bytes!("../assets/v86/vgabios.bin");

/// Hard limits for streamed uploads (machine states can approach the guest
/// RAM size; images stay practical for phone flash storage).
const MAX_UPLOAD_BYTES: u64 = 512 * 1024 * 1024;

fn mime_for(path: &str) -> &'static str {
    if path.ends_with(".html") {
        "text/html; charset=utf-8"
    } else if path.ends_with(".css") {
        "text/css; charset=utf-8"
    } else if path.ends_with(".js") {
        "application/javascript; charset=utf-8"
    } else if path.ends_with(".wasm") {
        "application/wasm"
    } else if path.ends_with(".ttf") {
        "font/ttf"
    } else if path.ends_with(".png") {
        "image/png"
    } else if path.ends_with(".ico") {
        "image/x-icon"
    } else if path.ends_with(".svg") {
        "image/svg+xml"
    } else {
        "application/octet-stream"
    }
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut output = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            let hex = &input[index + 1..index + 3];
            if let Ok(value) = u8::from_str_radix(hex, 16) {
                output.push(value);
                index += 3;
                continue;
            }
        }
        output.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&output).to_string()
}

/// Extract and percent-decode one query parameter (name=...&...).
fn query_param(query: &str, key: &str) -> Option<String> {
    for pair in query.split('&') {
        let (name, value) = pair.split_once('=')?;
        if name == key {
            return Some(percent_decode(value));
        }
    }
    None
}

/// Only safe, flat file names are accepted for streamed files: ASCII letters,
/// digits, dot, dash and underscore. Prevents path traversal of any kind.
fn sanitize_file_name(raw: &str) -> Option<String> {
    let cleaned: String = raw
        .trim()
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-' | '_'))
        .collect();
    if cleaned.is_empty() || cleaned.starts_with('.') || cleaned.contains("..") {
        None
    } else {
        Some(cleaned)
    }
}

fn static_response(path: &str) -> Option<(u16, &'static str, Vec<u8>)> {
    match path {
        "/" | "/index.html" => Some((200, mime_for("/index.html"), INDEX_HTML.to_vec())),
        "/style.css" => Some((200, mime_for("/style.css"), STYLE_CSS.to_vec())),
        "/app.js" => Some((200, mime_for("/app.js"), APP_JS.to_vec())),
        "/vm86.js" => Some((200, mime_for("/vm86.js"), VM86_JS.to_vec())),
        "/fonts/rooyin.ttf" => Some((200, mime_for("/fonts/rooyin.ttf"), ROOYIN_TTF.to_vec())),
        "/icon.png" => Some((200, mime_for("/icon.png"), ICON_PNG.to_vec())),
        "/v86/libv86.js" => Some((200, mime_for("/v86/libv86.js"), V86_LIB_JS.to_vec())),
        "/v86/v86.wasm" => Some((200, mime_for("/v86/v86.wasm"), V86_WASM.to_vec())),
        "/v86/seabios.bin" => Some((200, mime_for("/v86/seabios.bin"), V86_SEABIOS.to_vec())),
        "/v86/vgabios.bin" => Some((200, mime_for("/v86/vgabios.bin"), V86_VGABIOS.to_vec())),
        _ => None,
    }
}

fn handle_api(state: &Arc<api::AppState>, body: &[u8]) -> (u16, String, Vec<u8>) {
    let parsed: serde_json::Value = match serde_json::from_slice(body) {
        Ok(value) => value,
        Err(error) => {
            let reply = serde_json::json!({"ok": false, "error": format!("درخواست JSON معتبر نبود: {error}")});
            return (200, "application/json; charset=utf-8".to_owned(), serde_json::to_vec(&reply).unwrap_or_default());
        }
    };
    let cmd = parsed.get("cmd").and_then(|value| value.as_str()).unwrap_or("").to_owned();
    let (status, reply) = api::handle_command(state, &cmd, &parsed);
    let bytes = serde_json::to_vec(&reply).unwrap_or_default();
    (status, "application/json; charset=utf-8".to_owned(), bytes)
}

fn json_response(status: u16, value: &serde_json::Value) -> (u16, String, Vec<u8>) {
    (
        status,
        "application/json; charset=utf-8".to_owned(),
        serde_json::to_vec(value).unwrap_or_default(),
    )
}

/// Stream one local file to the client: the response head is written first
/// (with the exact Content-Length), then the file is copied in 64 KB chunks
/// so even a 512 MB image never sits fully in RAM.
fn stream_file_response(
    stream: &mut TcpStream,
    path: &std::path::Path,
    download_name: Option<&str>,
) {
    let file = match std::fs::File::open(path) {
        Ok(file) => file,
        Err(_) => {
            let (status, mime, payload) = json_response(
                404,
                &serde_json::json!({"ok": false, "error": "فایل پیدا نشد."}),
            );
            let _ = write_head_and_body(stream, status, &mime, &payload);
            return;
        }
    };
    let length = file.metadata().map(|m| m.len()).unwrap_or(0);
    let disposition = download_name
        .map(|name| format!("\r\nContent-Disposition: attachment; filename=\"{name}\""))
        .unwrap_or_default();
    let head = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: {}\r\nContent-Length: {length}\r\nCache-Control: no-store\r\nConnection: close{}\r\n\r\n",
        mime_for(&path.to_string_lossy()),
        disposition,
    );
    if stream.write_all(head.as_bytes()).is_err() {
        return;
    }
    let mut reader = std::io::BufReader::with_capacity(64 * 1024, file);
    let _ = std::io::copy(&mut reader, stream);
    let _ = stream.flush();
}

fn write_head_and_body(
    stream: &mut TcpStream,
    status: u16,
    content_type: &str,
    payload: &[u8],
) -> std::io::Result<()> {
    let head = format!(
        "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        status,
        content_type,
        payload.len()
    );
    stream.write_all(head.as_bytes())?;
    stream.write_all(payload)?;
    stream.flush()
}

/// Consume `content_length` bytes from the request reader and write them to
/// `target` (through a .part file + rename, so half uploads never land under
/// the final name).
fn read_body_to_file(
    reader: &mut BufReader<std::net::TcpStream>,
    content_length: u64,
    target: &std::path::Path,
) -> Result<(), String> {
    if content_length == 0 {
        return Err("بدنهٔ درخواست خالی است.".to_owned());
    }
    if content_length > MAX_UPLOAD_BYTES {
        return Err(format!(
            "حجم فایل بیش از حد مجاز است (حداکثر {} مگابایت).",
            MAX_UPLOAD_BYTES / (1024 * 1024)
        ));
    }
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("ساخت پوشهٔ مقصد ناموفق بود: {e}"))?;
    }
    let part = target.with_extension("part");
    let mut file =
        std::fs::File::create(&part).map_err(|e| format!("ساخت فایل مقصد ناموفق بود: {e}"))?;
    let mut remaining = content_length;
    let mut buffer = [0_u8; 64 * 1024];
    while remaining > 0 {
        let chunk = remaining.min(buffer.len() as u64) as usize;
        reader
            .read_exact(&mut buffer[..chunk])
            .map_err(|e| format!("دریافت داده ناقص ماند: {e}"))?;
        file.write_all(&buffer[..chunk])
            .map_err(|e| format!("نوشتن فایل ناموفق بود: {e}"))?;
        remaining -= chunk as u64;
    }
    file.flush()
        .map_err(|e| format!("نهایی‌سازی فایل ناموفق بود: {e}"))?;
    drop(file);
    if target.exists() {
        let _ = std::fs::remove_file(target);
    }
    std::fs::rename(&part, target).map_err(|e| format!("جایگزینی فایل نهایی ناموفق بود: {e}"))
}

enum StreamRoute {
    ServeImage,
    ServeState,
    UploadImage,
    SaveState,
}

fn stream_route(method: &str, path: &str) -> Option<StreamRoute> {
    match (method, path) {
        ("GET", "/v86/image") => Some(StreamRoute::ServeImage),
        ("GET", "/v86/state") => Some(StreamRoute::ServeState),
        ("POST", "/api/upload-image") => Some(StreamRoute::UploadImage),
        ("POST", "/api/v86-state") => Some(StreamRoute::SaveState),
        _ => None,
    }
}

fn handle_stream_route(
    route: &StreamRoute,
    query: &str,
    content_length: u64,
    reader: &mut BufReader<std::net::TcpStream>,
    stream: &mut TcpStream,
) {
    let name = query_param(query, "name").unwrap_or_default();
    let Some(clean) = sanitize_file_name(&name) else {
        let (status, mime, payload) = json_response(
            400,
            &serde_json::json!({"ok": false, "error": "نام فایل نامعتبر است."}),
        );
        let _ = write_head_and_body(stream, status, &mime, &payload);
        return;
    };

    match route {
        StreamRoute::ServeImage => {
            let path = config::disks_dir().join(&clean);
            stream_file_response(stream, &path, None);
        }
        StreamRoute::ServeState => {
            let path = config::data_dir().join("v86-states").join(format!("{clean}.v86state"));
            stream_file_response(stream, &path, Some(&format!("{clean}.v86state")));
        }
        StreamRoute::UploadImage | StreamRoute::SaveState => {
            let target: PathBuf = match route {
                StreamRoute::UploadImage => config::disks_dir().join(&clean),
                StreamRoute::SaveState => config::data_dir()
                    .join("v86-states")
                    .join(format!("{clean}.v86state")),
                _ => unreachable!(),
            };
            let result = read_body_to_file(reader, content_length, &target);
            let (status, payload) = match result {
                Ok(()) => (
                    200,
                    serde_json::json!({
                        "ok": true,
                        "name": target.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
                        "size": std::fs::metadata(&target).map(|m| m.len()).unwrap_or(0),
                        "path": target.to_string_lossy(),
                    }),
                ),
                Err(error) => (400, serde_json::json!({"ok": false, "error": error})),
            };
            let (status, mime, payload) = json_response(status, &payload);
            let _ = write_head_and_body(stream, status, &mime, &payload);
        }
    }
}

fn handle_connection(mut stream: TcpStream, state: Arc<api::AppState>) {
    let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(30)));
    let read_stream = match stream.try_clone() {
        Ok(clone) => clone,
        Err(_) => return,
    };
    let mut reader = BufReader::new(read_stream);

    let mut request_line = String::new();
    if reader.read_line(&mut request_line).is_err() {
        return;
    }
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("").to_ascii_uppercase();
    let raw_path = parts.next().unwrap_or("/").to_owned();
    let (raw_path_only, query) = match raw_path.split_once('?') {
        Some((path, query)) => (path.to_owned(), query.to_owned()),
        None => (raw_path.clone(), String::new()),
    };
    let path = percent_decode(&raw_path_only);

    let mut content_length: u64 = 0;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).is_err() {
            return;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            break;
        }
        if let Some((name, value)) = trimmed.split_once(':') {
            if name.trim().eq_ignore_ascii_case("content-length") {
                content_length = value.trim().parse().unwrap_or(0);
            }
        }
    }

    // Streaming endpoints bypass the buffered body path so that large images
    // and machine states never allocate their full size in memory.
    if let Some(route) = stream_route(&method, &path) {
        handle_stream_route(&route, &query, content_length, &mut reader, &mut stream);
        return;
    }

    let mut body = vec![0_u8; content_length.min(64 * 1024 * 1024) as usize];
    if content_length > 0 && reader.read_exact(&mut body).is_err() {
        return;
    }

    let (status, content_type, payload) = if path == "/api" || path.starts_with("/api/") {
        if method == "POST" || method == "GET" {
            handle_api(&state, &body)
        } else {
            (
                405,
                "application/json; charset=utf-8".to_owned(),
                serde_json::to_vec(&serde_json::json!({"ok": false, "error": "متد پشتیبانی نمی‌شود"}))
                    .unwrap_or_default(),
            )
        }
    } else if method == "GET" {
        match static_response(&path) {
            Some((status, mime, bytes)) => (status, mime.to_owned(), bytes),
            None => (
                404,
                "text/plain; charset=utf-8".to_owned(),
                b"not found".to_vec(),
            ),
        }
    } else {
        (405, "text/plain; charset=utf-8".to_owned(), b"method not allowed".to_vec())
    };

    let _ = write_head_and_body(&mut stream, status, &content_type, &payload);
}

/// Bind a random local port and serve forever in background threads.
/// Returns the chosen port.
pub fn start(state: Arc<api::AppState>) -> std::io::Result<u16> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let port = listener.local_addr()?.port();
    thread::spawn(move || {
        for stream in listener.incoming() {
            match stream {
                Ok(stream) => {
                    let state = state.clone();
                    thread::spawn(move || handle_connection(stream, state));
                }
                Err(_) => continue,
            }
        }
    });
    Ok(port)
}
