"""Playwright fixtures and TIMS_UI guard for browser UI tests."""

from __future__ import annotations

import os
from typing import Any, Iterator

import pytest
from playwright.sync_api import sync_playwright


def pytest_collection_modifyitems(items: list[pytest.Item]) -> None:
    """Skip tests in tests/ui unless TIMS_UI=1 is set."""
    if os.environ.get("TIMS_UI") == "1":
        return
    marker = pytest.mark.skip(reason="Set TIMS_UI=1 to run Playwright browser tests.")
    ui_dir = os.path.dirname(os.path.abspath(__file__))
    for item in items:
        if os.path.abspath(str(item.fspath)).startswith(ui_dir):
            item.add_marker(marker)


def launch_browser(pw: Any) -> Any:
    """Launch headless Chromium, falling back to Edge or Chrome channels."""
    last_err: Exception | None = None
    for channel in (None, "msedge", "chrome"):
        try:
            if channel is None:
                return pw.chromium.launch(headless=True)
            return pw.chromium.launch(channel=channel, headless=True)
        except Exception as exc:  # noqa: BLE001
            last_err = exc
    raise RuntimeError(f"No Chromium or Edge browser available: {last_err}")


@pytest.fixture
def ui_page(gui_server: str) -> Iterator[Any]:
    """Open a Playwright page bound to gui_server and assert zero console/page errors."""
    errors: list[str] = []
    with sync_playwright() as pw:
        browser = launch_browser(pw)
        context = browser.new_context(viewport={"width": 1440, "height": 900}, accept_downloads=True)
        page = context.new_page()
        page.on("pageerror", lambda exc: errors.append(f"pageerror: {exc}"))
        page.on("console", lambda msg: errors.append(f"console.{msg.type}: {msg.text}") if msg.type == "error" else None)
        page.goto(gui_server, wait_until="networkidle")
        page.wait_for_selector('#kpiNetWorth:not(:has-text("--"))', timeout=20000)
        yield page
        context.close()
        browser.close()
    assert not errors, f"Browser reported runtime errors: {errors}"
