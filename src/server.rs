// PersianVM — a small local HTTP server that serves the embedded frontend and
// dispatches JSON API commands. Binding happens on 127.0.0.1 with a random
// port, so the UI never touches the network beyond the local machine.

use crate::api;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::thread;

const INDEX_HTML: &[u8] = include_bytes!("../assets/frontend/index.html");
const STYLE_CSS: &[u8] = include_bytes!("../assets/frontend/style.css");
const APP_JS: &[u8] = include_bytes!("../assets/frontend/app.js");
const ROOYIN_TTF: &[u8] = include_bytes!("../assets/frontend/fonts/rooyin.ttf");
const ICON_PNG: &[u8] = include_bytes!("../assets/icon.png");

fn mime_for(path: &str) -> &'static str {
    if path.ends_with(".html") {
        "text/html; charset=utf-8"
    } else if path.ends_with(".css") {
        "text/css; charset=utf-8"
    } else if path.ends_with(".js") {
        "application/javascript; charset=utf-8"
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

fn static_response(path: &str) -> Option<(u16, &'static str, Vec<u8>)> {
    match path {
        "/" | "/index.html" => Some((200, mime_for("/index.html"), INDEX_HTML.to_vec())),
        "/style.css" => Some((200, mime_for("/style.css"), STYLE_CSS.to_vec())),
        "/app.js" => Some((200, mime_for("/app.js"), APP_JS.to_vec())),
        "/fonts/rooyin.ttf" => Some((200, mime_for("/fonts/rooyin.ttf"), ROOYIN_TTF.to_vec())),
        "/icon.png" => Some((200, mime_for("/icon.png"), ICON_PNG.to_vec())),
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
    let path = percent_decode(raw_path.split('?').next().unwrap_or("/"));

    let mut content_length: usize = 0;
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

    let mut body = vec![0_u8; content_length];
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

    let head = format!(
        "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        status,
        content_type,
        payload.len()
    );
    if stream.write_all(head.as_bytes()).is_err() {
        return;
    }
    if stream.write_all(&payload).is_err() {
        return;
    }
    let _ = stream.flush();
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
