import argparse
import json
import multiprocessing
import sys
from pathlib import Path
import glob
from typing import Optional, List
import pydantic
import yaml

from lifesim import __version__
from lifesim.analysis import compute_summary
from lifesim.config import load_scenario
from lifesim.engine import run
from lifesim.plots import (
    plot_balances,
    plot_net_worth_stack,
    plot_monthly_cashflow,
    plot_compounding_breakdown,
    plot_monte_carlo_fan,
    plot_scenario_comparison,
    plot_sensitivity_tornado,
)
from lifesim.montecarlo import run_monte_carlo
from lifesim.backtest import run_historical_backtest
from lifesim.compare import compare_scenarios, run_sensitivity_analysis
from lifesim.db import export_ledger_to_sqlite
from lifesim.report import generate_html_report
from lifesim.batch import run_batch, format_batch_summary
from lifesim.sensitivity import run_sensitivity_grid
from lifesim.validation import validate_scenario_yaml


def main() -> int:
    multiprocessing.freeze_support()

    parser = argparse.ArgumentParser(prog="lifesim", description="TimeIsMoneySim")
    parser.add_argument("--version", action="version", version=f"%(prog)s {__version__}")
    parser.add_argument("args", nargs="*", default=[], help="Optional 'validate' command followed by file, or just path to scenario YAML")
    parser.add_argument("--out-ledger", type=str, default=None, help="Optional output ledger CSV path")
    parser.add_argument("--out-plot", type=str, default=None, help="Optional output plot PNG path")
    parser.add_argument(
        "--set",
        dest="overrides",
        action="append",
        default=[],
        help="Override YAML key with KEY=VALUE",
    )
    parser.add_argument("--out-daily", type=str, default=None, help="Output daily balances CSV path")
    parser.add_argument("--out-summary", type=str, default=None, help="Output summary metrics JSON path")
    parser.add_argument("--charts-dir", type=str, default=None, help="Output charts directory")
    parser.add_argument("--monte-carlo", type=int, default=None, help="Number of Monte Carlo trials")
    parser.add_argument("--out-mc-plot", type=str, default="monte_carlo.png", help="Monte Carlo fan plot path")
    parser.add_argument(
        "--compare",
        nargs="+",
        type=str,
        default=None,
        help="Other scenario YAML paths to compare against",
    )
    parser.add_argument("--out-compare-plot", type=str, default="comparison.png", help="Comparison plot path")
    parser.add_argument("--sensitivity", nargs="*", default=None, help="Run tornado sensitivity or grid analysis")
    parser.add_argument("--out-tornado-plot", type=str, default="sensitivity.png", help="Tornado plot path")
    parser.add_argument("--validate", action="store_true", help="Validate scenario file without running simulation")
    parser.add_argument("--out-sqlite", type=str, default=None, help="Output SQLite database path")
    parser.add_argument("--out-html", type=str, default=None, help="Output interactive HTML report path")
    parser.add_argument("--out-jsonl", type=str, default=None, help="Output ledger JSON-Lines path")
    parser.add_argument("--real-dollars", action="store_true", help="Deflate output metrics and charts into constant purchasing power dollars")
    parser.add_argument("--batch", type=str, default=None, help="Run multiple scenarios matching a glob pattern")
    parser.add_argument("--out-batch-csv", type=str, default=None, help="Export batch results to CSV path")
    parser.add_argument(
        "--backtest",
        nargs="?",
        const=1.0,
        type=float,
        default=None,
        help="Replay historical US stock/bond return windows (optional equity weight 0.0-1.0, default 1.0)",
    )

    args = parser.parse_args()

    # Handle optional command vs scenario path
    command = None
    args.scenario = None
    if args.args:
        if args.args[0] == "validate":
            command = "validate"
            if len(args.args) > 1:
                args.scenario = args.args[1]
        else:
            args.scenario = args.args[0]



    if args.batch is not None:
        # Match glob pattern or directory
        batch_path = Path(args.batch)
        if batch_path.is_dir():
            pattern = str(batch_path / "*.yaml")
        else:
            pattern = args.batch

        scenario_paths = glob.glob(pattern)
        if not scenario_paths:
            print(f"Error: No scenarios found matching {args.batch}")
            sys.exit(1)

        print(f"Running batch simulation for {len(scenario_paths)} scenarios...")
        df_batch = run_batch(scenario_paths)
        print(format_batch_summary(df_batch))

        if args.out_batch_csv:
            df_batch.to_csv(args.out_batch_csv, index=False)
            print(f"Exported batch results to {args.out_batch_csv}")

        sys.exit(0)

    if args.scenario is None:
        parser.error("scenario is required unless --batch is provided")
    # Handle scenario validation mode
    if args.validate or command == "validate":
        if not args.scenario:
            print("Error: Scenario file path required for validate command.")
            sys.exit(1)
        scenario_file_path = Path(args.scenario)
        if not scenario_file_path.exists():
            print(f"Error: Scenario file {args.scenario} not found.")
            sys.exit(1)

        errors = validate_scenario_yaml(args.scenario)
        if errors:
            print("Validation errors:")
            for err in errors:
                print(f" - {err}")
            sys.exit(1)
        else:
            print(f"Validation successful: {args.scenario} is valid.")
            sys.exit(0)

    # Verify scenario path exists
    scenario_path = Path(args.scenario)
    if not scenario_path.exists():
        print(f"Error: Scenario file {args.scenario} not found.")
        return 1

    print(f"Loading scenario from {args.scenario}...")
    overrides_list: Optional[List[str]] = args.overrides if args.overrides else None
    scenario = load_scenario(args.scenario, overrides=overrides_list)

    print(f"Running simulation for {scenario.days} days...")
    ledger = run(scenario)

    if args.real_dollars:
        ledger.daily_records = ledger.real_df(scenario.start).to_dict(orient="records")
        for record in ledger.records:
            record_date = record["date"]
            inflation_factor = ledger.inflation_indices.get(record_date, 1.0)
            if inflation_factor != 0.0:
                record["amount"] = round(record["amount"] / inflation_factor, 2)
                record["balance"] = round(record["balance"] / inflation_factor, 2)
        ledger.metrics = compute_summary(scenario, ledger)

    dataframe = ledger.to_df()
    daily_dataframe = ledger.daily_df()
    nw_metrics = (ledger.metrics or {}).get("net_worth", {})
    ending_nw = float(nw_metrics.get("ending", 0.0))
    ending_liquid = float(nw_metrics.get("ending_liquid", 0.0))
    ending_debt = float(daily_dataframe["total_debt"].iloc[-1]) if (not daily_dataframe.empty and "total_debt" in daily_dataframe.columns) else 0.0
    achieved_goals = sum(1 for item in ledger.goal_results if item.get("achieved"))
    print(
        f"Summary: Ending Net Worth=${ending_nw:,.2f}, "
        f"Liquid=${ending_liquid:,.2f}, Debt=${ending_debt:,.2f}, "
        f"Goals={achieved_goals}/{len(ledger.goal_results)}"
    )

    if args.out_ledger is not None:
        print(f"Exporting ledger to {args.out_ledger}...")
        dataframe.to_csv(args.out_ledger, index=False)

    if args.out_plot is not None:
        print(f"Generating plot to {args.out_plot}...")
        plot_balances(dataframe, args.out_plot)

    if args.out_daily is not None:
        daily_dataframe = ledger.daily_df()
        daily_dataframe.to_csv(args.out_daily, index=False)

    if args.out_sqlite is not None:
        export_ledger_to_sqlite(ledger, args.out_sqlite)

    if args.out_html is not None:
        print(f"Generating HTML report to {args.out_html}...")
        generate_html_report(scenario, ledger, args.out_html)

    if args.out_jsonl is not None:
        print(f"Exporting JSON-Lines ledger to {args.out_jsonl}...")
        ledger.export_jsonl(args.out_jsonl)

    if args.out_summary is not None:
        summary_payload = {
            "metrics": ledger.metrics,
            "goals": ledger.goal_results,
        }
        with open(args.out_summary, "w", encoding="utf-8") as summary_file:
            json.dump(summary_payload, summary_file, indent=2, default=str)

    if args.charts_dir is not None:
        charts_directory = Path(args.charts_dir)
        charts_directory.mkdir(parents=True, exist_ok=True)
        plot_balances(dataframe, str(charts_directory / "balances.png"))
        plot_net_worth_stack(ledger, str(charts_directory / "net_worth.png"))
        plot_monthly_cashflow(ledger, str(charts_directory / "monthly_cashflow.png"))
        plot_compounding_breakdown(ledger, str(charts_directory / "compounding.png"))

    if args.monte_carlo is not None:
        mc_result = run_monte_carlo(scenario, num_runs=args.monte_carlo)
        plot_monte_carlo_fan(mc_result, args.out_mc_plot)

    if args.backtest is not None:
        bt_result = run_historical_backtest(scenario, stock_weight=float(args.backtest))
        print(
            f"Historical Backtest ({bt_result.horizon_years}y, {bt_result.stock_weight * 100:.0f}% stocks): "
            f"{bt_result.successful_cohorts}/{bt_result.total_cohorts} succeeded ({bt_result.success_rate * 100:.1f}%), "
            f"Median Ending=${bt_result.median_ending_nw:,.2f}, Worst={bt_result.worst_year} (${bt_result.worst_ending_nw:,.2f})"
        )
        print(f"Source: {bt_result.data_source}")

    if args.compare is not None:
        named_scenarios = {scenario_path.stem: scenario}
        for other_path_str in args.compare:
            other_scenario = load_scenario(other_path_str)
            named_scenarios[Path(other_path_str).stem] = other_scenario
        comparison_result = compare_scenarios(named_scenarios)
        plot_scenario_comparison(comparison_result, args.out_compare_plot)

    if args.sensitivity is not None:
        if len(args.sensitivity) == 0:
            sensitivity_result = run_sensitivity_analysis(scenario)
            plot_sensitivity_tornado(sensitivity_result, args.out_tornado_plot)
        else:
            if len(args.sensitivity) < 2:
                print("Error: --sensitivity grid requires a parameter name and at least one value.")
                sys.exit(1)
            param_name = args.sensitivity[0]
            values = [float(raw_val) for raw_val in args.sensitivity[1:]]
            grid_df = run_sensitivity_grid(args.scenario, param_name, values)
            print("Sensitivity Grid Results:")
            print(grid_df.to_string(index=False))

    print("Done!")
    return 0


if __name__ == "__main__":
    multiprocessing.freeze_support()
    main()
