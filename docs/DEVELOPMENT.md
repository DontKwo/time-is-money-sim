# Developer Guide

Build, test, lint, and package TimeIsMoneySim across Windows, Linux, WebAssembly, and Android.

## Prerequisites

- **Rust (stable)** with `wasm32-unknown-unknown` target and `wasm-pack`
- **Node.js 22+** (for the Astryx React 19 + StyleX frontend in `ui/`)
- **Python 3.12+** with [`uv`](UV_INSTALLATION.md) and Playwright (for browser UI tests)

---

### Windows & Linux Workspace Build

```bash
wasm-pack build crates/lifesim-wasm --target web --out-dir ../../target/wasm-pkg
cd ui && npm ci && npm run build && cd ..
cargo test --workspace --release
cargo build --workspace --release
```

On Windows, verify the desktop host smoke check with:

```powershell
.\target\release\lifesim.exe --self-test
.\target\release\time-is-money-sim.exe --self-test
```

---

## Verification & Linting

Run Rust parity tests, Playwright browser checks, strict linter, and markdown link validation before pushing:

```bash
cargo test --workspace --release
TIMS_UI=1 uv run --no-project --python ".venv/Scripts/python.exe" python -m pytest -q tests/ui
uv run --no-project python ../ai-dev-tools/scripts/ai_linter.py . --level strict --full
uv run --no-project python ../ai-dev-tools/scripts/link_checker.py .
```

Releases are published by pushing an annotated SemVer tag (`vX.Y.Z`) matching `crates/*/Cargo.toml`, `src-tauri/Cargo.toml`, and `ui/package.json`.

---

## Related Documentation

- [Project Overview](../README.md)
- [System Architecture](ARCHITECTURE.md)
- [User Guide](USER_GUIDE.md)
- [Desktop Installation Guide](INSTALLATION.md)
- [Configuration Reference](CONFIG_REFERENCE.md)
- [AI Agent Reference](../AGENTS.md)
- [Security Policy](../SECURITY.md)
