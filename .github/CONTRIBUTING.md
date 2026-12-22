# Contributing to TimeIsMoneySim

Thanks for helping improve TimeIsMoneySim.

## Setup

1. Install [Rust](https://www.rust-lang.org/tools/install), `wasm-pack`, Node.js 22+, and Python 3.12+ with `uv` (for Playwright UI tests).
2. Install UI dependencies and build WebAssembly + frontend bundles:

```bash
wasm-pack build crates/lifesim-wasm --target web --out-dir ../../target/wasm-pkg
cd ui && npm install && npm run build
```

## Checks Before Opening a Pull Request

Run workspace tests, browser UI checks, link check, and the strict linter locally:

```bash
cargo test --workspace --release
TIMS_UI=1 uv run --no-project --python ".venv/Scripts/python.exe" python -m pytest -q tests/ui
```

Remember:
- Every Python function requires parameter and return type annotations.
- Keep comments and docstrings to two lines or fewer.
- Add tests for new features or bug fixes.
- When updating tax tables, cite official IRS or SSA publications in your PR description.

## Related Documentation

- [Project Overview](../README.md)
- [Developer Guide](../docs/DEVELOPMENT.md)
- [Code of Conduct](CODE_OF_CONDUCT.md)
