# User Guide

TimeIsMoneySim steps through every calendar day in integer cents so paychecks, bills, loans, 401(k) contributions, taxes, and investment returns interact on real dates on your computer.

## 1. First Start

1. Launch TimeIsMoneySim from the standalone executable (see [Desktop Installation Guide](INSTALLATION.md)) or via `lifesim-gui`.
2. When Edge, Chrome, or Chromium is installed, the app opens a dedicated desktop window. Otherwise, it opens in your default browser and displays a **Quit** button in the footer.
3. Preferences and your last Scenario Studio session stay on this computer in:
   - Windows: `%LOCALAPPDATA%\TimeIsMoneySim\prefs.json`
   - macOS: `~/Library/Application Support/TimeIsMoneySim/prefs.json`
   - Linux: `~/.config/TimeIsMoneySim/prefs.json`

## 2. Dashboard

- Pick a template (default **Coast FIRE**) and set **Days** (1 to 36,500), then click **Run Simulation**.
- View the four summary metrics (**Ending Net Worth**, **Liquid Net Worth**, **Total Debt**, **Goals Achieved**) and switch between **Account Balances**, **Net Worth Stack**, and **Monthly Cashflow** charts.
- Toggle **Hide daily growth rows** in **Transaction Ledger Preview** to filter out repetitive daily investment growth lines.

## 3. Monte Carlo & Sensitivity

- Click **Monte Carlo** to run 100 trials with isolated random streams and watch live trial progress. The shaded outer band spans the 10th to 90th percentiles, the inner band spans the 25th to 75th percentiles, and the line marks the median (P50).
- Click **Sensitivity** to sweep configurable scenario levers and inspect a tornado chart ranked by net worth spread.

## 4. Compare Scenarios

- Open **Compare Scenarios**, check two or more templates or examples (optionally check **Include current Scenario Studio configuration**), and click **Run Comparison** to overlay trajectories and compare ending balances, drawdown floors, and FI dates.

## 5. Scenario Studio

- Load any preset with **Load Preset**, upload a `.yaml` file with **Import YAML**, edit accounts (including percentage rates), paychecks (`401(k)` contribution as % of pay), flows (selecting accounts from **From Account** / **To Account** dropdowns), events, and policies.
- Fields backed by complex YAML structures (such as formula amounts or multi-date custom schedules) display `set in YAML` and remain untouched so unmodified settings round-trip faithfully.
- **Undo & Session Restore**: Clicking **Remove** shows an 8-second **Undo** bar to restore the row in place. Unsaved edits persist automatically across reloads, with **Start fresh** to clear the saved session after confirmation.

## 6. Exporting & Hand-Written YAML

- Click **Export CSV** to download `lifesim_ledger.csv` or **Export PNG** to render and download the active high-resolution Matplotlib chart image on demand.
- Click **Download YAML** in Scenario Studio to export your edited scenario, and see [Configuration Reference](CONFIG_REFERENCE.md) for all YAML fields.

## 7. Command-Line Interface (`lifesim`)

Run scenarios directly from a terminal:

```bash
lifesim scenarios/template_coast_fire.yaml
lifesim validate scenarios/template_coast_fire.yaml
```

By default, running `lifesim <scenario.yaml>` writes `ledger.csv` and `balances.png` into the current working directory. Pass `--out-ledger` or `--out-plot` to specify custom paths, `--real-dollars` for constant purchasing power, or `lifesim --help` for all flags.

## Related Documentation

- [Project Overview](../README.md)
- [Desktop Installation Guide](INSTALLATION.md)
- [Configuration Reference](CONFIG_REFERENCE.md)
- [Frequently Asked Questions](FAQ.md)
- [System Architecture](ARCHITECTURE.md)
- [Developer Guide](DEVELOPMENT.md)
- [Security Policy](../SECURITY.md)
