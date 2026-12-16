"""Loopback Host, Origin, Content-Type, and Content-Length enforcement tests."""

from __future__ import annotations

import http.client
import json
from urllib.parse import urlparse


def _send_http(gui_server: str, method: str, path: str, headers: dict[str, str], body: bytes = b"") -> tuple[int, dict[str, object]]:
    parsed = urlparse(gui_server)
    assert parsed.hostname and parsed.port
    conn = http.client.HTTPConnection(parsed.hostname, parsed.port, timeout=10)
    try:
        conn.request(method, path, body=body, headers=headers)
        resp = conn.getresponse()
        raw = resp.read().decode("utf-8")
        return resp.status, json.loads(raw)
    finally:
        conn.close()


def test_foreign_origin_rejected_get_and_post(gui_server: str) -> None:
    parsed = urlparse(gui_server)
    host_header = f"127.0.0.1:{parsed.port}"
    status_get, data_get = _send_http(gui_server, "GET", "/api/health", {"Host": host_header, "Origin": "https://example.com"})
    assert status_get == 403
    assert data_get["ok"] is False

    status_post, data_post = _send_http(
        gui_server,
        "POST",
        "/api/simulate",
        {"Host": host_header, "Origin": "https://example.com", "Content-Type": "application/json"},
        b'{"scenario":"example_mvp.yaml","days":5}',
    )
    assert status_post == 403
    assert data_post["ok"] is False


def test_null_origin_rejected(gui_server: str) -> None:
    parsed = urlparse(gui_server)
    status, data = _send_http(gui_server, "GET", "/api/health", {"Host": f"127.0.0.1:{parsed.port}", "Origin": "null"})
    assert status == 403
    assert data["ok"] is False


def test_host_header_enforcement(gui_server: str) -> None:
    parsed = urlparse(gui_server)
    bad_status, _ = _send_http(gui_server, "GET", "/api/health", {"Host": "evil.test"})
    assert bad_status == 403

    good_status, good_data = _send_http(gui_server, "GET", "/api/health", {"Host": f"localhost:{parsed.port}"})
    assert good_status == 200
    assert good_data["ok"] is True


def test_content_type_and_length_checks(gui_server: str) -> None:
    parsed = urlparse(gui_server)
    host_header = f"127.0.0.1:{parsed.port}"
    status_plain, _ = _send_http(
        gui_server,
        "POST",
        "/api/simulate",
        {"Host": host_header, "Content-Type": "text/plain"},
        b'{"scenario":"example_mvp.yaml","days":5}',
    )
    assert status_plain == 415

    status_big, _ = _send_http(
        gui_server,
        "POST",
        "/api/simulate",
        {"Host": host_header, "Content-Type": "application/json", "Content-Length": "2000000"},
        b"{}",
    )
    assert status_big == 413

    payload = json.dumps({"scenario": "example_mvp.yaml", "days": 5, "png": False}).encode("utf-8")
    status_no_ct, data_no_ct = _send_http(
        gui_server,
        "POST",
        "/api/simulate",
        {"Host": host_header, "Content-Length": str(len(payload))},
        payload,
    )
    assert status_no_ct == 200
    assert data_no_ct["ok"] is True
