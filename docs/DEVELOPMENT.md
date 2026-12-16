# Developer Guide

Set up, test, lint, and package TimeIsMoneySim across Windows, macOS, and Linux.

## Prerequisites

- **Python 3.12+** and [`uv`](UV_INSTALLATION.md)

---

### Windows

```powershell
uv sync
.\.venv\Scripts\python.exe -m pytest -q
uv run --no-project --python ".\.venv\Scripts\python.exe" python -m lifesim.gui --self-test
.\.venv\Scripts\python.exe -m PyInstaller --noconfirm --clean --onefile --windowed --icon=assets/icon.ico --name TimeIsMoneySim-Windows --workpath build/pyi-work --distpath build/pyi-dist --add-data "lifesim/gui_static;lifesim/gui_static" --add-data "scenarios;scenarios" --add-data "defaults;defaults" --add-data "assets;assets" lifesim/gui.py
```

---

### macOS

```bash
uv sync
.venv/bin/python -m pytest -q
uv run --no-project --python ".venv/bin/python" python -m lifesim.gui --self-test
.venv/bin/python -m PyInstaller --noconfirm --clean --onefile --windowed --icon=assets/icon.ico --name TimeIsMoneySim --workpath build/pyi-work --distpath build/pyi-dist --add-data "lifesim/gui_static:lifesim/gui_static" --add-data "scenarios:scenarios" --add-data "defaults:defaults" --add-data "assets:assets" lifesim/gui.py
```

---

### Linux

```bash
uv sync
.venv/bin/python -m pytest -q
uv run --no-project --python ".venv/bin/python" python -m lifesim.gui --self-test
.venv/bin/python -m PyInstaller --noconfirm --clean --onefile --name TimeIsMoneySim-Linux --workpath build/pyi-work --distpath build/pyi-dist --add-data "lifesim/gui_static:lifesim/gui_static" --add-data "scenarios:scenarios" --add-data "defaults:defaults" --add-data "assets:assets" lifesim/gui.py
```

---

## Verification & Linting

Run unit tests, coverage verification, browser UI tests, GUI self-test, wheel smoke check, strict linter, and markdown link validation before pushing:

```bash
uv run --no-project --python ".venv/Scripts/python.exe" python -m pytest -q --cov=lifesim --cov-report=term-missing:skip-covered --cov-fail-under=85
TIMS_UI=1 uv run --no-project --python ".venv/Scripts/python.exe" python -m pytest -q tests/ui
uv build --wheel
uv run --no-project python ../ai-dev-tools/scripts/ai_linter.py . --level strict --full
uv run --no-project python ../ai-dev-tools/scripts/link_checker.py .
```

Releases are published by pushing an annotated SemVer tag (`vX.Y.Z`) matching `pyproject.toml` and `lifesim/__init__.py`.

---

## Related Documentation

- [Project Overview](../README.md)
- [System Architecture](ARCHITECTURE.md)
- [User Guide](USER_GUIDE.md)
- [Desktop Installation Guide](INSTALLATION.md)
- [Developer uv Installation](UV_INSTALLATION.md)
- [Configuration Reference](CONFIG_REFERENCE.md)
- [AI Agent Reference](../AGENTS.md)
- [Security Policy](../SECURITY.md)
