# System Architecture

TimeIsMoneySim processes personal cashflows, accounts, payroll deductions, taxes, policies, debt payoff strategies, life events, and stochastic Monte Carlo runs one calendar day at a time.

## Acyclic Module Layers

1. **Deterministic PRNG (`crates/lifesim-core/src/rng.rs`)**: Derives isolated `ChaCha8Rng` streams using `derive_rng(base_seed, namespace, name)` with SHA-256 digests so modifying one flow or event leaves unrelated streams unchanged.
2. **Configuration & Validation (`crates/lifesim-core/src/types.rs`, `validation.rs`)**: Validates scenario YAML with `serde_yaml_ng`, resolves `include` merges, `exclude` lists, and runtime `--set` overrides, and reports structured line diagnostics.
3. **Calendar & Amounts (`schedule.rs`, `amounts.rs`, `macro_model.rs`)**: Precomputes recurrence fire counts (`daily`, `weekly`, `biweekly`, `semimonthly`, `monthly`, `nth_weekday`, `quarterly`, `yearly`, `once`, `date_range`) with US holiday and weekend rules, CPI inflation indices, and stochastic draw distributions.
4. **Subsystems (`accounts.rs`, `tax_tables.rs`, `taxes.rs`, `real_estate.rs`, `debt.rs`, `insurance.rs`, `rmd.rs`, `social_security.rs`, `payroll.rs`, `policies.rs`, `events.rs`, `goals.rs`)**: Models HYSA/CD interest, investments with dividend reinvestment, credit cards, amortized loans, 2025-2026 IRS tax brackets, progressive federal/FICA/capital gains calculations, 401(k)/HSA matching, waterfall sweeps, avalanche/snowball debt payoff, and milestone tracking.
5. **Daily Engine & Ledger (`engine.rs`, `ledger.rs`)**: Advances day by day, processing inflows, payroll, taxes, bills, policies, and events while recording cent-exact transactions and snapshots.
6. **Analytics & Export (`analytics.rs`, `charts.rs`, `export.rs`, `api.rs`)**: Computes summaries, Monte Carlo fan percentiles, 1928-2025 NYU Stern backtest cohorts, multi-scenario comparisons, parameter sensitivity sweeps, interactive SVG data, standalone HTML reports, SQLite databases, and resvg PNG charts.
7. **Hosts (`lifesim-cli`, `lifesim-wasm`, `src-tauri`, `ui/`, `android/`)**: Exposes the fast native CLI (`lifesim`), WebAssembly Web Worker (`ui/src/simWorker.ts`), Tauri v2 desktop window (`time-is-money-sim`), and Android APK via `WebViewAssetLoader`.

## Integer-Cent & Sign Conventions

- Dollar inputs in YAML are converted to integer cents (`i64`, `$100.00 -> 10000`) at load boundaries.
- Fractional daily compounding interest and investment remainders accumulate in floating-point remainder maps and settle into integer cents when posted.
- Asset accounts hold positive cents when funded; liability accounts hold negative cents (`-principal_cents`) when debt is owed so `sum(balances.values())` yields net financial wealth directly.

## Related Documentation

- [Project Overview](../README.md)
- [User Guide](USER_GUIDE.md)
- [Configuration Reference](CONFIG_REFERENCE.md)
- [Developer Guide](DEVELOPMENT.md)
- [AI Agent Reference](../AGENTS.md)
- [Security Policy](../SECURITY.md)
