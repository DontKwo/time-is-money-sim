#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod server;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

use adt_tauri_host::{
    acquire_single_instance, attach_parent_console_if_needed, bind_loopback_port, HostCliOptions,
};
use lifesim_core::charts::render_net_worth_svg;
use lifesim_core::export::{build_html_report, export_ledger_to_sqlite, write_svg_as_png};
use lifesim_core::{parse_scenario_yaml, run_simulation, ScenarioModel};

#[tauri::command]
fn engine_dispatch(op: String, payload: String) -> Result<String, String> {
    server::dispatch_op(&op, &payload)
}

#[tauri::command]
fn export_artifact(kind: String, scenario_json: String, svg_text: String) -> Result<String, String> {
    let mut scen: ScenarioModel =
        serde_json::from_str(&scenario_json).map_err(|e| format!("Invalid scenario: {e}"))?;
    scen.normalize_and_validate()?;
    let ledger = run_simulation(&scen, true).map_err(|e| e.to_string())?;
    let base_dir = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));

    match kind.as_str() {
        "png" => {
            let out = base_dir.join("timeismoneysim_chart.png");
            let svg = if svg_text.trim().is_empty() {
                render_net_worth_svg(&ledger, false)
            } else {
                svg_text
            };
            write_svg_as_png(&svg, &out)?;
            Ok(out.display().to_string())
        }
        "html" => {
            let out = base_dir.join("timeismoneysim_report.html");
            std::fs::write(&out, build_html_report(&ledger)).map_err(|e| e.to_string())?;
            Ok(out.display().to_string())
        }
        "sqlite" => {
            let out = base_dir.join("timeismoneysim_ledger.db");
            export_ledger_to_sqlite(&ledger, &out)?;
            Ok(out.display().to_string())
        }
        other => Err(format!("Unsupported export kind: {other}")),
    }
}

#[tauri::command]
fn quit_app(app: tauri::AppHandle) {
    app.exit(0);
}

fn take_screenshot(out_path: &Path) -> i32 {
    let Ok(listener) = bind_loopback_port(None) else {
        eprintln!("Failed to bind screenshot loopback server");
        return 1;
    };
    let Ok(addr) = listener.local_addr() else {
        return 1;
    };
    std::thread::spawn(move || server::run_accept_loop(listener));

    let url = format!("http://{addr}/");
    let mut browsers = vec![PathBuf::from("msedge.exe"), PathBuf::from("chrome.exe")];
    if let Some(pf86) = std::env::var_os("ProgramFiles(x86)") {
        browsers.push(
            PathBuf::from(pf86)
                .join("Microsoft")
                .join("Edge")
                .join("Application")
                .join("msedge.exe"),
        );
    }
    for browser in browsers {
        if let Some(parent) = out_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let res = Command::new(&browser)
            .args([
                "--headless=new",
                "--disable-gpu",
                "--window-size=1280,800",
                &format!("--screenshot={}", out_path.display()),
                &url,
            ])
            .status();
        if res.is_ok_and(|s| s.success()) && out_path.is_file() {
            println!("Screenshot captured: {}", out_path.display());
            return 0;
        }
    }
    eprintln!("Could not find headless Edge/Chrome for --screenshot");
    1
}

fn main() {
    let raw_args: Vec<String> = std::env::args().skip(1).collect();

    if raw_args.iter().any(|a| a == "--self-test") {
        attach_parent_console_if_needed(&HostCliOptions {
            self_test: true,
            ..Default::default()
        });
        let yaml = lifesim_core::embedded_scenario_yaml("example_mvp.yaml").expect("mvp scenario");
        let scen = parse_scenario_yaml(yaml, None, None).expect("parse mvp");
        let ledger = run_simulation(&scen, true).expect("run mvp");
        let nw = ledger.metrics.net_worth.map(|n| n.ending).unwrap_or(0.0);
        println!(
            "SELF_TEST_OK time-is-money-sim {} days={} nw={nw:.2}",
            env!("CARGO_PKG_VERSION"),
            ledger.daily_records.len()
        );
        let _ = std::io::stdout().flush();
        return;
    }

    if let Some(pos) = raw_args
        .iter()
        .position(|a| a == "--headless" || a == "--headless-server")
    {
        attach_parent_console_if_needed(&HostCliOptions {
            headless: true,
            ..Default::default()
        });
        let port = raw_args.get(pos + 1).and_then(|s| s.parse::<u16>().ok());
        if let Err(err) = server::serve_headless(port) {
            eprintln!("Headless server error: {err}");
            std::process::exit(1);
        }
        return;
    }

    if let Some(pos) = raw_args
        .iter()
        .position(|a| a == "--screenshot" || a.starts_with("--screenshot="))
    {
        attach_parent_console_if_needed(&HostCliOptions {
            screenshot: Some(PathBuf::from("out.png")),
            ..Default::default()
        });
        let target = raw_args[pos]
            .strip_prefix("--screenshot=")
            .map(PathBuf::from)
            .or_else(|| raw_args.get(pos + 1).map(PathBuf::from))
            .unwrap_or_else(|| PathBuf::from("assets/screenshots/01_dashboard_dark.png"));
        std::process::exit(take_screenshot(&target));
    }

    let _guard = match acquire_single_instance("time-is-money-sim") {
        Ok(g) => g,
        Err(_) => {
            return;
        }
    };

    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            engine_dispatch,
            export_artifact,
            quit_app
        ])
        .run(tauri::generate_context!())
        .expect("error while running TimeIsMoneySim application");
}
