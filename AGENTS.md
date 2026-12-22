# AI Agent Operational Reference

## Architecture & Invariants

TimeIsMoneySim (`lifesim`) pairs a deterministic personal finance engine (`crates/lifesim-core`) with CLI, WebAssembly Worker, Astryx React 19 + StyleX UI, Tauri v2 desktop binary, and Android APK hosts.

| Layer | Purpose |
| :--- | :--- |
| Acyclic Core (`crates/lifesim-core/src/`) | `rng` feeds `types`, `validation`, `macro_model`, `schedule`, and `amounts`. Subsystems (`accounts`, `tax_tables`, `taxes`, `real_estate`, `debt`, `insurance`, `rmd`, `social_security`, `payroll`, `policies`, `events`, `goals`) drive `ledger`, `engine`, `analytics`, `charts`, `export`, and `api`. |
| Integer-Cent Accounting | Monetary balances, transactions, loan principals, limits, and YTD accumulators use `i64` cents (`$100.00 -> 10000`). Asset accounts store positive balances and liabilities store negative balances so total net worth equals the sum of balances. |
| Daily Simulation Loop | `crates/lifesim-core/src/engine.rs` steps date by date, processing inflows, payroll, taxes, expenses, policies, and events in fixed order to prevent false overdrafts. |
| RNG Stream Isolation | Random draws derive independent `ChaCha8Rng` streams via SHA-256 digests so toggling one flow leaves unrelated streams intact. |
| Native & Web Hosts | `crates/lifesim-cli` builds `lifesim`. `crates/lifesim-wasm` runs inside `ui/src/simWorker.ts`. `src-tauri` builds `time-is-money-sim` with `--self-test`, `--headless-server`, and `--screenshot`. |

## Rules & Commands

- Annotate every function signature (parameters and return type) and keep comments concise (`<= 2` lines).
- Verify Rust core/CLI/host with `cargo test --workspace --release` and build UI with `npm run build` in `ui/`.
- Verify UI tests with `TIMS_UI=1 uv run --no-project --python ".venv/Scripts/python.exe" python -m pytest -q tests/ui`.
- Run strict linter (`uv run --no-project python ../ai-dev-tools/scripts/ai_linter.py . --level strict --full`) and `link_checker.py .` before committing.

## Related Documentation

- [Project Overview](README.md)
- [System Architecture](docs/ARCHITECTURE.md)
- [User Guide](docs/USER_GUIDE.md)
- [Developer Guide](docs/DEVELOPMENT.md)
- [Security Policy](SECURITY.md)
