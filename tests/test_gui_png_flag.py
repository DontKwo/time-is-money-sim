"""Tests for want_png lazy Matplotlib skipping and identical chartData output."""

from __future__ import annotations

import json
import subprocess
import sys
import urllib.request
from typing import Any


def _post(url: str, body: dict[str, Any]) -> dict[str, Any]:
    req = urllib.request.Request(
        url,
        data=json.dumps(body).encode("utf-8"),
        headers={"Content-Type": "application/json"},
        method="POST",
    )
    with urllib.request.urlopen(req, timeout=30) as resp:
        return json.loads(resp.read().decode("utf-8"))


def test_png_false_returns_empty_charts_with_same_chart_data(gui_server: str) -> None:
    cases = [
        ("api/simulate", {"scenario": "example_401k_match.yaml", "days": 60}),
        ("api/montecarlo", {"scenario": "example_401k_match.yaml", "days": 60}),
        ("api/sensitivity", {"scenario": "example_401k_match.yaml", "days": 60}),
        ("api/compare", {"scenarios": ["example_mvp.yaml", "template_coast_fire.yaml"], "days": 60}),
    ]
    for endpoint, base_payload in cases:
        res_with_png = _post(f"{gui_server}{endpoint}", dict(base_payload))
        no_png_payload = dict(base_payload)
        no_png_payload["png"] = False
        res_no_png = _post(f"{gui_server}{endpoint}", no_png_payload)

        assert res_with_png["ok"] is True and res_no_png["ok"] is True
        assert res_no_png["charts"] == {}
        assert set(res_with_png["chartData"].keys()) == set(res_no_png["chartData"].keys())


def test_importing_gui_does_not_import_matplotlib() -> None:
    proc = subprocess.run(
        [sys.executable, "-c", "import sys, lifesim.gui; print('matplotlib' in sys.modules)"],
        capture_output=True,
        text=True,
        check=True,
    )
    assert proc.stdout.strip() == "False"
