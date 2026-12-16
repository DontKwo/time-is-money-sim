"""Tests for Monte Carlo progress reporting, persistent prefs, browser-tab quit, and crash logging."""

from __future__ import annotations

from functools import partial
import json
from pathlib import Path
import sys
import threading
import urllib.error
import urllib.request
from typing import Any

import lifesim.gui as gui_mod
from lifesim.config import load_scenario
from lifesim.montecarlo import run_monte_carlo


def _post_json(url: str, payload: dict[str, Any]) -> tuple[int, dict[str, Any]]:
    req = urllib.request.Request(
        url,
        data=json.dumps(payload).encode("utf-8"),
        headers={"Content-Type": "application/json"},
        method="POST",
    )
    try:
        with urllib.request.urlopen(req, timeout=15) as resp:
            return resp.status, json.loads(resp.read().decode("utf-8"))
    except urllib.error.HTTPError as err:
        return err.code, json.loads(err.read().decode("utf-8"))


def test_monte_carlo_progress_callback() -> None:
    scenario = load_scenario("scenarios/example_mvp.yaml", overrides=["days=10"])
    seen: list[tuple[int, int]] = []
    run_monte_carlo(scenario, num_runs=5, progress=lambda done, total: seen.append((done, total)))
    assert seen == [(idx, 5) for idx in range(1, 6)]


def test_unknown_progress_job_returns_zeros(gui_server: str) -> None:
    with urllib.request.urlopen(f"{gui_server}api/progress?job=does_not_exist", timeout=10) as resp:
        data = json.loads(resp.read().decode("utf-8"))
    assert data == {"ok": True, "done": 0, "total": 0}


def test_prefs_round_trip_filter_size_cap_and_concurrency(gui_server: str) -> None:
    status, saved = _post_json(
        f"{gui_server}api/prefs",
        {
            "theme": "light",
            "lastScenario": "template_coast_fire.yaml",
            "days": 180,
            "studio": {"start": "2026-01-01", "days": 90, "accounts": {}},
            "unexpectedKey": "dropped",
        },
    )
    assert status == 200 and saved["ok"] is True
    assert "unexpectedKey" not in saved["prefs"]

    with urllib.request.urlopen(f"{gui_server}api/prefs", timeout=10) as resp:
        loaded = json.loads(resp.read().decode("utf-8"))
    assert loaded["prefs"]["theme"] == "light"
    assert loaded["prefs"]["days"] == 180

    _, big = _post_json(f"{gui_server}api/prefs", {"studio": {"blob": "x" * 520_000}})
    assert big["ok"] is False
    assert big["error"] == "Preferences are too large to save."

    errors: list[Exception] = []

    def _worker(tag: int) -> None:
        try:
            _post_json(f"{gui_server}api/prefs", {"days": 100 + tag, "theme": "dark" if tag % 2 else "light"})
        except Exception as exc:  # noqa: BLE001
            errors.append(exc)

    threads = [threading.Thread(target=_worker, args=(idx,)) for idx in range(2)]
    for th in threads:
        th.start()
    for th in threads:
        th.join(timeout=5)
    assert not errors
    prefs_file = gui_mod.user_data_dir() / "prefs.json"
    assert isinstance(json.loads(prefs_file.read_text(encoding="utf-8")), dict)


def test_quit_forbidden_in_app_window_and_works_in_browser_tab(gui_server: str) -> None:
    status, res = _post_json(f"{gui_server}api/quit", {})
    assert status == 403
    assert res["ok"] is False

    server = gui_mod.GuiHttpServer(("127.0.0.1", 0), partial(gui_mod.GuiHandler, gui_mod.resolve_base_dir()), app_mode="browser-tab")
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    try:
        base_url = f"http://127.0.0.1:{server.server_address[1]}/"
        q_status, q_res = _post_json(f"{base_url}api/quit", {})
        assert q_status == 200 and q_res["ok"] is True
        thread.join(timeout=5.0)
        assert not thread.is_alive()
    finally:
        server.server_close()


def test_crash_hook_writes_log_when_stderr_is_none(monkeypatch: Any) -> None:
    monkeypatch.setattr(sys, "stderr", None)
    monkeypatch.setattr(sys, "excepthook", sys.excepthook)
    gui_mod._install_exception_hook()
    sys.excepthook(RuntimeError, RuntimeError("boom"), None)
    log_path = Path(gui_mod.user_data_dir()) / "logs" / "app.log"
    assert log_path.is_file()
    assert "boom" in log_path.read_text(encoding="utf-8")
