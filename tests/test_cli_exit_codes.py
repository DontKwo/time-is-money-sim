"""CLI exit codes, help program name, version flag, and UTF-8 scenario loading."""

from __future__ import annotations

from pathlib import Path
import subprocess
import sys

from lifesim import __version__
from lifesim.config import load_scenario


def test_cli_missing_file_returns_one(tmp_path: Path) -> None:
    proc = subprocess.run(
        [sys.executable, "-m", "lifesim", "nope.yaml"],
        cwd=str(tmp_path),
        capture_output=True,
        text=True,
        check=False,
    )
    assert proc.returncode == 1
    assert "not found" in proc.stdout


def test_cli_version_and_help() -> None:
    ver_proc = subprocess.run([sys.executable, "-m", "lifesim", "--version"], capture_output=True, text=True, check=True)
    assert ver_proc.stdout.strip() == f"lifesim {__version__}"

    help_proc = subprocess.run([sys.executable, "-m", "lifesim", "--help"], capture_output=True, text=True, check=True)
    assert help_proc.stdout.splitlines()[0].startswith("usage: lifesim")


def test_load_scenario_reads_utf8(tmp_path: Path) -> None:
    yaml_path = tmp_path / "utf8_scenario.yaml"
    yaml_path.write_text(
        "start: 2026-01-01\ndays: 10\naccounts:\n  épargne €:\n    kind: checking\n    balance: 250.0\n",
        encoding="utf-8",
    )
    loaded = load_scenario(str(yaml_path))
    assert "épargne €" in loaded.accounts
