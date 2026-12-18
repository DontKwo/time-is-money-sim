"""Unit tests for static Web/Android preset exporter."""

from __future__ import annotations

import json
from pathlib import Path
import tempfile

from scripts.export_web_presets import build_web_presets, export_static_site

REPO_ROOT = Path(__file__).resolve().parent.parent


def test_build_web_presets_excludes_fixtures() -> None:
    payload = build_web_presets(REPO_ROOT)
    names = {item["name"] for item in payload["scenarios"]}
    assert "template_coast_fire.yaml" in names
    assert "example_mvp.yaml" not in names
    assert "template_coast_fire.yaml" in payload["details"]
    assert len(payload["statePresets"]) >= 10


def test_export_static_site_writes_bundle() -> None:
    with tempfile.TemporaryDirectory() as temp_dir:
        out_dir = Path(temp_dir) / "site"
        presets_file = export_static_site(REPO_ROOT, out_dir)
        assert presets_file.is_file()
        assert (out_dir / "index.html").is_file()
        assert (out_dir / "offline_engine.js").is_file()
        loaded = json.loads(presets_file.read_text(encoding="utf-8"))
        assert len(loaded["scenarios"]) >= 7
