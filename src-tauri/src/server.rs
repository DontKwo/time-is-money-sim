use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::thread;

use adt_tauri_host::bind_loopback_port;

const EMBEDDED_HTML: &str = include_str!("../../ui/dist/index.html");
const EMBEDDED_ICON: &[u8] = include_bytes!("../../assets/icon.png");

pub fn dispatch_op(op: &str, payload: &str) -> Result<String, String> {
    match op {
        "list_presets" => Ok(lifesim_core::api::presets_catalog_json()),
        "parse_yaml" => lifesim_core::api::parse_yaml_to_json(payload),
        "to_yaml" => lifesim_core::api::scenario_json_to_yaml(payload),
        "validate_yaml" => Ok(lifesim_core::api::validate_yaml_json(payload)),
        "simulate" => lifesim_core::api::simulate_api(payload),
        "monte_carlo" => lifesim_core::api::monte_carlo_api(payload),
        "sensitivity" => lifesim_core::api::sensitivity_api(payload),
        "backtest" => lifesim_core::api::backtest_api(payload),
        "crisis" => lifesim_core::api::crisis_api(payload),
        "compare" => lifesim_core::api::compare_api(payload),
        other => Err(format!("Unknown dispatch op: {other}")),
    }
}

fn write_http(mut stream: TcpStream, status: &str, content_type: &str, body: &[u8]) {
    let header = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(header.as_bytes());
    let _ = stream.write_all(body);
    let _ = stream.flush();
}

fn handle_client(stream: TcpStream) {
    let Ok(reader_stream) = stream.try_clone() else { return };
    let mut reader = BufReader::new(reader_stream);
    let mut req_line = String::new();
    if reader.read_line(&mut req_line).is_err() || req_line.is_empty() {
        return;
    }
    let parts: Vec<&str> = req_line.split_whitespace().collect();
    if parts.len() < 2 {
        return;
    }
    let path = parts[1];

    let mut content_len = 0usize;
    loop {
        let mut hline = String::new();
        if reader.read_line(&mut hline).is_err() || hline.trim().is_empty() {
            break;
        }
        if let Some((k, v)) = hline.split_once(':') {
            if k.eq_ignore_ascii_case("content-length") {
                content_len = v.trim().parse().unwrap_or(0);
            }
        }
    }

    let mut body = String::new();
    if content_len > 0 && content_len <= 4 * 1024 * 1024 {
        let mut buf = vec![0u8; content_len];
        if reader.read_exact(&mut buf).is_ok() {
            body = String::from_utf8_lossy(&buf).to_string();
        }
    }

    if path == "/" || path == "/index.html" {
        write_http(stream, "200 OK", "text/html; charset=utf-8", EMBEDDED_HTML.as_bytes());
        return;
    }
    if path == "/icon.png" || path == "/favicon.ico" {
        write_http(stream, "200 OK", "image/png", EMBEDDED_ICON);
        return;
    }
    if let Some(op) = path.strip_prefix("/api/dispatch?op=") {
        match dispatch_op(op, &body) {
            Ok(json) => write_http(stream, "200 OK", "application/json; charset=utf-8", json.as_bytes()),
            Err(err) => write_http(
                stream,
                "400 Bad Request",
                "application/json; charset=utf-8",
                serde_json::json!({ "error": err }).to_string().as_bytes(),
            ),
        }
        return;
    }
    write_http(stream, "404 Not Found", "text/plain", b"Not Found");
}

pub fn run_accept_loop(listener: TcpListener) {
    for stream in listener.incoming().flatten() {
        thread::spawn(move || handle_client(stream));
    }
}

pub fn serve_headless(preferred_port: Option<u16>) -> Result<(), String> {
    let listener = bind_loopback_port(preferred_port).map_err(|e| e.to_string())?;
    let addr = listener.local_addr().map_err(|e| e.to_string())?;
    println!("LISTENING http://{addr}/");
    let _ = std::io::stdout().flush();
    run_accept_loop(listener);
    Ok(())
}
