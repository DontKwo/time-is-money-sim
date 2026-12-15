# Contributing to TimeIsMoneySim

Thanks for helping improve TimeIsMoneySim.

## Setup

1. Install Python 3.12+ and [`uv`](../docs/UV_INSTALLATION.md).
2. Clone the repository and sync dependencies:

```bash
uv sync --dev
```

## Checks Before Opening a Pull Request

Run tests, browser UI checks, link check, and the strict linter locally:

```bash
uv run --no-project --python ".venv/Scripts/python.exe" python -m pytest -q --cov=lifesim --cov-fail-under=85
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
