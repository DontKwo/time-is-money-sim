"""Tests for TimeIsMoneySim desktop WebView server, Studio, comparison, and simulation APIs."""

from __future__ import annotations

import base64
from datetime import date, timedelta
from functools import partial
from http.server import ThreadingHTTPServer
import json
from pathlib import Path
import tempfile
import threading
import urllib.request

import pytest

from lifesim.gui import GuiHandler, capture_screenshot, resolve_base_dir, run_self_test


def _post_json(url: str, payload: dict[str, object]) -> dict[str, object]:
    req = urllib.request.Request(
        url,
        data=json.dumps(payload).encode("utf-8"),
        headers={"Content-Type": "application/json"},
        method="POST",
    )
    with urllib.request.urlopen(req, timeout=20) as resp:
        return json.loads(resp.read().decode("utf-8"))


def test_gui_server_endpoints_and_self_test() -> None:
    base_dir = resolve_base_dir()
    server = ThreadingHTTPServer(("127.0.0.1", 0), partial(GuiHandler, base_dir))
    port = server.server_address[1]
    base_url = f"http://127.0.0.1:{port}/"
    worker = threading.Thread(target=server.serve_forever, daemon=True)
    worker.start()
    try:
        run_self_test(base_url)

        with urllib.request.urlopen(f"{base_url}api/scenario-detail?name=example_mvp.yaml", timeout=10) as resp:
            detail_data = json.loads(resp.read().decode("utf-8"))
            assert detail_data["ok"] is True
            assert "yamlText" in detail_data
            assert "checking" in detail_data["config"]["accounts"]

        custom_cfg = {
            "start": "2026-01-01",
            "days": 90,
            "seed": 7,
            "accounts": {
                "checking": {"kind": "checking", "balance": 2500.0},
                "hysa": {"kind": "hysa", "balance": 10000.0, "annual_growth_rate": 0.04},
            },
            "flows": [
                {
                    "name": "Pay",
                    "type": "income",
                    "to": "checking",
                    "schedule": {"monthly": 1},
                    "amount": {"fixed": 4000.0},
                },
                {
                    "name": "Rent",
                    "type": "expense",
                    "from": "checking",
                    "schedule": {"monthly": 5},
                    "amount": {"fixed": 1500.0},
                },
            ],
            "goals": [{"name": "Savings Target", "kind": "net_worth", "target_amount": 15000.0}],
        }
        val_data = _post_json(f"{base_url}api/scenario-validate", {"config": custom_cfg})
        assert val_data["ok"] is True
        assert "checking:" in str(val_data["yamlText"])

        custom_sim = _post_json(f"{base_url}api/simulate-custom", {"config": custom_cfg, "label": "Unit Test Studio"})
        assert custom_sim["ok"] is True
        assert custom_sim["kpis"]["endingNetWorth"] > 12500.0  # type: ignore[operator]
        assert str(custom_sim["charts"]["balances"]).startswith("data:image/png;base64,")
        chart_data = custom_sim["chartData"]
        assert isinstance(chart_data, dict)
        assert len(chart_data["balances"]["dates"]) == 90
        assert len(chart_data["networth"]["total_net_worth"]) == 90
        assert len(chart_data["cashflow"]["months"]) >= 3

        mc_data = _post_json(f"{base_url}api/montecarlo", {"scenario": "example_401k_match.yaml", "days": 90})
        assert mc_data["ok"] is True
        assert str(mc_data["charts"]["analytics"]).startswith("data:image/png;base64,")
        mc_cd = mc_data["chartData"]["analytics"]
        assert mc_cd["kind"] == "montecarlo"
        assert mc_cd["numRuns"] == 100
        assert len(mc_cd["p50"]) == 90
        assert all(k in mc_cd for k in ("p10", "p25", "p50", "p75", "p90", "probOverdrawn", "probNegativeEnding"))

        sens_data = _post_json(f"{base_url}api/sensitivity", {"scenario": "example_401k_match.yaml", "days": 90})
        assert sens_data["ok"] is True
        assert str(sens_data["charts"]["analytics"]).startswith("data:image/png;base64,")
        sens_cd = sens_data["chartData"]["analytics"]
        assert sens_cd["kind"] == "tornado"
        assert isinstance(sens_cd["baseline"], float)
        assert len(sens_cd["bars"]) >= 1
        assert all(k in sens_cd["bars"][0] for k in ("lever", "category", "low", "high", "spread"))

        comp_data = _post_json(
            f"{base_url}api/compare",
            {"scenarios": ["example_mvp.yaml", "template_new_grad_payoff.yaml"], "days": 90},
        )
        assert comp_data["ok"] is True
        assert len(comp_data["table"]) == 2
        assert str(comp_data["charts"]["comparison"]).startswith("data:image/png;base64,")
        comp_cd = comp_data["chartData"]["comparison"]
        assert len(comp_cd["dates"]) == 90
        assert [s["name"] for s in comp_cd["series"]] == ["Mvp", "New Grad Payoff"]

        with tempfile.TemporaryDirectory() as tmp_dir:
            shot_file = Path(tmp_dir) / "gui_shot.png"
            capture_screenshot(base_url, shot_file)
            assert shot_file.is_file() and shot_file.stat().st_size > 5000
    finally:
        server.shutdown()
        server.server_close()


def test_gui_templates_and_downsampling() -> None:
    """Verify all 5 US life templates list cleanly, simulate, and downsample to <= 300 points."""
    base_dir = resolve_base_dir()
    server = ThreadingHTTPServer(("127.0.0.1", 0), partial(GuiHandler, base_dir))
    port = server.server_address[1]
    base_url = f"http://127.0.0.1:{port}/"
    worker = threading.Thread(target=server.serve_forever, daemon=True)
    worker.start()
    expected_templates = {
        "template_new_grad_payoff.yaml": "New Grad Payoff",
        "template_coast_fire.yaml": "Coast Fire",
        "template_house_downpayment_buy.yaml": "House Downpayment Buy",
        "template_house_vs_invest_rent.yaml": "House Vs Invest Rent",
        "template_roth_conversion_ladder.yaml": "Roth Conversion Ladder",
    }
    try:
        with urllib.request.urlopen(f"{base_url}api/scenarios", timeout=10) as resp:
            scenarios = json.loads(resp.read().decode("utf-8"))["scenarios"]
        assert scenarios[0]["name"] == "example_401k_match.yaml"
        by_name = {item["name"]: item for item in scenarios}
        for file_name, expected_label in expected_templates.items():
            assert file_name in by_name
            assert by_name[file_name]["label"] == expected_label

            with urllib.request.urlopen(f"{base_url}api/scenario-detail?name={file_name}", timeout=10) as resp:
                detail = json.loads(resp.read().decode("utf-8"))
                assert detail["ok"] is True

            sim = _post_json(f"{base_url}api/simulate", {"scenario": file_name})
            assert sim["ok"] is True
            assert str(sim["charts"]["balances"]).startswith("data:image/png;base64,")
            bal_dates = sim["chartData"]["balances"]["dates"]
            assert 100 < len(bal_dates) <= 300
            expected_end = date.fromisoformat(sim["config"]["start"]) + timedelta(days=sim["config"]["days"] - 1)
            assert bal_dates[-1] == expected_end.isoformat()
            assert len(sim["chartData"]["networth"]["total_net_worth"]) == len(bal_dates)
            assert len(sim["chartData"]["cashflow"]["months"]) >= 12
    finally:
        server.shutdown()
        server.server_close()


def test_gui_new_endpoints_library_backtest_crisis_exports(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """Verify backtest, crisis test, library CRUD, real dollars, cancel, HTML and SQLite endpoints."""
    monkeypatch.setenv("TIMEISMONEYSIM_DATA_DIR", str(tmp_path / "sim_store"))
    base_dir = resolve_base_dir()
    server = ThreadingHTTPServer(("127.0.0.1", 0), partial(GuiHandler, base_dir))
    base_url = f"http://127.0.0.1:{server.server_address[1]}/"
    worker = threading.Thread(target=server.serve_forever, daemon=True)
    worker.start()
    try:
        saved = _post_json(
            f"{base_url}api/library/save",
            {
                "name": "My FIRE Copy",
                "config": {
                    "start": "2026-01-01",
                    "days": 365,
                    "accounts": {
                        "checking": {"kind": "checking", "balance": 5000.0},
                        "brokerage": {"kind": "investment", "balance": 100000.0, "expected_return": 0.08},
                    },
                    "taxes": {"enabled": True, "tax_year": 2026, "state": "CA"},
                    "rmd_enabled": True,
                    "birth_date": "1955-01-01",
                },
            },
        )
        assert saved["ok"] is True
        assert saved["item"]["id"] == "My_FIRE_Copy"

        dup = _post_json(f"{base_url}api/library/duplicate", {"id": "My_FIRE_Copy"})
        assert dup["ok"] is True and len(dup["scenarios"]) == 2

        sim = _post_json(
            f"{base_url}api/simulate",
            {"scenario": "template_coast_fire.yaml", "days": 365, "realDollars": True, "png": False},
        )
        assert sim["ok"] is True and sim["realDollars"] is True
        assert sim["taxYear"] == 2026

        bt = _post_json(
            f"{base_url}api/backtest",
            {"scenario": "template_coast_fire.yaml", "days": 365, "stockWeight": 1.0},
        )
        assert bt["ok"] is True
        analytics = bt["chartData"]["analytics"]
        assert analytics["kind"] == "backtest"
        assert analytics["totalCohorts"] > 50
        assert "NYU Stern" in analytics["dataSource"]

        crisis = _post_json(
            f"{base_url}api/crisis",
            {"scenario": "template_coast_fire.yaml", "days": 730, "crisisType": "2008_gfc"},
        )
        assert crisis["ok"] is True and crisis["crisis"]["crisisType"] == "2008_gfc"

        html_out = _post_json(
            f"{base_url}api/export-html",
            {"scenario": "template_coast_fire.yaml", "days": 90},
        )
        assert html_out["ok"] is True and "<!DOCTYPE html>" in html_out["html"]

        sql_out = _post_json(
            f"{base_url}api/export-sqlite",
            {"scenario": "template_coast_fire.yaml", "days": 90},
        )
        assert sql_out["ok"] is True
        assert base64.b64decode(sql_out["sqliteBase64"]).startswith(b"SQLite format 3\x00")

        deleted = _post_json(f"{base_url}api/library/delete", {"id": dup["id"]})
        assert deleted["ok"] is True and len(deleted["scenarios"]) == 1
    finally:
        server.shutdown()
        server.server_close()
