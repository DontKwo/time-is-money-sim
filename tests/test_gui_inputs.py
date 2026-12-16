"""Parametrized HTTP API input validation tests covering Section 8.2 cases."""

from __future__ import annotations

import json
import time
import urllib.error
import urllib.request
from typing import Any

import pytest


def _post_raw(url: str, raw_bytes: bytes, content_type: str = "application/json") -> tuple[int, dict[str, Any]]:
    headers = {"Content-Type": content_type} if content_type else {}
    req = urllib.request.Request(url, data=raw_bytes, headers=headers, method="POST")
    try:
        with urllib.request.urlopen(req, timeout=15) as resp:
            return resp.status, json.loads(resp.read().decode("utf-8"))
    except urllib.error.HTTPError as err:
        return err.code, json.loads(err.read().decode("utf-8"))


@pytest.mark.parametrize(
    ("days_val", "expected_msg"),
    [
        (400000, "Days must be between 1 and 36,500."),
        (-5, "Days must be between 1 and 36,500."),
        (0, "Days must be between 1 and 36,500."),
        (1.5, "Days must be a whole number."),
        ("abc", "Days must be a whole number."),
        (True, "Days must be a whole number."),
        ([1], "Days must be a whole number."),
        ("NaN", "Days must be a whole number."),
        ("1e999", "Days must be a whole number."),
    ],
)
def test_simulate_days_validation(gui_server: str, days_val: Any, expected_msg: str) -> None:
    started = time.monotonic()
    status, data = _post_raw(
        f"{gui_server}api/simulate",
        json.dumps({"scenario": "example_mvp.yaml", "days": days_val}).encode("utf-8"),
    )
    elapsed = time.monotonic() - started
    assert status == 200
    assert data["ok"] is False
    assert data["error"] == expected_msg
    assert elapsed < 2.0


def test_simulate_max_days_succeeds(gui_server: str) -> None:
    status, data = _post_raw(
        f"{gui_server}api/simulate",
        json.dumps({"scenario": "example_transfer.yaml", "days": 36500, "png": False}).encode("utf-8"),
    )
    assert status == 200
    assert data["ok"] is True


@pytest.mark.parametrize(
    ("endpoint", "raw_bytes", "expected_status", "expected_prefix"),
    [
        ("api/simulate", b"[1, 2]", 200, "Request body must be a JSON object."),
        ("api/simulate", b"{not json", 200, "Invalid JSON request"),
        ("api/simulate", json.dumps({"scenario": "..\\..\\pyproject.toml"}).encode("utf-8"), 200, "Scenario file not found: pyproject.toml"),
        ("api/simulate", json.dumps({"yamlText": "start: !!python/object/apply:os.system ['echo hi']"}).encode("utf-8"), 200, "The YAML could not be read:"),
        ("api/simulate", json.dumps({"config": {"start": "2026-01-01", "days": 400000, "accounts": {}}}).encode("utf-8"), 200, "Scenario length must be 36,500 days or fewer."),
        ("api/nope", b"{}", 404, "Unknown endpoint"),
    ],
)
def test_api_edge_inputs(
    gui_server: str,
    endpoint: str,
    raw_bytes: bytes,
    expected_status: int,
    expected_prefix: str,
) -> None:
    status, data = _post_raw(f"{gui_server}{endpoint}", raw_bytes)
    assert status == expected_status
    assert data["ok"] is False
    assert "Traceback" not in data["error"]
    assert data["error"].startswith(expected_prefix)


def test_yaml_include_ignored_and_nan_debt_and_unicode(gui_server: str) -> None:
    base_yaml = "start: 2026-01-01\ndays: 10\naccounts:\n  Épargne 日本 💰:\n    kind: checking\n    balance: 100.0\n"
    _, base_res = _post_raw(
        f"{gui_server}api/simulate",
        json.dumps({"yamlText": base_yaml, "png": False}).encode("utf-8"),
    )
    _, inc_res = _post_raw(
        f"{gui_server}api/simulate",
        json.dumps({"yamlText": "include:\n  - ../../secret.yaml\n" + base_yaml, "png": False}).encode("utf-8"),
    )
    assert base_res["ok"] is True
    assert inc_res["ok"] is True
    assert base_res["kpis"] == inc_res["kpis"]
    assert base_res["chartData"]["balances"]["series"][0]["name"] == "Épargne 日本 💰"

    _, debt_res = _post_raw(
        f"{gui_server}api/simulate",
        json.dumps({"config": {"start": "2026-01-01", "days": 5, "accounts": {"debt": {"kind": "checking", "balance": -1e12}}}, "png": False}).encode("utf-8"),
    )
    assert debt_res["ok"] is True

    _, nan_res = _post_raw(
        f"{gui_server}api/simulate",
        json.dumps({"yamlText": "start: 2026-01-01\ndays: 5\naccounts:\n  acct_nan:\n    kind: checking\n    balance: .nan\n", "png": False}).encode("utf-8"),
    )
    assert nan_res["ok"] is False
    assert nan_res["error"].startswith("Scenario problem:")
