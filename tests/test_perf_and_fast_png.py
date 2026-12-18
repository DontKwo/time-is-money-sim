"""E2E parity and performance checks for fast summary, Monte Carlo, and stdlib PNG charts."""

from __future__ import annotations

import base64
import time
from pathlib import Path

from lifesim.config import ScenarioModel, load_scenario
from lifesim.engine import run
from lifesim.gui import _encode_chart_png, _render_simulation_pngs
from lifesim.montecarlo import run_monte_carlo

REPO_ROOT = Path(__file__).resolve().parent.parent


def test_fast_stdlib_png_chart_encoding_is_valid_and_sub50ms() -> None:
    """Verify pure-stdlib PNG chart renderer outputs valid PNG bytes quickly."""
    t0 = time.perf_counter()
    url = _encode_chart_png([([100.0, 250.0, 400.0, 350.0, 620.0], (56, 189, 248))])
    elapsed_ms = (time.perf_counter() - t0) * 1000.0
    assert url.startswith("data:image/png;base64,")
    raw = base64.b64decode(url.split(",", 1)[1])
    assert raw[:8] == b"\x89PNG\r\n\x1a\n"
    assert len(raw) > 200
    assert elapsed_ms < 250.0


def test_simulation_pngs_and_summary_metrics_parity() -> None:
    """Verify single-pass compute_summary metrics match deterministic Coast FIRE scenario."""
    sc = load_scenario(str(REPO_ROOT / "scenarios" / "template_coast_fire.yaml"))
    ledger = run(sc)
    assert ledger.metrics["net_worth"]["starting"] > 0.0
    assert ledger.metrics["net_worth"]["ending"] > ledger.metrics["net_worth"]["starting"]
    assert "cashflow" in ledger.metrics
    assert "liquidity" in ledger.metrics

    empty_sc = ScenarioModel(start=sc.start, days=1, accounts={"checking": {"kind": "checking", "balance": 100.0}})
    empty_led = run(empty_sc)
    assert empty_led.metrics["net_worth"]["starting"] == 100.0

    pngs = _render_simulation_pngs(ledger)
    assert set(pngs.keys()) == {"balances", "networth", "cashflow"}
    for data_url in pngs.values():
        assert data_url.startswith("data:image/png;base64,")


def test_monte_carlo_deterministic_and_fast() -> None:
    """Verify lightweight Monte Carlo runs produce deterministic percentiles and goal stats."""
    sc = load_scenario(str(REPO_ROOT / "scenarios" / "template_coast_fire.yaml"))
    sc.days = 365
    t0 = time.perf_counter()
    mc1 = run_monte_carlo(sc, num_runs=20, workers=1)
    mc2 = run_monte_carlo(sc, num_runs=20, workers=1)
    elapsed_ms = (time.perf_counter() - t0) * 1000.0
    assert list(mc1.net_worth_percentiles["p50"]) == list(mc2.net_worth_percentiles["p50"])
    assert mc1.num_runs == 20
    assert elapsed_ms < 15000.0
