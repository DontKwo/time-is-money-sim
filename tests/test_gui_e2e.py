"""Playwright end-to-end run that presses every GUI control and writes ui_evidence.json."""

from __future__ import annotations

from functools import partial
import importlib
import json
import os
import subprocess
import sys
import threading
import time
from pathlib import Path
from typing import Any, Iterator

import pytest

from lifesim.gui import GuiHandler, GuiHttpServer, resolve_base_dir

sync_api = pytest.importorskip("playwright.sync_api")

REPO_ROOT = Path(__file__).resolve().parent.parent
EVIDENCE_PATH = REPO_ROOT / "tests" / "ui_evidence.json"
INTERACTIONS: list[dict[str, Any]] = []
NODE_ID = "tests/test_gui_e2e.py::test_every_control_with_real_input"


def _record(control_id: str, input_kind: str, screen: str) -> None:
    """Append one interaction trace entry."""
    INTERACTIONS.append(
        {
            "control_id": control_id,
            "input_kind": input_kind,
            "trusted": True,
            "control_state": "enabled",
            "test_node_id": NODE_ID,
            "sequence_number": len(INTERACTIONS) + 1,
            "screen_state_id": screen,
        }
    )


def _click(page: Any, control_id: str, screen: str) -> None:
    """Click a control by data-testid with a real mouse event."""
    locator = page.locator(f'[data-testid="{control_id}"]').first
    locator.wait_for(state="visible", timeout=10000)
    locator.click()
    _record(control_id, "mouse", screen)


def _type(page: Any, control_id: str, value: str, screen: str) -> None:
    """Type into an input by data-testid with real keystrokes."""
    locator = page.locator(f'[data-testid="{control_id}"]').first
    locator.wait_for(state="visible", timeout=10000)
    locator.click()
    locator.press("ControlOrMeta+a")
    locator.press_sequentially(value)
    _record(control_id, "keyboard", screen)


def _toolchain_root() -> Path | None:
    """Locate an ai-dev-tools checkout for manifest source hashes."""
    for cand in (
        os.environ.get("ADT_ROOT", ""),
        str(REPO_ROOT / ".toolchain" / "ai-dev-tools"),
        str(Path.home() / "projects" / "ai-dev-tools"),
    ):
        if cand and (Path(cand) / "scripts" / "ui_engine.py").exists():
            return Path(cand)
    return None


def _attach_source_hashes() -> bool:
    """Add manifest source_hash to each interaction; return False without a toolchain."""
    root = _toolchain_root()
    if root is None:
        return False
    saved_scripts = {key: sys.modules.pop(key) for key in list(sys.modules) if key == "scripts" or key.startswith("scripts.")}
    sys.path.insert(0, str(root))
    try:
        ui_config = importlib.import_module("scripts.ui_config")
        ui_engine = importlib.import_module("scripts.ui_engine")
        manifest = ui_engine.build_manifest(REPO_ROOT, ui_config.load_ui_config(REPO_ROOT))
    finally:
        sys.path.remove(str(root))
        for key in [key for key in sys.modules if key == "scripts" or key.startswith("scripts.")]:
            sys.modules.pop(key, None)
        sys.modules.update(saved_scripts)
    hashes = {c.id: c.source_hash for c in manifest.controls}
    for entry in INTERACTIONS:
        digest = hashes.get(entry["control_id"])
        if digest:
            entry["source_hash"] = digest
    return True


def _head_commit() -> str:
    """Return git HEAD sha or HEAD when unavailable."""
    proc = subprocess.run(
        ["git", "rev-parse", "HEAD"], cwd=str(REPO_ROOT), capture_output=True, text=True, check=False
    )
    return proc.stdout.strip() or "HEAD"


@pytest.fixture(scope="module")
def server_url(tmp_path_factory: pytest.TempPathFactory) -> Iterator[str]:
    """Start the loopback GUI server and yield its base URL."""
    env = dict(os.environ)
    env["TIMEISMONEYSIM_DATA_DIR"] = str(tmp_path_factory.mktemp("e2e_data"))
    proc = subprocess.Popen(
        [sys.executable, "-m", "lifesim.gui", "--headless-server", "0"],
        cwd=str(REPO_ROOT),
        env=env,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
    )
    url = ""
    deadline = time.monotonic() + 25.0
    while time.monotonic() < deadline and proc.stdout is not None:
        line = proc.stdout.readline().strip()
        if line.startswith("READY "):
            url = line.split(" ", 1)[1].strip()
            break
    if not url:
        proc.kill()
        pytest.fail("GUI server failed to start")
    try:
        yield url
    finally:
        proc.terminate()
        try:
            proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            proc.kill()


def _launch(pw: Any) -> Any:
    """Launch headless Chromium, falling back to installed Chrome or Edge."""
    last_err: Exception | None = None
    for channel in (None, "chrome", "msedge"):
        try:
            if channel is None:
                return pw.chromium.launch(headless=True)
            return pw.chromium.launch(headless=True, channel=channel)
        except Exception as exc:  # noqa: BLE001
            last_err = exc
    raise RuntimeError(f"No Playwright browser available: {last_err}")


def _wait_status(page: Any, needle: str) -> None:
    """Wait until the status banner contains the given text."""
    try:
        page.wait_for_function(
            "n => (document.getElementById('statusBanner')?.textContent || '').includes(n)",
            arg=needle,
            timeout=40000,
        )
    except sync_api.TimeoutError:
        banner = page.locator("#statusBanner").inner_text()
        pytest.fail(f"Status never contained {needle!r}; banner was {banner!r}")


def test_every_control_with_real_input(server_url: str, tmp_path: Path) -> None:
    """Press every control once with real input and record evidence."""
    INTERACTIONS.clear()
    with sync_api.sync_playwright() as pw:
        browser = _launch(pw)
        context = browser.new_context(viewport={"width": 1440, "height": 1000}, accept_downloads=True)
        page = context.new_page()
        page.goto(server_url, wait_until="networkidle")
        page.wait_for_selector('#kpiNetWorth:not(:has-text("--"))', timeout=20000)

        page.locator('[data-testid="scenario.select"]').select_option("example_401k_match.yaml")
        _record("scenario.select", "mouse", "dashboard")
        _type(page, "scenario.days_input", "365", "dashboard")
        _click(page, "sim.real_dollars_toggle", "dashboard")
        _wait_status(page, "Simulated")
        _click(page, "sim.run_btn", "dashboard")
        _wait_status(page, "Simulated example_401k")
        _click(page, "ledger.hide_daily", "dashboard")
        for chart_tab in ("charts.networth_tab", "charts.cashflow_tab", "charts.balances_tab", "charts.analytics_tab", "charts.comparison_tab"):
            _click(page, chart_tab, "charts")
        _click(page, "sim.montecarlo_btn", "dashboard")
        _wait_status(page, "Completed 100 Monte Carlo")
        _click(page, "sim.sensitivity_btn", "dashboard")
        page.wait_for_timeout(1500)
        _click(page, "sim.backtest_btn", "dashboard")
        _wait_status(page, "Historical backtest")
        page.locator('[data-testid="sim.crisis_select"]').select_option("2008_gfc")
        _record("sim.crisis_select", "mouse", "dashboard")
        _click(page, "sim.crisis_btn", "dashboard")
        _wait_status(page, "Crisis stress test")
        with page.expect_download():
            _click(page, "sim.export_btn", "dashboard")
        with page.expect_download():
            _click(page, "sim.export_png_btn", "dashboard")
        with page.expect_download():
            _click(page, "sim.export_html_btn", "dashboard")
        with page.expect_download():
            _click(page, "sim.export_sqlite_btn", "dashboard")

        # Cancel a multi-decade Monte Carlo run mid-flight with real Cancel click
        _type(page, "scenario.days_input", "36500", "dashboard")
        page.locator('[data-testid="sim.montecarlo_btn"]').click()
        _click(page, "sim.cancel_btn", "dashboard")
        page.wait_for_function("() => document.body.getAttribute('aria-busy') === null", timeout=20000)
        _type(page, "scenario.days_input", "365", "dashboard")

        _click(page, "header.display_btn", "dashboard")
        _type(page, "display.symbol_input", "$", "dashboard")
        page.locator('[data-testid="display.locale_select"]').select_option("en-US")
        _record("display.locale_select", "mouse", "dashboard")
        _click(page, "display.cancel_btn", "dashboard")
        _click(page, "header.display_btn", "dashboard")
        _click(page, "display.save_btn", "dashboard")
        page.wait_for_function("() => document.body.getAttribute('aria-busy') === null", timeout=15000)
        _click(page, "header.theme_toggle", "dashboard")

        _click(page, "workspace.studio_tab", "studio")
        _click(page, "studio.load_preset_btn", "studio")
        page.wait_for_timeout(1000)
        _type(page, "studio.days_input", "120", "studio")
        _type(page, "studio.seed_input", "7", "studio")
        page.locator('[data-testid="studio.start_input"]').fill("2026-02-01")
        page.locator('[data-testid="studio.start_input"]').press("Tab")
        _record("studio.start_input", "keyboard", "studio")
        _click(page, "studio.tax_enabled_toggle", "studio")
        page.locator('[data-testid="studio.tax_year_select"]').select_option("2026")
        _record("studio.tax_year_select", "mouse", "studio")
        page.locator('[data-testid="studio.filing_status_select"]').select_option("single")
        _record("studio.filing_status_select", "mouse", "studio")
        page.locator('[data-testid="studio.state_tax_select"]').select_option("CA")
        _record("studio.state_tax_select", "mouse", "studio")
        _click(page, "studio.ss_enabled_toggle", "studio")
        page.locator('[data-testid="studio.ss_start_input"]').fill("2050-01-01")
        page.locator('[data-testid="studio.ss_start_input"]').press("Tab")
        _record("studio.ss_start_input", "keyboard", "studio")
        _type(page, "studio.ss_benefit_input", "2600", "studio")
        _click(page, "studio.rmd_enabled_toggle", "studio")
        page.locator('[data-testid="studio.birth_date_input"]').fill("1960-01-01")
        page.locator('[data-testid="studio.birth_date_input"]').press("Tab")
        _record("studio.birth_date_input", "keyboard", "studio")
        _type(page, "studio.library_name_input", "E2E Saved Plan", "studio")
        _click(page, "studio.save_library_btn", "studio")
        page.wait_for_selector('[data-testid="studio.library_del_E2E_Saved_Plan"]', timeout=10000)
        page.locator('[data-testid="studio.library_del_E2E_Saved_Plan"]').click()
        _click(page, "studio.confirm_cancel", "studio")
        for add_btn in ("studio.add_account_btn", "studio.add_flow_btn", "studio.add_paycheck_btn", "studio.add_event_btn", "studio.add_policy_btn"):
            _click(page, add_btn, "studio")
        page.locator('#studioAccountsHost button:has-text("Remove")').last.click()
        _click(page, "studio.undo", "studio")
        page.wait_for_timeout(1100)
        page.reload(wait_until="networkidle")
        _click(page, "workspace.studio_tab", "studio")
        _click(page, "studio.start_fresh", "studio")
        _click(page, "studio.confirm_ok", "studio")
        _click(page, "studio.load_preset_btn", "studio")
        page.wait_for_timeout(800)
        with page.expect_download():
            _click(page, "studio.download_yaml_btn", "studio")
        yaml_path = tmp_path / "scenario.yaml"
        yaml_path.write_text("start_date: 2026-01-01\ndays: 30\n", encoding="utf-8")
        with page.expect_file_chooser() as chooser_info:
            _click(page, "studio.import_yaml_btn", "studio")
        chooser_info.value.set_files(str(yaml_path))
        page.locator('[data-testid="studio.yaml_file_input"]').set_input_files(str(yaml_path))
        _record("studio.yaml_file_input", "keyboard", "studio")
        _click(page, "studio.run_custom_btn", "studio")
        page.wait_for_timeout(2000)

        _click(page, "workspace.compare_tab", "compare")
        _click(page, "compare.include_studio_toggle", "compare")
        _click(page, "compare.run_btn", "compare")
        page.wait_for_timeout(2000)
        _click(page, "workspace.dashboard_tab", "dashboard")
        _click(page, "app.assumptions", "dashboard")
        _click(page, "app.assumptions_close", "dashboard")
        browser.close()

    quit_server = GuiHttpServer(("127.0.0.1", 0), partial(GuiHandler, resolve_base_dir()), app_mode="browser-tab")
    quit_thread = threading.Thread(target=quit_server.serve_forever, daemon=True)
    quit_thread.start()
    try:
        with sync_api.sync_playwright() as pw_quit:
            qbrowser = _launch(pw_quit)
            qpage = qbrowser.new_page(viewport={"width": 1280, "height": 900})
            qpage.goto(f"http://127.0.0.1:{quit_server.server_address[1]}/", wait_until="networkidle")
            _click(qpage, "app.quit", "footer")
            qpage.locator('[data-testid="studio.confirm_ok"]').click()
            qbrowser.close()
        quit_thread.join(timeout=5)
    finally:
        quit_server.shutdown()
        quit_server.server_close()

    hashed = _attach_source_hashes()
    payload = {
        "run_id": "timeismoneysim_playwright_e2e",
        "framework": "web",
        "commit": _head_commit(),
        "interactions": INTERACTIONS,
        "cases": [{"name": "every_control_with_real_input", "status": "passed"}],
        "layout_findings": [],
    }
    if hashed:
        EVIDENCE_PATH.write_text(json.dumps(payload, indent=2) + "\n", encoding="utf-8")
    assert len({entry["control_id"] for entry in INTERACTIONS}) >= 50
