"""Browser UI verification tests covering Section 8.4 requirements."""

from __future__ import annotations

from functools import partial
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import threading
import time
import urllib.request
from typing import Any

import pytest
from playwright.sync_api import sync_playwright

from lifesim.gui import GuiHandler, GuiHttpServer, resolve_base_dir

from tests.ui.conftest import launch_browser

ALL_SCENARIO_NAMES = [p.name for p in sorted(Path("scenarios").glob("*.yaml"))]


def _diff_leaf_paths(obj_a: Any, obj_b: Any, prefix: str = "") -> list[str]:
    is_num_a = isinstance(obj_a, (int, float)) and not isinstance(obj_a, bool)
    is_num_b = isinstance(obj_b, (int, float)) and not isinstance(obj_b, bool)
    if is_num_a and is_num_b:
        return [] if float(obj_a) == float(obj_b) else [prefix or "<value>"]
    if type(obj_a) is not type(obj_b):
        return [prefix or "<root>"]
    if isinstance(obj_a, dict):
        keys = sorted(set(obj_a.keys()) | set(obj_b.keys()))
        diffs: list[str] = []
        for key in keys:
            sub = f"{prefix}.{key}" if prefix else key
            if key not in obj_a or key not in obj_b:
                diffs.append(sub)
            else:
                diffs.extend(_diff_leaf_paths(obj_a[key], obj_b[key], sub))
        return diffs
    if isinstance(obj_a, list):
        if len(obj_a) != len(obj_b):
            return [prefix or "<list>"]
        diffs = []
        for idx, (item_a, item_b) in enumerate(zip(obj_a, obj_b)):
            diffs.extend(_diff_leaf_paths(item_a, item_b, f"{prefix}[{idx}]"))
        return diffs
    if obj_a != obj_b:
        return [prefix or "<value>"]
    return []


def test_first_load_runs_coast_fire(ui_page: Any) -> None:
    kpi_text = ui_page.locator("#kpiNetWorth").inner_text().strip()
    assert kpi_text != "--" and kpi_text.startswith("$")
    selected = ui_page.locator('[data-testid="scenario.select"]').input_value()
    assert selected == "template_coast_fire.yaml"
    options = ui_page.locator('[data-testid="scenario.select"] option').all_inner_texts()
    assert not any(label in ("Mvp", "Transfer") for label in options)


def test_run_button_disabled_while_running(ui_page: Any) -> None:
    def _delay_route(route: Any) -> None:
        time.sleep(0.4)
        route.continue_()

    ui_page.route("**/api/simulate", _delay_route)
    ui_page.click('[data-testid="sim.run_btn"]')
    assert ui_page.locator('[data-testid="sim.run_btn"]').is_disabled()
    assert ui_page.locator("body").get_attribute("aria-busy") == "true"
    ui_page.wait_for_function("() => document.body.getAttribute('aria-busy') === null", timeout=15000)
    assert ui_page.locator('[data-testid="sim.run_btn"]').is_enabled()


def test_days_out_of_range_blocked_in_ui(ui_page: Any) -> None:
    sent_requests: list[str] = []
    ui_page.on("request", lambda req: sent_requests.append(req.url) if "/api/" in req.url else None)
    ui_page.fill('[data-testid="scenario.days_input"]', "400000")
    ui_page.click('[data-testid="sim.run_btn"]')
    assert not sent_requests
    assert "36,500" in ui_page.locator("#statusBanner").inner_text()


def test_monte_carlo_shows_progress_and_fan(ui_page: Any) -> None:
    ui_page.fill('[data-testid="scenario.days_input"]', "365")
    ui_page.click('[data-testid="sim.montecarlo_btn"]')
    ui_page.wait_for_selector('#chartSvgHost polygon[fill-opacity]', timeout=90000)
    assert ui_page.locator('#chartSvgHost polygon[fill-opacity]').count() >= 1


def test_export_png_on_demand(ui_page: Any, tmp_path: Path) -> None:
    run_bodies: list[dict[str, Any]] = []

    def _capture(route: Any) -> None:
        raw = route.request.post_data_json
        if isinstance(raw, dict):
            run_bodies.append(raw)
        route.continue_()

    ui_page.route("**/api/simulate", _capture)
    ui_page.click('[data-testid="sim.run_btn"]')
    ui_page.wait_for_function("() => document.body.getAttribute('aria-busy') === null", timeout=15000)
    assert run_bodies and run_bodies[-1].get("png") is False

    with ui_page.expect_download(timeout=90000) as dl_info:
        ui_page.click('[data-testid="sim.export_png_btn"]')
    saved_path = tmp_path / dl_info.value.suggested_filename
    dl_info.value.save_as(str(saved_path))
    assert saved_path.stat().st_size > 5000


def test_negative_money_format(ui_page: Any) -> None:
    ui_page.select_option('[data-testid="scenario.select"]', "example_debt_payoff.yaml")
    ui_page.click('[data-testid="sim.run_btn"]')
    ui_page.wait_for_function("() => document.body.getAttribute('aria-busy') === null", timeout=15000)
    ui_page.click('[data-testid="ledger.hide_daily"]')
    body_text = ui_page.locator("body").inner_text()
    assert "$-" not in body_text


def test_theme_and_session_survive_restart(tmp_path: Path) -> None:
    env = dict(os.environ)
    env["TIMEISMONEYSIM_DATA_DIR"] = str(tmp_path)

    def _boot_server() -> tuple[subprocess.Popen[str], str]:
        proc = subprocess.Popen(
            [sys.executable, "-m", "lifesim.gui", "--headless-server", "0"],
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            env=env,
        )
        deadline = time.monotonic() + 25.0
        while time.monotonic() < deadline and proc.stdout is not None:
            line = proc.stdout.readline().strip()
            if line.startswith("READY "):
                return proc, line.split(" ", 1)[1].strip()
        proc.kill()
        raise RuntimeError("Server failed to boot.")

    proc1, url1 = _boot_server()
    try:
        with sync_playwright() as pw:
            browser = launch_browser(pw)
            context = browser.new_context(viewport={"width": 1280, "height": 900}, color_scheme="dark")
            page = context.new_page()
            page.goto(url1, wait_until="networkidle")
            page.wait_for_selector('#kpiNetWorth:not(:has-text("--"))', timeout=20000)
            page.click('[data-testid="header.theme_toggle"]')
            page.click('[data-testid="workspace.studio_tab"]')
            page.click('[data-testid="studio.add_account_btn"]')
            page.wait_for_timeout(1200)
            context.close()
            browser.close()
    finally:
        proc1.terminate()
        proc1.wait(timeout=5)

    proc2, url2 = _boot_server()
    try:
        with sync_playwright() as pw:
            browser = launch_browser(pw)
            context = browser.new_context(viewport={"width": 1280, "height": 900}, color_scheme="dark")
            page = context.new_page()
            page.goto(url2, wait_until="networkidle")
            page.wait_for_selector('#kpiNetWorth:not(:has-text("--"))', timeout=20000)
            assert page.locator("html").get_attribute("data-theme") == "light"
            page.click('[data-testid="workspace.studio_tab"]')
            assert page.locator('[data-testid="studio.start_fresh"]').is_visible()
            page.click('[data-testid="studio.start_fresh"]')
            assert page.locator("#confirmDialog").is_visible()
            page.click('[data-testid="studio.confirm_cancel"]')
            context.close()
            browser.close()
    finally:
        proc2.terminate()
        proc2.wait(timeout=5)


@pytest.mark.parametrize("scenario_file", ALL_SCENARIO_NAMES)
def test_studio_round_trip_is_lossless(ui_page: Any, gui_server: str, tmp_path: Path, scenario_file: str) -> None:
    with urllib.request.urlopen(f"{gui_server}api/scenario-detail?name={scenario_file}", timeout=10) as resp:
        detail = json.loads(resp.read().decode("utf-8"))
    expected_cfg = detail["config"]

    req = urllib.request.Request(
        f"{gui_server}api/simulate",
        data=json.dumps({"scenario": scenario_file, "png": False}).encode("utf-8"),
        headers={"Content-Type": "application/json"},
        method="POST",
    )
    with urllib.request.urlopen(req, timeout=20) as resp:
        dash_res = json.loads(resp.read().decode("utf-8"))
    expected_nw = dash_res["kpis"]["endingNetWorth"]

    captured_posts: list[dict[str, Any]] = []

    def _intercept(route: Any) -> None:
        data = route.request.post_data_json
        if isinstance(data, dict):
            captured_posts.append(data)
        route.continue_()

    ui_page.route("**/api/simulate-custom", _intercept)
    is_fixture = scenario_file in ("example_mvp.yaml", "example_transfer.yaml")
    if is_fixture:
        tmp_yaml = tmp_path / scenario_file
        tmp_yaml.write_text(detail["yamlText"], encoding="utf-8")
        ui_page.click('[data-testid="workspace.studio_tab"]')
        ui_page.locator('[data-testid="studio.yaml_file_input"]').set_input_files(str(tmp_yaml))
        ui_page.wait_for_function("() => (document.getElementById('statusBanner')?.textContent || '').includes('Imported')", timeout=10000)
    else:
        ui_page.select_option('[data-testid="scenario.select"]', scenario_file)
        ui_page.click('[data-testid="workspace.studio_tab"]')
        ui_page.click('[data-testid="studio.load_preset_btn"]')
        ui_page.wait_for_function("() => (document.getElementById('statusBanner')?.textContent || '').includes('Loaded')", timeout=10000)

    ui_page.click('[data-testid="studio.run_custom_btn"]')
    ui_page.wait_for_function("() => document.body.getAttribute('aria-busy') === null", timeout=15000)

    assert captured_posts
    sent_cfg = captured_posts[-1]["config"]
    assert _diff_leaf_paths(expected_cfg, sent_cfg) == []
    ui_nw_text = ui_page.locator("#kpiNetWorth").inner_text().replace("$", "").replace(",", "")
    assert float(ui_nw_text) == pytest.approx(expected_nw, abs=0.05)


def test_studio_edit_changes_only_that_field(ui_page: Any, gui_server: str) -> None:
    with urllib.request.urlopen(f"{gui_server}api/scenario-detail?name=example_401k_match.yaml", timeout=10) as resp:
        orig_cfg = json.loads(resp.read().decode("utf-8"))["config"]

    ui_page.select_option('[data-testid="scenario.select"]', "example_401k_match.yaml")
    ui_page.click('[data-testid="workspace.studio_tab"]')
    ui_page.click('[data-testid="studio.load_preset_btn"]')
    ui_page.wait_for_function("() => (document.getElementById('statusBanner')?.textContent || '').includes('Loaded')", timeout=10000)

    bal_input = ui_page.locator('#studioAccountsHost input[type="number"]').first
    cur_val = float(bal_input.input_value())
    bal_input.fill(str(cur_val + 1000.0))

    captured: list[dict[str, Any]] = []
    ui_page.route("**/api/simulate-custom", lambda r: (captured.append(r.request.post_data_json), r.continue_()))
    ui_page.click('[data-testid="studio.run_custom_btn"]')
    ui_page.wait_for_function("() => document.body.getAttribute('aria-busy') === null", timeout=15000)

    diffs = _diff_leaf_paths(orig_cfg, captured[-1]["config"])
    assert len(diffs) == 1
    assert diffs[0].endswith(".balance") or diffs[0].endswith(".principal")


def test_studio_remove_undo(ui_page: Any) -> None:
    ui_page.click('[data-testid="workspace.studio_tab"]')
    before_count = ui_page.locator("#studioAccountsHost tbody tr").count()
    assert before_count >= 1
    ui_page.locator("#studioAccountsHost tbody tr button").first.click()
    assert ui_page.locator("#studioAccountsHost tbody tr").count() == before_count - 1
    assert ui_page.locator('[data-testid="studio.undo"]').is_visible()
    ui_page.click('[data-testid="studio.undo"]')
    assert ui_page.locator("#studioAccountsHost tbody tr").count() == before_count


def test_studio_replace_confirm(ui_page: Any) -> None:
    ui_page.click('[data-testid="workspace.studio_tab"]')
    ui_page.click('[data-testid="studio.add_account_btn"]')
    after_add = ui_page.locator("#studioAccountsHost tbody tr").count()

    ui_page.click('[data-testid="studio.load_preset_btn"]')
    assert ui_page.locator("#confirmDialog").is_visible()
    focused_tid = ui_page.evaluate("() => document.activeElement?.getAttribute('data-testid')")
    assert focused_tid == "studio.confirm_cancel"

    ui_page.click('[data-testid="studio.confirm_cancel"]')
    assert ui_page.locator("#studioAccountsHost tbody tr").count() == after_add

    ui_page.click('[data-testid="studio.load_preset_btn"]')
    ui_page.click('[data-testid="studio.confirm_ok"]')
    ui_page.wait_for_function("() => (document.getElementById('statusBanner')?.textContent || '').includes('Loaded')", timeout=10000)


def test_wheel_does_not_change_number_input(ui_page: Any) -> None:
    inp = ui_page.locator('[data-testid="scenario.days_input"]')
    before = inp.input_value()
    inp.focus()
    box = inp.bounding_box()
    assert box is not None
    ui_page.mouse.move(box["x"] + box["width"] / 2, box["y"] + box["height"] / 2)
    ui_page.mouse.wheel(0, -120)
    assert inp.input_value() == before


def _relative_luminance(rgb_str: str) -> float:
    nums = [int(part.strip()) for part in rgb_str.replace("rgb(", "").replace("rgba(", "").replace(")", "").split(",")[:3]]
    linear: list[float] = []
    for channel in nums:
        norm = channel / 255.0
        linear.append(norm / 12.92 if norm <= 0.03928 else ((norm + 0.055) / 1.055) ** 2.4)
    red_term = 0.2126 * linear[0]
    green_term = 0.7152 * linear[1]
    blue_term = 0.0722 * linear[2]
    return red_term + green_term + blue_term


def test_contrast_primary_button_dark(ui_page: Any) -> None:
    colors = ui_page.evaluate(
        """() => {
          const btn = document.querySelector('[data-testid="sim.run_btn"]');
          const cs = getComputedStyle(btn);
          return { fg: cs.color, bg: cs.backgroundColor };
        }"""
    )
    lum_fg = _relative_luminance(colors["fg"])
    lum_bg = _relative_luminance(colors["bg"])
    ratio = (max(lum_fg, lum_bg) + 0.05) / (min(lum_fg, lum_bg) + 0.05)
    assert ratio >= 4.5


def test_touch_targets_44(ui_page: Any) -> None:
    ui_page.set_viewport_size({"width": 360, "height": 800})
    for tab in ("workspace.dashboard_tab", "workspace.studio_tab", "workspace.compare_tab"):
        ui_page.click(f'[data-testid="{tab}"]')
        bad = ui_page.evaluate(
            """() => {
              const items = Array.from(document.querySelectorAll('button, select, input:not([type="checkbox"]), label.check-row'));
              const out = [];
              for (const el of items) {
                const r = el.getBoundingClientRect();
                if (r.width === 0 && r.height === 0) continue;
                if (r.height < 43.5) out.push({ tag: el.tagName, text: el.textContent?.slice(0, 30), h: r.height });
              }
              return out;
            }"""
        )
        assert not bad, f"Undersized controls on {tab}: {bad}"


def test_tabs_keyboard(ui_page: Any) -> None:
    dash_tab = ui_page.locator('[data-testid="workspace.dashboard_tab"]')
    dash_tab.focus()
    ui_page.keyboard.press("ArrowRight")
    assert ui_page.locator("#panelStudio").is_visible()
    ui_page.keyboard.press("ArrowRight")
    assert ui_page.locator("#panelCompare").is_visible()
    ui_page.keyboard.press("Home")
    assert ui_page.locator("#panelDashboard").is_visible()
    ui_page.keyboard.press("End")
    assert ui_page.locator("#panelCompare").is_visible()


def test_no_horizontal_overflow(ui_page: Any) -> None:
    for theme in ("dark", "light"):
        current_is_light = ui_page.locator("html").get_attribute("data-theme") == "light"
        if (theme == "light" and not current_is_light) or (theme == "dark" and current_is_light):
            ui_page.click('[data-testid="header.theme_toggle"]')
        for width in (360, 768, 1440, 1920):
            ui_page.set_viewport_size({"width": width, "height": 900})
            for tab in ("workspace.dashboard_tab", "workspace.studio_tab", "workspace.compare_tab"):
                ui_page.click(f'[data-testid="{tab}"]')
                overflow = ui_page.evaluate("() => document.documentElement.scrollWidth > document.documentElement.clientWidth")
                assert not overflow, f"Overflow on theme={theme}, width={width}, tab={tab}"


def test_footer_and_assumptions_dialog(ui_page: Any) -> None:
    footer_text = ui_page.locator('[data-testid="app.footer"]').inner_text()
    assert "TimeIsMoneySim v" in footer_text
    assert "2026" in footer_text or "2025" in footer_text
    ui_page.click('[data-testid="app.assumptions"]')
    assert ui_page.locator("#assumptionsDialog").is_visible()
    ui_page.keyboard.press("Escape")
    assert not ui_page.locator("#assumptionsDialog").is_visible()
    focused = ui_page.evaluate("() => document.activeElement?.getAttribute('data-testid')")
    assert focused == "app.assumptions"
    ui_page.click('[data-testid="app.assumptions"]')
    ui_page.click('[data-testid="app.assumptions_close"]')
    assert not ui_page.locator("#assumptionsDialog").is_visible()


def test_app_works_from_path_with_spaces_and_unicode(ui_page: Any, tmp_path: Path) -> None:
    target_dir = tmp_path / "Mes plans é 日本"
    target_dir.mkdir(parents=True, exist_ok=True)
    plan_file = target_dir / "plan 1.yaml"
    shutil.copy2("scenarios/template_coast_fire.yaml", plan_file)

    ui_page.click('[data-testid="workspace.studio_tab"]')
    ui_page.locator('[data-testid="studio.yaml_file_input"]').set_input_files(str(plan_file))
    ui_page.wait_for_function("() => (document.getElementById('statusBanner')?.textContent || '').includes('Imported')", timeout=10000)
    ui_page.click('[data-testid="studio.run_custom_btn"]')
    ui_page.wait_for_function("() => document.body.getAttribute('aria-busy') === null", timeout=15000)
    assert ui_page.locator("#kpiNetWorth").inner_text().strip() != "--"


def test_browser_tab_quit_button() -> None:
    server = GuiHttpServer(("127.0.0.1", 0), partial(GuiHandler, resolve_base_dir()), app_mode="browser-tab")
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    url = f"http://127.0.0.1:{server.server_address[1]}/"
    try:
        with sync_playwright() as pw:
            browser = launch_browser(pw)
            context = browser.new_context(viewport={"width": 1280, "height": 900}, color_scheme="dark")
            page = context.new_page()
            page.goto(url, wait_until="networkidle")
            quit_btn = page.locator('[data-testid="app.quit"]')
            quit_btn.wait_for(state="visible", timeout=10000)
            quit_btn.click()
            assert page.locator("#confirmDialog").is_visible()
            page.click('[data-testid="studio.confirm_ok"]')
            page.wait_for_function(
                "() => document.body.innerText.includes('TimeIsMoneySim has stopped.')",
                timeout=10000,
            )
            context.close()
            browser.close()
        thread.join(timeout=5)
        assert not thread.is_alive()
    finally:
        server.shutdown()
        server.server_close()


def test_real_dollars_toggle_currency_state_preset_backtest_and_library(ui_page: Any) -> None:
    # Toggle Today's dollars, verify axis label updates and preference persists
    ui_page.click('[data-testid="sim.real_dollars_toggle"]')
    ui_page.wait_for_function("() => document.body.getAttribute('aria-busy') === null", timeout=15000)
    svg_text = ui_page.locator("#chartSvgHost").inner_text()
    assert "Today's Dollars" in svg_text

    # Run historical backtest and verify success share rendered
    ui_page.fill('[data-testid="scenario.days_input"]', "365")
    ui_page.click('[data-testid="sim.backtest_btn"]')
    ui_page.wait_for_function("() => document.body.getAttribute('aria-busy') === null", timeout=30000)
    bt_text = ui_page.locator("#chartSvgHost").inner_text()
    assert "Succeeded" in bt_text and "NYU Stern" in bt_text

    # Configure State Tax Preset in Studio and verify footer shows state
    ui_page.click('[data-testid="workspace.studio_tab"]')
    ui_page.select_option('[data-testid="studio.state_tax_select"]', "CA")
    footer_text = ui_page.locator('[data-testid="app.footer"]').inner_text()
    assert "State: CA" in footer_text
    assert "Franchise Tax Board" in ui_page.locator('[data-testid="studio.state_source"]').inner_text()

    # Save, Duplicate, and Confirm-Delete scenario in Library
    ui_page.fill('[data-testid="studio.library_name_input"]', "UI Library Test")
    ui_page.click('[data-testid="studio.save_library_btn"]')
    ui_page.wait_for_selector('[data-testid="studio.library_dup_UI_Library_Test"]', timeout=10000)
    ui_page.click('[data-testid="studio.library_dup_UI_Library_Test"]')
    ui_page.wait_for_selector('[data-testid="studio.library_del_UI_Library_Test_copy"]', timeout=10000)
    ui_page.click('[data-testid="studio.library_del_UI_Library_Test_copy"]')
    assert ui_page.locator("#confirmDialog").is_visible()
    ui_page.click('[data-testid="studio.confirm_ok"]')
    ui_page.wait_for_function(
        "() => !document.querySelector('[data-testid=\"studio.library_del_UI_Library_Test_copy\"]')",
        timeout=10000,
    )

    # Display-only currency symbol setting
    ui_page.click('[data-testid="header.display_btn"]')
    ui_page.fill('[data-testid="display.symbol_input"]', "€")
    ui_page.click('[data-testid="display.save_btn"]')
    ui_page.wait_for_function("() => document.body.getAttribute('aria-busy') === null", timeout=15000)
    assert "€" in ui_page.locator("#kpiNetWorth").inner_text()

    # Reload page and confirm realDollars + currencySymbol persisted
    ui_page.reload(wait_until="networkidle")
    assert ui_page.locator('[data-testid="sim.real_dollars_toggle"]').is_checked()
    assert "€" in ui_page.locator("#kpiNetWorth").inner_text()
