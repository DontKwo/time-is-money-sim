"""End-to-end Playwright test and screenshot verification for TimeIsMoneySim."""

from __future__ import annotations

import importlib
import json
import os
from pathlib import Path
import subprocess
import sys
import time
from typing import Any, Generator
from urllib.request import urlopen

from playwright.sync_api import Page, sync_playwright
import pytest

ROOT_DIR = Path(__file__).resolve().parents[2]
EXE_NAME = "time-is-money-sim.exe" if os.name == "nt" else "time-is-money-sim"
EXE_PATH = ROOT_DIR / "target" / "release" / EXE_NAME
SHOTS_DIR = ROOT_DIR / "assets" / "screenshots"
EVIDENCE_PATH = ROOT_DIR / "tests" / "ui_evidence.json"
NODE_ID = "tests/ui/test_gui.py::test_full_ui_matrix_and_controls"


def _find_host_binary() -> Path:
    if EXE_PATH.is_file():
        return EXE_PATH
    debug_path = ROOT_DIR / "target" / "debug" / EXE_NAME
    if debug_path.is_file():
        return debug_path
    pytest.fail(f"Built TimeIsMoneySim host binary missing at {EXE_PATH}")
    return EXE_PATH


def _wait_server_url(proc: subprocess.Popen[str]) -> str:
    deadline = time.monotonic() + 20.0
    while time.monotonic() < deadline:
        if proc.poll() is not None:
            raise RuntimeError(f"Host exited prematurely with code {proc.returncode}")
        if proc.stdout is not None:
            line = proc.stdout.readline().strip()
            if line.startswith("LISTENING "):
                return line.split(" ", 1)[1].strip()
        time.sleep(0.05)
    raise RuntimeError("Timed out waiting for headless server URL")


@pytest.fixture()
def app_url() -> Generator[str, None, None]:
    binary = _find_host_binary()
    proc = subprocess.Popen(
        [str(binary), "--headless-server", "0"],
        cwd=str(ROOT_DIR),
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
        encoding="utf-8",
        errors="replace",
    )
    try:
        url = _wait_server_url(proc)
        with urlopen(url, timeout=5.0) as resp:
            assert resp.status == 200
        yield url
    finally:
        proc.terminate()
        try:
            proc.wait(timeout=5.0)
        except subprocess.TimeoutExpired:
            proc.kill()
            proc.wait(timeout=5.0)


def _toolchain_root() -> Path | None:
    for cand in (
        os.environ.get("ADT_ROOT", ""),
        str(ROOT_DIR / ".toolchain" / "ai-dev-tools"),
        str(Path.home() / "projects" / "ai-dev-tools"),
    ):
        if cand and (Path(cand) / "src" / "adt" / "linter" / "ui_engine.py").exists():
            return Path(cand)
    return None


def _attach_source_hashes(interactions: list[dict[str, Any]]) -> None:
    root = _toolchain_root()
    if root is None:
        return
    src_dir = str(root / "src")
    sys.path.insert(0, src_dir)
    try:
        ui_config = importlib.import_module("adt.linter.ui_config")
        ui_engine = importlib.import_module("adt.linter.ui_engine")
        manifest = ui_engine.build_manifest(ROOT_DIR, ui_config.load_ui_config(ROOT_DIR))
        hashes = {c.id: c.source_hash for c in manifest.controls}
        for entry in interactions:
            digest = hashes.get(entry["control_id"])
            if digest:
                entry["source_hash"] = digest
    finally:
        if src_dir in sys.path:
            sys.path.remove(src_dir)


def _collect_metrics(page: Page) -> dict[str, Any]:
    return page.evaluate(
        """() => {
          const doc = document.documentElement;
          const chart = document.getElementById('chartSvgHost');
          const chartRect = chart ? chart.getBoundingClientRect() : null;
          const legendButtons = Array.from(document.querySelectorAll('[aria-label="Chart Series Toggles"] button'));
          const legendLabels = legendButtons.map(b => (b.textContent || '').trim());
          const rawFileInputs = Array.from(document.querySelectorAll('input[type="file"]'))
            .filter(el => !el.closest('.ui-file-dropzone')).length;
          return {
            theme: doc.getAttribute('data-theme'),
            innerWidth: window.innerWidth,
            innerHeight: window.innerHeight,
            scrollWidth: doc.scrollWidth,
            bgColor: getComputedStyle(document.body).backgroundColor,
            chartTop: chartRect ? chartRect.top : -1,
            chartHeight: chartRect ? chartRect.height : 0,
            legendLabels,
            rawFileInputs,
          };
        }"""
    )


def _parse_rgb_luminance(rgb_str: str) -> float:
    nums = [int(part) for part in "".join(c if c.isdigit() else " " for c in rgb_str).split()]
    if len(nums) < 3:
        return 0.0
    red_term = 0.2126 * nums[0]
    green_term = 0.7152 * nums[1]
    blue_term = 0.0722 * nums[2]
    return red_term + green_term + blue_term


def test_full_ui_matrix_and_controls(app_url: str) -> None:
    update_mode = os.environ.get("UPDATE_UI_EVIDENCE") == "1"
    SHOTS_DIR.mkdir(parents=True, exist_ok=True)
    console_errors: list[str] = []
    page_errors: list[str] = []
    bad_responses: list[str] = []
    interactions: list[dict[str, Any]] = []

    def rec(control_id: str, kind: str, screen: str) -> None:
        interactions.append(
            {
                "control_id": control_id,
                "input_kind": kind,
                "trusted": True,
                "control_state": "enabled",
                "test_node_id": NODE_ID,
                "sequence_number": len(interactions) + 1,
                "screen_state_id": screen,
            }
        )

    def wait_idle(page: Page, timeout_ms: int = 20000) -> None:
        page.wait_for_function("() => document.body.getAttribute('aria-busy') === null", timeout=timeout_ms)

    with sync_playwright() as pw:
        try:
            browser = pw.chromium.launch(headless=True)
        except Exception:  # noqa: 10
            browser = pw.chromium.launch(channel="msedge", headless=True)
        context = browser.new_context(viewport={"width": 1280, "height": 800}, color_scheme="dark")
        page = context.new_page()
        page.on("console", lambda m: console_errors.append(m.text) if m.type == "error" else None)
        page.on("pageerror", lambda err: page_errors.append(str(err)))
        page.on("response", lambda r: bad_responses.append(f"{r.status} {r.url}") if r.status >= 400 else None)

        page.goto(app_url, wait_until="networkidle")
        page.wait_for_selector('#kpiNetWorth:not(:has-text("--"))', timeout=25000)
        wait_idle(page)
        page.wait_for_selector("#chartSvgHost svg polyline", timeout=15000)
        page.wait_for_timeout(200)

        m_desktop_dark = _collect_metrics(page)
        assert m_desktop_dark["scrollWidth"] <= m_desktop_dark["innerWidth"]
        assert m_desktop_dark["rawFileInputs"] == 0
        assert _parse_rgb_luminance(m_desktop_dark["bgColor"]) < 45.0
        assert m_desktop_dark["chartTop"] < 340.0, f"Chart pushed too low: {m_desktop_dark}"
        assert m_desktop_dark["chartHeight"] >= 430.0, f"Chart too small: {m_desktop_dark}"
        assert not any("_" in lbl for lbl in m_desktop_dark["legendLabels"]), m_desktop_dark["legendLabels"]
        if update_mode:
            page.screenshot(path=str(SHOTS_DIR / "01_dashboard_dark.png"), full_page=False)

        page.click('[data-testid="header.theme_toggle"]')
        rec("header.theme_toggle", "mouse", "dashboard")
        page.wait_for_timeout(150)
        m_desktop_light = _collect_metrics(page)
        assert _parse_rgb_luminance(m_desktop_light["bgColor"]) > 180.0
        if update_mode:
            page.screenshot(path=str(SHOTS_DIR / "02_dashboard_light.png"), full_page=False)

        page.click('[data-testid="header.theme_toggle"]')
        page.wait_for_timeout(150)

        for width, height, shot_name in (
            (1920, 1080, "07_wide_dark.png"),
            (768, 1024, "08_tablet_dark.png"),
            (360, 780, "05_mobile_dark.png"),
        ):
            page.set_viewport_size({"width": width, "height": height})
            page.wait_for_timeout(150)
            m = _collect_metrics(page)
            assert m["scrollWidth"] <= m["innerWidth"], f"Overflow on {width}x{height}: {m}"
            kpis_ok = page.evaluate("""() => {
              const cells = Array.from(document.querySelectorAll('[aria-label="Simulation Summary Metrics"] > div'));
              for (let i = 0; i < cells.length; i++) {
                const a = cells[i].getBoundingClientRect();
                for (let j = i + 1; j < cells.length; j++) {
                  const b = cells[j].getBoundingClientRect();
                  const overlap = !(a.right <= b.left + 1 || b.right <= a.left + 1 || a.bottom <= b.top + 1 || b.bottom <= a.top + 1);
                  if (overlap) return false;
                }
              }
              return true;
            }""")
            assert kpis_ok, f"Overlapping KPI cells at {width}x{height}"
            if update_mode:
                page.screenshot(path=str(SHOTS_DIR / shot_name), full_page=False)

        page.click('[data-testid="header.theme_toggle"]')
        page.wait_for_timeout(150)
        m_mob_light = _collect_metrics(page)
        assert m_mob_light["scrollWidth"] <= m_mob_light["innerWidth"]
        if update_mode:
            page.screenshot(path=str(SHOTS_DIR / "06_mobile_light.png"), full_page=False)

        page.click('[data-testid="header.theme_toggle"]')
        page.set_viewport_size({"width": 1280, "height": 800})
        page.wait_for_timeout(150)

        page.select_option('[data-testid="scenario.select"]', "template_coast_fire.yaml")
        rec("scenario.select", "mouse", "dashboard")
        wait_idle(page)

        days_input = page.locator('[data-tid="scenario.days_input"]')
        days_input.click()
        days_input.fill("1095")
        rec("numeric.input", "keyboard", "dashboard")
        days_input.dispatch_event("wheel", {"deltaY": -120})
        assert days_input.input_value() == "1095"

        page.locator('[data-testid="charts.toggle_series"]').first.click()
        rec("charts.toggle_series", "mouse", "dashboard")

        page.click('[data-testid="sim.real_dollars_toggle"]')
        rec("sim.real_dollars_toggle", "mouse", "dashboard")
        wait_idle(page)
        page.click('[data-testid="sim.run_btn"]')
        rec("sim.run_btn", "mouse", "dashboard")
        wait_idle(page)

        page.click('[data-testid="more.toggle"]')
        rec("more.toggle", "mouse", "dashboard")
        page.click('[data-testid="sim.montecarlo_btn"]')
        rec("sim.montecarlo_btn", "mouse", "dashboard")
        wait_idle(page, 40000)
        page.wait_for_selector('#chartSvgHost img[alt="Analytics chart"]', timeout=15000)
        if update_mode:
            page.screenshot(path=str(SHOTS_DIR / "hero.png"), full_page=False)

        page.click('[data-testid="sim.sensitivity_btn"]')
        rec("sim.sensitivity_btn", "mouse", "dashboard")
        wait_idle(page, 30000)

        page.click('[data-testid="sim.backtest_btn"]')
        rec("sim.backtest_btn", "mouse", "dashboard")
        wait_idle(page, 30000)

        page.select_option('[data-testid="sim.crisis_select"]', "1973_stagflation")
        rec("sim.crisis_select", "mouse", "dashboard")
        page.click('[data-testid="sim.crisis_btn"]')
        rec("sim.crisis_btn", "mouse", "dashboard")
        wait_idle(page)

        for tid in (
            "sim.export_btn",
            "sim.export_png_btn",
            "sim.export_html_btn",
            "charts.networth_tab",
            "charts.cashflow_tab",
            "charts.analytics_tab",
            "charts.comparison_tab",
            "charts.balances_tab",
            "ledger.hide_daily",
        ):
            page.click(f'[data-testid="{tid}"]')
            rec(tid, "mouse", "dashboard")

        page.click('[data-testid="header.display_btn"]')
        rec("header.display_btn", "mouse", "dashboard")
        sym_in = page.locator('[data-testid="display.symbol_input"]')
        sym_in.fill("$")
        rec("display.symbol_input", "keyboard", "display")
        page.select_option('[data-testid="display.locale_select"]', "en-US")
        rec("display.locale_select", "mouse", "display")
        page.click('[data-testid="display.save_btn"]')
        rec("display.save_btn", "mouse", "display")
        page.click('[data-testid="header.display_btn"]')
        page.click('[data-testid="display.cancel_btn"]')
        rec("display.cancel_btn", "mouse", "display")

        page.click('[data-testid="app.assumptions"]')
        rec("app.assumptions", "mouse", "dashboard")
        page.click('[data-testid="app.assumptions_close"]')
        rec("app.assumptions_close", "mouse", "assumptions")

        page.click('[data-testid="workspace.studio_tab"]')
        rec("workspace.studio_tab", "mouse", "studio")
        page.fill('[data-testid="studio.start_input"]', "2026-01-01")
        rec("studio.start_input", "keyboard", "studio")
        page.fill('[data-tid="studio.days_input"]', "1095")
        rec("numeric.input", "keyboard", "studio")
        page.fill('[data-tid="studio.seed_input"]', "77")
        rec("numeric.input", "keyboard", "studio")
        page.fill('[data-testid="studio.library_name_input"]', "My E2E Plan")
        rec("studio.library_name_input", "keyboard", "studio")
        page.click('[data-testid="studio.save_library_btn"]')
        rec("studio.save_library_btn", "mouse", "studio")
        page.locator('[data-testid="studio.library_load_btn"]').first.click()
        rec("studio.library_load_btn", "mouse", "studio")
        page.locator('[data-testid="studio.library_delete_btn"]').first.click()
        rec("studio.library_delete_btn", "mouse", "studio")
        page.click('[data-testid="studio.undo"]')
        rec("studio.undo", "mouse", "studio")
        page.click('[data-testid="studio.load_preset_btn"]')
        rec("studio.load_preset_btn", "mouse", "studio")
        page.click('[data-testid="confirm.cancel"]')
        rec("confirm.cancel", "mouse", "confirm")
        page.click('[data-testid="studio.load_preset_btn"]')
        page.click('[data-testid="confirm.accept"]')
        rec("confirm.accept", "mouse", "confirm")
        page.click('[data-testid="studio.tax_enabled_toggle"]')
        rec("studio.tax_enabled_toggle", "mouse", "studio")
        page.select_option('[data-testid="studio.tax_year_select"]', "2026")
        rec("studio.tax_year_select", "mouse", "studio")
        page.select_option('[data-testid="studio.filing_status_select"]', "single")
        rec("studio.filing_status_select", "mouse", "studio")
        page.select_option('[data-testid="studio.state_tax_select"]', "TX")
        rec("studio.state_tax_select", "mouse", "studio")
        page.click('[data-testid="studio.ss_enabled_toggle"]')
        rec("studio.ss_enabled_toggle", "mouse", "studio")
        page.fill('[data-tid="studio.ss_benefit_input"]', "2800")
        rec("numeric.input", "keyboard", "studio")
        page.click('[data-testid="studio.rmd_enabled_toggle"]')
        rec("studio.rmd_enabled_toggle", "mouse", "studio")
        page.locator('[data-testid="studio.account_kind_select"]').first.select_option("checking")
        rec("studio.account_kind_select", "mouse", "studio")
        page.locator('[data-testid="studio.paycheck_enable_toggle"]').first.click()
        rec("studio.paycheck_enable_toggle", "mouse", "studio")
        page.locator('[data-testid="studio.flow_enable_toggle"]').first.click()
        rec("studio.flow_enable_toggle", "mouse", "studio")
        page.click('[data-testid="studio.add_account_btn"]')
        rec("studio.add_account_btn", "mouse", "studio")
        page.click('[data-testid="studio.add_paycheck_btn"]')
        rec("studio.add_paycheck_btn", "mouse", "studio")
        page.click('[data-testid="studio.add_flow_btn"]')
        rec("studio.add_flow_btn", "mouse", "studio")
        page.click('[data-testid="studio.add_event_btn"]')
        rec("studio.add_event_btn", "mouse", "studio")
        page.click('[data-testid="studio.add_policy_btn"]')
        rec("studio.add_policy_btn", "mouse", "studio")
        page.click('[data-testid="studio.download_yaml_btn"]')
        rec("studio.download_yaml_btn", "mouse", "studio")
        page.click('[data-testid="studio.start_fresh"]')
        rec("studio.start_fresh", "mouse", "studio")
        if update_mode:
            page.screenshot(path=str(SHOTS_DIR / "03_studio_dark.png"), full_page=False)
        page.click('[data-testid="studio.run_custom_btn"]')
        rec("studio.run_custom_btn", "mouse", "studio")
        wait_idle(page)

        page.click('[data-testid="workspace.compare_tab"]')
        rec("workspace.compare_tab", "mouse", "compare")
        page.locator('[data-testid="compare.scenario_checkbox"]').first.click()
        rec("compare.scenario_checkbox", "mouse", "compare")
        page.click('[data-testid="compare.include_studio_toggle"]')
        rec("compare.include_studio_toggle", "mouse", "compare")
        page.click('[data-testid="compare.run_btn"]')
        rec("compare.run_btn", "mouse", "compare")
        wait_idle(page, 30000)
        page.wait_for_selector('#chartSvgHost img, main img[alt="Scenario comparison chart"]', timeout=15000)
        if update_mode:
            page.screenshot(path=str(SHOTS_DIR / "04_compare_dark.png"), full_page=False)

        page.click('[data-testid="workspace.dashboard_tab"]')
        rec("workspace.dashboard_tab", "mouse", "dashboard")

        context.close()
        browser.close()

    assert not bad_responses, f"HTTP errors: {bad_responses}"
    assert not console_errors, f"Console errors: {console_errors}"
    assert not page_errors, f"Page errors: {page_errors}"

    if update_mode:
        _attach_source_hashes(interactions)
        evidence = {
            "run_id": f"playwright-{int(time.time())}",
            "framework": "web",
            "commit": subprocess.run(["git", "rev-parse", "HEAD"], cwd=str(ROOT_DIR), capture_output=True, text=True, check=False).stdout.strip() or "HEAD",
            "interactions": interactions,
            "screenshots": sorted(p.name for p in SHOTS_DIR.glob("*.png")),
            "consoleErrors": 0,
            "pageErrors": 0,
        }
        EVIDENCE_PATH.write_text(json.dumps(evidence, indent=2), encoding="utf-8")
    else:
        assert EVIDENCE_PATH.is_file(), "tests/ui_evidence.json missing"
