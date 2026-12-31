use indexmap::IndexMap;
use lifesim_core::analytics::{
    compare_scenarios, run_batch, run_historical_backtest, run_monte_carlo,
    run_sensitivity_analysis, run_sensitivity_grid, HISTORICAL_DATA_SOURCE,
};
use lifesim_core::charts::{
    render_balances_svg, render_cashflow_svg, render_comparison_svg, render_compounding_svg,
    render_monte_carlo_svg, render_net_worth_svg, render_tornado_svg,
};
use lifesim_core::export::{build_html_report, export_ledger_to_sqlite, write_svg_as_png};
use lifesim_core::{
    load_scenario_from_path, run_simulation, validate_scenario_yaml_str,
};
use std::fs;
use std::path::{Path, PathBuf};

fn print_help() {
    println!(
        "Usage: lifesim [scenario] [options]\n\
        Options:\n\
          validate <file>           Validate a scenario YAML file\n\
          --validate                Validate the scenario argument\n\
          --set KEY=VAL             Override scenario key path (repeatable)\n\
          --out-ledger PATH         Export transaction ledger CSV\n\
          --out-daily PATH          Export daily balance snapshot CSV\n\
          --out-summary PATH        Export JSON summary metrics and goals\n\
          --out-plot PATH           Render account balances PNG plot\n\
          --charts-dir DIR          Render PNG suite (balances, net_worth, monthly_cashflow, compounding)\n\
          --monte-carlo N           Run N Monte Carlo trials\n\
          --out-mc-plot PATH        Output Monte Carlo fan PNG path\n\
          --backtest [WEIGHT]       Run NYU Stern 1928-2025 historical backtest (default 1.0)\n\
          --compare FILES...        Compare scenario against other YAML files\n\
          --out-compare-plot PATH   Output scenario comparison PNG path\n\
          --sensitivity [PARAM..]   Run sensitivity tornado or parameter grid sweep\n\
          --out-tornado-plot PATH   Output sensitivity tornado PNG path\n\
          --out-sqlite PATH         Export ledger & daily records to SQLite database\n\
          --out-html PATH           Generate standalone HTML report\n\
          --out-jsonl PATH          Export JSON-Lines ledger\n\
          --real-dollars            Deflate output values to constant start-date dollars\n\
          --batch GLOB              Run batch simulation over scenario glob\n\
          --out-batch-csv PATH      Export batch comparison table CSV\n\
          --self-test               Run quick internal verification check\n\
          -V, --version             Print version and exit\n\
          -h, --help                Show help and exit"
    );
}

fn is_flag(arg: &str) -> bool {
    arg.starts_with('-')
}

fn format_money(v: f64) -> String {
    let abs = v.abs();
    let sign = if v < 0.0 { "-" } else { "" };
    let whole = abs.trunc() as u64;
    let cents = ((abs - abs.trunc()) * 100.0).round() as u64;
    let s = whole.to_string();
    let mut rev = String::with_capacity(s.len() + s.len() / 3);
    for (i, ch) in s.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            rev.push(',');
        }
        rev.push(ch);
    }
    let grouped: String = rev.chars().rev().collect();
    format!("{sign}${grouped}.{cents:02}")
}

fn run_cli(raw_args: &[String]) -> Result<i32, String> {
    if raw_args.is_empty() || raw_args.iter().any(|a| a == "-h" || a == "--help") {
        print_help();
        return Ok(0);
    }
    if raw_args.iter().any(|a| a == "-V" || a == "--version") {
        println!("lifesim {}", env!("CARGO_PKG_VERSION"));
        return Ok(0);
    }
    if raw_args.iter().any(|a| a == "--self-test") {
        let yaml = lifesim_core::embedded_scenario_yaml("example_mvp.yaml")
            .ok_or_else(|| "missing embedded mvp scenario".to_string())?;
        let scen = lifesim_core::parse_scenario_yaml(yaml, None, None)?;
        let ledger = run_simulation(&scen, true).map_err(|e| e.to_string())?;
        let nw = ledger.metrics.net_worth.map(|n| n.ending).unwrap_or(0.0);
        println!("SELF_TEST_OK lifesim {} days={} nw={nw:.2}", env!("CARGO_PKG_VERSION"), ledger.daily_records.len());
        return Ok(0);
    }

    let mut pos_args: Vec<String> = Vec::new();
    let mut overrides: Vec<String> = Vec::new();
    let mut validate_flag = false;
    let mut real_dollars = false;
    let mut out_ledger: Option<PathBuf> = None;
    let mut out_daily: Option<PathBuf> = None;
    let mut out_summary: Option<PathBuf> = None;
    let mut out_plot: Option<PathBuf> = None;
    let mut charts_dir: Option<PathBuf> = None;
    let mut monte_carlo: Option<usize> = None;
    let mut out_mc_plot = PathBuf::from("mc_fan.png");
    let mut backtest: Option<f64> = None;
    let mut compare_files: Option<Vec<String>> = None;
    let mut out_compare_plot = PathBuf::from("compare.png");
    let mut sensitivity: Option<Vec<String>> = None;
    let mut out_tornado_plot = PathBuf::from("tornado.png");
    let mut out_sqlite: Option<PathBuf> = None;
    let mut out_html: Option<PathBuf> = None;
    let mut out_jsonl: Option<PathBuf> = None;
    let mut batch_pattern: Option<String> = None;
    let mut out_batch_csv: Option<PathBuf> = None;

    let mut i = 0;
    while i < raw_args.len() {
        let a = &raw_args[i];
        match a.as_str() {
            "--validate" => { validate_flag = true; i += 1; }
            "--real-dollars" => { real_dollars = true; i += 1; }
            "--set" => {
                let v = raw_args.get(i + 1).ok_or("--set requires a key=value argument")?;
                overrides.push(v.clone());
                i += 2;
            }
            "--out-ledger" => { out_ledger = Some(PathBuf::from(raw_args.get(i + 1).ok_or("--out-ledger requires path")?)); i += 2; }
            "--out-daily" => { out_daily = Some(PathBuf::from(raw_args.get(i + 1).ok_or("--out-daily requires path")?)); i += 2; }
            "--out-summary" => { out_summary = Some(PathBuf::from(raw_args.get(i + 1).ok_or("--out-summary requires path")?)); i += 2; }
            "--out-plot" => { out_plot = Some(PathBuf::from(raw_args.get(i + 1).ok_or("--out-plot requires path")?)); i += 2; }
            "--charts-dir" => { charts_dir = Some(PathBuf::from(raw_args.get(i + 1).ok_or("--charts-dir requires dir")?)); i += 2; }
            "--monte-carlo" => {
                let n: usize = raw_args.get(i + 1).ok_or("--monte-carlo requires N")?.parse().map_err(|_| "Invalid --monte-carlo count")?;
                monte_carlo = Some(n);
                i += 2;
            }
            "--out-mc-plot" => { out_mc_plot = PathBuf::from(raw_args.get(i + 1).ok_or("--out-mc-plot requires path")?); i += 2; }
            "--out-compare-plot" => { out_compare_plot = PathBuf::from(raw_args.get(i + 1).ok_or("--out-compare-plot requires path")?); i += 2; }
            "--out-tornado-plot" => { out_tornado_plot = PathBuf::from(raw_args.get(i + 1).ok_or("--out-tornado-plot requires path")?); i += 2; }
            "--out-sqlite" => { out_sqlite = Some(PathBuf::from(raw_args.get(i + 1).ok_or("--out-sqlite requires path")?)); i += 2; }
            "--out-html" => { out_html = Some(PathBuf::from(raw_args.get(i + 1).ok_or("--out-html requires path")?)); i += 2; }
            "--out-jsonl" => { out_jsonl = Some(PathBuf::from(raw_args.get(i + 1).ok_or("--out-jsonl requires path")?)); i += 2; }
            "--batch" => { batch_pattern = Some(raw_args.get(i + 1).ok_or("--batch requires glob")? .clone()); i += 2; }
            "--out-batch-csv" => { out_batch_csv = Some(PathBuf::from(raw_args.get(i + 1).ok_or("--out-batch-csv requires path")?)); i += 2; }
            "--backtest" => {
                if let Some(next) = raw_args.get(i + 1).filter(|s| !is_flag(s) && s.parse::<f64>().is_ok()) {
                    backtest = Some(next.parse::<f64>().expect("valid float"));
                    i += 2;
                } else {
                    backtest = Some(1.0);
                    i += 1;
                }
            }
            "--compare" => {
                let mut list = Vec::new();
                i += 1;
                while i < raw_args.len() && !is_flag(&raw_args[i]) {
                    list.push(raw_args[i].clone());
                    i += 1;
                }
                compare_files = Some(list);
            }
            "--sensitivity" => {
                let mut list = Vec::new();
                i += 1;
                while i < raw_args.len() && !is_flag(&raw_args[i]) {
                    list.push(raw_args[i].clone());
                    i += 1;
                }
                sensitivity = Some(list);
            }
            arg if is_flag(arg) => return Err(format!("Unknown argument: {arg}")),
            pos => {
                pos_args.push(pos.to_string());
                i += 1;
            }
        }
    }

    if let Some(pat_raw) = batch_pattern {
        let pat = if Path::new(&pat_raw).is_dir() {
            format!("{pat_raw}/*.yaml")
        } else {
            pat_raw
        };
        let paths: Vec<PathBuf> = glob::glob(&pat)
            .map_err(|e| format!("Invalid glob '{pat}': {e}"))?
            .filter_map(Result::ok)
            .collect();
        if paths.is_empty() {
            return Err(format!("Error: No scenarios found matching {pat}"));
        }
        println!("Running batch simulation for {} scenarios...", paths.len());
        let rows = run_batch(&paths)?;
        let mut csv_out = String::from("Scenario,Total Net Worth,Liquid Net Worth,Savings Rate,Lowest Checking Balance,Goals Achieved Count\n");
        for r in &rows {
            println!("{} | NW={} | Liquid={} | Goals={}", r.scenario, format_money(r.total_net_worth), format_money(r.liquid_net_worth), r.goals_achieved);
            csv_out.push_str(&format!("{},{:.2},{:.2},{:.4},{:.2},{}\n", r.scenario, r.total_net_worth, r.liquid_net_worth, r.savings_rate, r.lowest_checking, r.goals_achieved));
        }
        if let Some(csv_p) = out_batch_csv {
            fs::write(&csv_p, csv_out).map_err(|e| e.to_string())?;
            println!("Exported batch results to {}", csv_p.display());
        }
        return Ok(0);
    }

    let (is_validate_cmd, scenario_arg) = if pos_args.first().map(String::as_str) == Some("validate") {
        (true, pos_args.get(1).cloned())
    } else {
        (validate_flag, pos_args.first().cloned())
    };
    let scenario_str = scenario_arg.ok_or("scenario path is required unless --batch is provided")?;
    let scenario_path = PathBuf::from(&scenario_str);

    if is_validate_cmd {
        if !scenario_path.is_file() {
            return Err(format!("Error: Scenario file {scenario_str} not found."));
        }
        let text = fs::read_to_string(&scenario_path).map_err(|e| e.to_string())?;
        let errs = validate_scenario_yaml_str(&text, scenario_path.parent());
        if errs.is_empty() {
            println!("Validation successful: {scenario_str} is valid.");
            return Ok(0);
        }
        println!("Validation errors:");
        for err in errs {
            println!(" - {err}");
        }
        return Ok(1);
    }

    println!("Loading scenario from {scenario_str}...");
    let ov_slice = if overrides.is_empty() { None } else { Some(overrides.as_slice()) };
    let scenario = load_scenario_from_path(&scenario_path, ov_slice)?;
    println!("Running simulation for {} days...", scenario.days.unwrap_or(0));
    let mut ledger = run_simulation(&scenario, true).map_err(|e| e.to_string())?;
    if real_dollars {
        ledger.convert_to_real_dollars(&scenario);
    }

    let ending_nw = ledger.metrics.net_worth.as_ref().map(|n| n.ending).unwrap_or(0.0);
    let ending_liq = ledger.metrics.net_worth.as_ref().map(|n| n.ending_liquid).unwrap_or(0.0);
    let ending_debt = ledger.daily_records.last().map(|r| r.total_debt).unwrap_or(0.0);
    let achieved_goals = ledger.goal_results.iter().filter(|g| g.achieved).count();
    println!(
        "Summary: Ending Net Worth={}, Liquid={}, Debt={}, Goals={}/{}",
        format_money(ending_nw),
        format_money(ending_liq),
        format_money(ending_debt),
        achieved_goals,
        ledger.goal_results.len()
    );

    if let Some(p) = out_ledger {
        fs::write(&p, ledger.to_ledger_csv()).map_err(|e| e.to_string())?;
    }
    if let Some(p) = out_daily {
        fs::write(&p, ledger.to_daily_csv()).map_err(|e| e.to_string())?;
    }
    if let Some(p) = out_jsonl {
        fs::write(&p, ledger.to_jsonl()).map_err(|e| e.to_string())?;
    }
    if let Some(p) = out_sqlite {
        export_ledger_to_sqlite(&ledger, &p)?;
    }
    if let Some(p) = out_html {
        fs::write(&p, build_html_report(&ledger)).map_err(|e| e.to_string())?;
    }
    if let Some(p) = out_summary {
        let payload = serde_json::json!({ "metrics": ledger.metrics, "goals": ledger.goal_results });
        fs::write(&p, serde_json::to_string_pretty(&payload).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    }
    if let Some(p) = out_plot {
        write_svg_as_png(&render_balances_svg(&ledger, false), &p)?;
    }
    if let Some(dir) = charts_dir {
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        write_svg_as_png(&render_balances_svg(&ledger, false), &dir.join("balances.png"))?;
        write_svg_as_png(&render_net_worth_svg(&ledger, false), &dir.join("net_worth.png"))?;
        write_svg_as_png(&render_cashflow_svg(&ledger, false), &dir.join("monthly_cashflow.png"))?;
        write_svg_as_png(&render_compounding_svg(&ledger, false), &dir.join("compounding.png"))?;
    }
    if let Some(runs) = monte_carlo {
        let mc = run_monte_carlo(&scenario, runs, real_dollars, None).map_err(|e| e.to_string())?;
        write_svg_as_png(&render_monte_carlo_svg(&mc, false), &out_mc_plot)?;
    }
    if let Some(weight) = backtest {
        let bt = run_historical_backtest(&scenario, weight, None)?;
        println!(
            "Historical Backtest ({}y, {:.0}% stocks): {}/{} succeeded ({:.1}%), Median Ending={}, Worst={} ({})",
            bt.horizon_years,
            bt.stock_weight * 100.0,
            bt.successful_cohorts,
            bt.total_cohorts,
            bt.success_rate * 100.0,
            format_money(bt.median_ending_nw),
            bt.worst_year,
            format_money(bt.worst_ending_nw)
        );
        println!("Source: {HISTORICAL_DATA_SOURCE}");
    }
    if let Some(others) = compare_files {
        let mut named = IndexMap::new();
        let stem = scenario_path.file_stem().and_then(|s| s.to_str()).unwrap_or("baseline").to_string();
        named.insert(stem, scenario.clone());
        for op in others {
            let p = PathBuf::from(&op);
            let s = load_scenario_from_path(&p, None)?;
            let name = p.file_stem().and_then(|st| st.to_str()).unwrap_or(&op).to_string();
            named.insert(name, s);
        }
        let cmp = compare_scenarios(&named).map_err(|e| e.to_string())?;
        write_svg_as_png(&render_comparison_svg(&cmp, false), &out_compare_plot)?;
    }
    if let Some(sens_args) = sensitivity {
        if sens_args.is_empty() {
            let sens = run_sensitivity_analysis(&scenario, 0.10).map_err(|e| e.to_string())?;
            write_svg_as_png(&render_tornado_svg(&sens, false), &out_tornado_plot)?;
        } else if sens_args.len() < 2 {
            return Err("Error: --sensitivity grid requires a parameter name and at least one value.".to_string());
        } else {
            let param = &sens_args[0];
            let vals: Vec<f64> = sens_args[1..]
                .iter()
                .map(|v| v.parse::<f64>())
                .collect::<Result<Vec<_>, _>>()
                .map_err(|_| "Invalid numeric value in --sensitivity grid")?;
            let rows = run_sensitivity_grid(&scenario_path, param, &vals)?;
            println!("Sensitivity Grid Results:");
            for r in rows {
                println!("{}", serde_json::to_string(&r).unwrap_or_default());
            }
        }
    }
    println!("Done!");
    Ok(0)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run_cli(&args) {
        Ok(code) => std::process::exit(code),
        Err(err) => {
            eprintln!("{err}");
            std::process::exit(1);
        }
    }
}
