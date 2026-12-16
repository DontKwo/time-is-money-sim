"""Packaging metadata, bundled resource resolution, and scenario mapping checks."""

from __future__ import annotations

from pathlib import Path
import tomllib

from lifesim import __version__
from lifesim.gui import _FIXTURE_SCENARIOS, _SCENARIO_TITLES, resolve_base_dir, resolve_static_dir


def test_version_matches_pyproject() -> None:
    repo_root = Path(__file__).resolve().parent.parent
    data = tomllib.loads((repo_root / "pyproject.toml").read_text(encoding="utf-8"))
    assert data["project"]["version"] == __version__


def test_base_and_static_dirs_resolve() -> None:
    base = resolve_base_dir()
    assert (base / "scenarios").is_dir()
    static = resolve_static_dir(base)
    assert (static / "index.html").is_file()


def test_scenario_title_and_fixture_keys_exist() -> None:
    scenarios_dir = resolve_base_dir() / "scenarios"
    available = {p.name for p in scenarios_dir.glob("*.yaml")}
    for name in _SCENARIO_TITLES:
        assert name in available
    for name in _FIXTURE_SCENARIOS:
        assert name in available
