# Changelog

All notable changes to TimeIsMoneySim are documented in this file.

## [Unreleased]

### Changed
- **Breaking CLI change**: `lifesim <scenario.yaml>` now prints a console summary and writes `ledger.csv` or `balances.png` only when `--out-ledger` or `--out-plot` is explicitly passed.
- Monte Carlo simulations now run trials across parallel worker processes with spawn-safe `multiprocessing.freeze_support()` and support mid-run cancellation.
- Updated default IRS/SSA annual tax tables and limits (`2025` Public Law 119-21 deductions and SALT caps, `2026` IRS Notice 2025-67 / Rev. Proc. 2025-19), added state income tax presets for the ten most populous states, and enabled CPI bracket inflation indexing by default.

## [0.2.0] - 2026-12-15

### Added
- Federal tax table support by tax year (`2025`, `2026`) and filing status (`single`, `married_joint`, `married_separate`, `head_of_household`) in `lifesim/tax_tables.py` with IRS Rev. Proc. 2024-40, Rev. Proc. 2025-32, IRC 164(b)(6), and SSA wage base figures.
- Persistent user preferences (`theme`, `lastScenario`, `days`, Scenario Studio session) stored under the per-user application data folder via `/api/prefs` and restored across launches.
- Live Monte Carlo trial progress reporting (`/api/progress` and `<progress>` indicator) and responsive busy-state timer feedback.
- On-demand PNG export (`png: false` default for fast interactive chart runs; Matplotlib imported lazily when rendering PNGs).
- In-app footer displaying version, active US tax year, local data notice, **Assumptions and limits** modal dialog, and browser-tab **Quit** control with idle shutdown.
- `lifesim` CLI entry point alongside `lifesim-gui`, `--version` flags, and wheel data packaging (`lifesim/_data/`).
- Hypothesis property tests (`tests/test_properties.py`), Playwright browser suite (`tests/ui/`), security/input/error tests, coverage gate (`--cov-fail-under=85`), SHA-256 checksums, SPDX SBOM, and build provenance attestations.

### Changed
- Lossless Scenario Studio state preserving unshown YAML fields (`_raw` / `_shown`), percentage-scaled rate inputs, account dropdown pickers, 8-second row removal **Undo**, replace confirmation dialog, and 360 px mobile card layout.
- Unified product naming as **TimeIsMoneySim** across application UI, CLI help, HTML reports, screenshots, and documentation.
- Loopback server hardening checking `Host`, `Origin`, `Content-Type`, 1 MB body cap, 36,500-day simulation cap, UTF-8 YAML reading, rotating crash log (`logs/app.log`), and plain-language validation errors.
- Dark theme accessible button contrast (`#15803d`), 44 px checkbox rows, ARIA `tablist`/`tabpanel` keyboard navigation, scroll-safe number inputs, and `- $` negative dollar formatting (`-$2,100.00`).

### Fixed
- Headless screenshot timeout helper in `lifesim/gui.py` and non-zero exit code when CLI scenario file is missing.

## [0.1.2] - 2026-11-28

### Added
- Initial public release with daily integer-cent engine, 11 bundled scenarios, interactive SVG charts, and standalone builds for Windows, macOS, and Linux.

---

## Related Documentation

- [Project Overview](../README.md)
- [Desktop Installation Guide](INSTALLATION.md)
- [User Guide](USER_GUIDE.md)
