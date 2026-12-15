"""Tests for plain-language error formatting in friendly_error and GUI API responses."""

from __future__ import annotations

import json
import urllib.request
from typing import Any


def _post(url: str, raw_bytes: bytes) -> dict[str, Any]:
    req = urllib.request.Request(
        url,
        data=raw_bytes,
        headers={"Content-Type": "application/json"},
        method="POST",
    )
    with urllib.request.urlopen(req, timeout=15) as resp:
        return json.loads(resp.read().decode("utf-8"))


def test_missing_account_friendly_error(gui_server: str) -> None:
    payload = {
        "config": {
            "start": "2026-01-01",
            "days": 30,
            "accounts": {},
            "flows": [{"name": "Rent", "from": "checking"}],
        }
    }
    res = _post(f"{gui_server}api/simulate-custom", json.dumps(payload).encode("utf-8"))
    assert res["ok"] is False
    assert str(res["error"]).startswith("Scenario problem:")
    assert "pydantic.dev" not in str(res["error"])
    assert "input_value" not in str(res["error"])


def test_list_body_friendly_error(gui_server: str) -> None:
    res = _post(f"{gui_server}api/simulate", b"[1, 2]")
    assert res["ok"] is False
    assert res["error"] == "Request body must be a JSON object."


def test_broken_yaml_friendly_error(gui_server: str) -> None:
    res = _post(
        f"{gui_server}api/scenario-validate",
        json.dumps({"yamlText": "start: [unclosed"}).encode("utf-8"),
    )
    assert res["ok"] is False
    assert str(res["error"]).startswith("The YAML could not be read:")
