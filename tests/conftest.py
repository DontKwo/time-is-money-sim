"""Shared pytest fixtures for loopback GUI server isolation and data directory safety."""

from __future__ import annotations

from functools import partial
import threading
from typing import Iterator

import pytest

from lifesim.gui import GuiHandler, GuiHttpServer, resolve_base_dir


@pytest.fixture(autouse=True)
def _isolated_data_dir(tmp_path_factory: pytest.TempPathFactory, monkeypatch: pytest.MonkeyPatch) -> None:
    """Direct user_data_dir() to a temporary directory for every test."""
    data_dir = tmp_path_factory.mktemp("tims_data")
    monkeypatch.setenv("TIMEISMONEYSIM_DATA_DIR", str(data_dir))


@pytest.fixture(scope="session")
def gui_server() -> Iterator[str]:
    """Serve the GUI in-process on a free loopback port."""
    server = GuiHttpServer(("127.0.0.1", 0), partial(GuiHandler, resolve_base_dir()))
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    yield f"http://127.0.0.1:{server.server_address[1]}/"
    server.shutdown()
    server.server_close()
