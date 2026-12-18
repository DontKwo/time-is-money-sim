"""WebView desktop host and local loopback HTTP server for TimeIsMoneySim."""

from __future__ import annotations

import argparse
import base64
import ctypes
from functools import partial
from http import HTTPStatus
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import importlib
import json
import logging
from logging.handlers import RotatingFileHandler
import math
import mimetypes
import multiprocessing
import os
from pathlib import Path, PurePosixPath
import re
import shutil
import struct
import subprocess
import sys
import tempfile
import threading
import time
import traceback
from typing import Any
from urllib.parse import parse_qs, urlparse
import urllib.request
import webbrowser
import zlib

from pydantic import ValidationError
import yaml

from lifesim import __version__
from lifesim.analysis import compute_summary, deflate_daily_records, monthly_rollup_df
from lifesim.backtest import HISTORICAL_DATA_SOURCE, run_historical_backtest
from lifesim.compare import compare_scenarios, run_sensitivity_analysis
from lifesim.config import ScenarioModel, load_scenario
from lifesim.db import export_ledger_to_sqlite
from lifesim.engine import SimulationCancelledError, run
from lifesim.montecarlo import HISTORICAL_CRISES, run_monte_carlo, simulate_historical_crisis
from lifesim.tax_tables import STATE_TAX_PRESETS, default_tax_year, get_state_preset, supported_years

MAX_SIM_DAYS = 36_500
MAX_BODY_BYTES = 1_048_576
MAX_PREFS_BYTES = 512_000
BROWSER_IDLE_TIMEOUT_SEC = 300.0
_LOOPBACK_HOSTS = frozenset({"127.0.0.1", "localhost", "::1"})
_JOB_ID_RE = re.compile(r"^[A-Za-z0-9_-]{1,64}$")
_LOCALE_RE = re.compile(r"^[A-Za-z0-9_-]{2,16}$")
_LIB_ID_RE = re.compile(r"^[A-Za-z0-9_-]{1,64}$")
_PROGRESS_LOCK = threading.Lock()
_PROGRESS: dict[str, tuple[int, int]] = {}
_CANCEL_LOCK = threading.Lock()
_CANCEL_EVENTS: dict[str, threading.Event] = {}
_PREFS_LOCK = threading.Lock()
_LIBRARY_LOCK = threading.Lock()
_PLOT_LOCK = threading.Lock()
_APP_LOGGER: logging.Logger | None = None
_SCENARIO_TITLES = {
    "example_401k_match.yaml": "401(k) Match",
    "example_credit_and_hysa.yaml": "Credit Card and Savings",
    "example_debt_payoff.yaml": "Debt Payoff",
    "example_fire_lifecycle.yaml": "FIRE Lifecycle",
    "template_coast_fire.yaml": "Coast FIRE",
    "template_house_downpayment_buy.yaml": "House: Save and Buy",
    "template_house_vs_invest_rent.yaml": "House vs. Rent and Invest",
    "template_new_grad_payoff.yaml": "New Grad Debt Payoff",
    "template_roth_conversion_ladder.yaml": "Roth Conversion Ladder",
}
_FIXTURE_SCENARIOS = frozenset({"example_mvp.yaml", "example_transfer.yaml"})


class RequestRejected(Exception):
    """Refused HTTP request paired with its status code."""

    def __init__(self, status: HTTPStatus, message: str) -> None:
        super().__init__(message)
        self.status = status


class GuiHttpServer(ThreadingHTTPServer):
    """Loopback server tracking launch mode and last request time."""

    def __init__(self, server_address: tuple[str, int], handler_cls: Any, app_mode: str = "app-window") -> None:
        self.app_mode = app_mode
        self.last_activity = time.monotonic()
        self._activity_lock = threading.Lock()
        super().__init__(server_address, handler_cls)

    def touch_activity(self) -> None:
        """Update the monotonic timestamp of the latest HTTP request."""
        with self._activity_lock:
            self.last_activity = time.monotonic()

    def idle_seconds(self) -> float:
        """Return elapsed seconds since the latest HTTP request."""
        with self._activity_lock:
            return time.monotonic() - self.last_activity


def parse_days(raw_days: Any) -> int | None:
    """Return a validated day count, or None when no value was sent."""
    if raw_days is None or raw_days == "":
        return None
    if isinstance(raw_days, bool) or not isinstance(raw_days, (int, float, str)):
        raise ValueError("Days must be a whole number.")
    try:
        number = float(raw_days)
    except ValueError:
        raise ValueError("Days must be a whole number.") from None
    if not math.isfinite(number) or number != int(number):
        raise ValueError("Days must be a whole number.")
    if number < 1 or number > MAX_SIM_DAYS:
        raise ValueError(f"Days must be between 1 and {MAX_SIM_DAYS:,}.")
    return int(number)


def _check_horizon(scenario: ScenarioModel) -> None:
    """Reject scenarios that run longer than MAX_SIM_DAYS."""
    horizon = scenario.days
    if horizon is None and scenario.end is not None:
        horizon = (scenario.end - scenario.start).days + 1
    if horizon is not None and horizon > MAX_SIM_DAYS:
        raise ValueError(f"Scenario length must be {MAX_SIM_DAYS:,} days or fewer.")


def friendly_error(exc: Exception) -> str:
    """Turn an exception into plain sentences for the status line."""
    if isinstance(exc, ValidationError):
        errors = exc.errors()
        parts: list[str] = []
        for err in errors[:5]:
            where = " > ".join(str(part) for part in err.get("loc", ()))
            message = str(err.get("msg", "")).removeprefix("Value error, ")
            parts.append(f"{where}: {message}" if where else message)
        if len(errors) > 5:
            parts.append(f"and {len(errors) - 5} more")
        return "Scenario problem: " + "; ".join(parts)
    if isinstance(exc, yaml.YAMLError):
        first_line = str(exc).splitlines()[0] if str(exc) else "invalid syntax"
        return "The YAML could not be read: " + first_line
    if isinstance(exc, json.JSONDecodeError):
        return f"Invalid JSON request: {exc.msg}."
    if isinstance(exc, (ValueError, FileNotFoundError)):
        msg = str(exc)
        if "cannot convert float NaN" in msg or "NaN" in msg:
            return "Scenario problem: numeric values must be finite numbers."
        return msg
    return f"Unexpected error ({type(exc).__name__}). Details are in the log file."


def user_data_dir() -> Path:
    """Return the per-user folder for preferences and logs."""
    override = os.environ.get("TIMEISMONEYSIM_DATA_DIR")
    if override:
        return Path(override)
    if sys.platform == "win32":
        local_base = os.environ.get("LOCALAPPDATA")
        base = Path(local_base) if local_base else Path.home() / "LocalSettings"
        return base / "TimeIsMoneySim"
    if sys.platform == "darwin":
        return Path.home() / "Library" / "Application Support" / "TimeIsMoneySim"
    return Path(os.environ.get("XDG_CONFIG_HOME") or Path.home() / ".config") / "TimeIsMoneySim"


def _prefs_path() -> Path:
    return user_data_dir() / "prefs.json"


def _load_prefs() -> dict[str, Any]:
    path = _prefs_path()
    with _PREFS_LOCK:
        if not path.is_file():
            return {}
        try:
            loaded = json.loads(path.read_text(encoding="utf-8"))
        except (OSError, json.JSONDecodeError):
            return {}
        return loaded if isinstance(loaded, dict) else {}


def _save_prefs(updates: dict[str, Any]) -> dict[str, Any]:
    cleaned: dict[str, Any] = _load_prefs()
    if "theme" in updates:
        theme = updates["theme"]
        if theme not in ("dark", "light"):
            raise ValueError("Theme must be dark or light.")
        cleaned["theme"] = theme
    if "lastScenario" in updates:
        last_scenario = updates["lastScenario"]
        if last_scenario is not None and (not isinstance(last_scenario, str) or len(last_scenario) > 200):
            raise ValueError("Scenario name is invalid.")
        cleaned["lastScenario"] = last_scenario
    if "days" in updates:
        cleaned["days"] = parse_days(updates["days"])
    if "studio" in updates:
        studio = updates["studio"]
        if studio is not None and not isinstance(studio, dict):
            raise ValueError("Studio state must be an object or null.")
        cleaned["studio"] = studio
    if "realDollars" in updates:
        cleaned["realDollars"] = bool(updates["realDollars"])
    if "currencySymbol" in updates:
        sym = str(updates["currencySymbol"] or "$").strip()
        if not sym or len(sym) > 4:
            raise ValueError("Currency symbol must be 1 to 4 characters.")
        cleaned["currencySymbol"] = sym
    if "numberLocale" in updates:
        loc = str(updates["numberLocale"] or "en-US").strip()
        if not _LOCALE_RE.match(loc):
            raise ValueError("Number locale format is invalid.")
        cleaned["numberLocale"] = loc

    encoded = json.dumps(cleaned, ensure_ascii=False, indent=2).encode("utf-8")
    if len(encoded) > MAX_PREFS_BYTES:
        raise ValueError("Preferences are too large to save.")

    target = _prefs_path()
    with _PREFS_LOCK:
        target.parent.mkdir(parents=True, exist_ok=True)
        with tempfile.NamedTemporaryFile(
            mode="wb", dir=target.parent, prefix=".prefs_", suffix=".tmp", delete=False
        ) as tmp_handle:
            tmp_handle.write(encoded)
            tmp_name = tmp_handle.name
        os.replace(tmp_name, target)
    return cleaned


def _get_app_logger() -> logging.Logger:
    """Return lazily initialized rotating file logger for unhandled errors."""
    global _APP_LOGGER
    log_dir = user_data_dir() / "logs"
    log_dir.mkdir(parents=True, exist_ok=True)
    log_path = log_dir / "app.log"
    if _APP_LOGGER is not None:
        for existing in list(_APP_LOGGER.handlers):
            if isinstance(existing, RotatingFileHandler) and Path(existing.baseFilename) == log_path:
                return _APP_LOGGER
            existing.close()
            _APP_LOGGER.removeHandler(existing)
    logger = logging.getLogger("timeismoneysim.gui")
    logger.setLevel(logging.ERROR)
    logger.propagate = False
    handler = RotatingFileHandler(log_path, maxBytes=512_000, backupCount=2, encoding="utf-8")
    handler.setFormatter(logging.Formatter("%(asctime)s %(levelname)s %(message)s"))
    logger.addHandler(handler)
    _APP_LOGGER = logger
    return logger


def _install_exception_hook() -> None:
    """Install top-level exception hook for desktop GUI error reporting."""

    def _log_unhandled(exc_type: type[BaseException], exc_value: BaseException, exc_tb: Any) -> None:
        logger = _get_app_logger()
        logger.error("Unhandled error", exc_info=(exc_type, exc_value, exc_tb))
        if sys.stderr is not None:
            sys.stderr.write(f"Unhandled TimeIsMoneySim GUI error ({exc_type.__name__}): {exc_value}\n")
        headless_flags = {"--self-test", "--headless-server", "--screenshot", "--version"}
        if getattr(sys, "frozen", False) and sys.platform == "win32" and not (headless_flags & set(sys.argv[1:])) and not os.environ.get("CI"):  # pragma: no cover
            log_path = user_data_dir() / "logs" / "app.log"
            ctypes.windll.user32.MessageBoxW(
                0,
                f"TimeIsMoneySim could not start.\n\nDetails: {log_path}",
                "TimeIsMoneySim",
                0x10,
            )

    sys.excepthook = _log_unhandled


def resolve_base_dir() -> Path:
    """Resolve PyInstaller bundle root, repository root, or wheel data folder."""
    if getattr(sys, "frozen", False) and hasattr(sys, "_MEIPASS"):
        return Path(getattr(sys, "_MEIPASS"))
    package_dir = Path(__file__).resolve().parent
    if (package_dir.parent / "scenarios").is_dir():
        return package_dir.parent
    return package_dir / "_data"


def resolve_static_dir(base_dir: Path) -> Path:
    """Return the gui_static folder for source, wheel, and frozen layouts."""
    bundled = base_dir / "lifesim" / "gui_static"
    return bundled if bundled.is_dir() else Path(__file__).resolve().parent / "gui_static"


def find_chromium_browser() -> str | None:
    """Locate Edge or Chrome binary for app-mode WebView window or headless screenshots."""
    if os.name == "nt":
        win_candidates = [
            os.path.join(os.environ.get("ProgramFiles(x86)", ""), "Microsoft", "Edge", "Application", "msedge.exe"),
            os.path.join(os.environ.get("ProgramFiles", ""), "Microsoft", "Edge", "Application", "msedge.exe"),
            os.path.join(os.environ.get("ProgramFiles", ""), "Google", "Chrome", "Application", "chrome.exe"),
            os.path.join(os.environ.get("LOCALAPPDATA", ""), "Google", "Chrome", "Application", "chrome.exe"),
        ]
        for candidate in win_candidates:
            if candidate and Path(candidate).is_file():
                return candidate

    posix_candidates = [
        "google-chrome",
        "chromium",
        "chromium-browser",
        "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
        "msedge",
        "microsoft-edge",
        "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
    ]
    for candidate in posix_candidates:
        if os.path.sep in candidate:
            if Path(candidate).is_file():
                return candidate
        else:
            found = shutil.which(candidate)
            if found:
                return found
    return None


def encode_png_data_url(image_path: Path) -> str:
    """Read PNG output and encode it as a base64 data URI."""
    if not image_path.is_file():
        return ""
    encoded = base64.b64encode(image_path.read_bytes()).decode("ascii")
    return f"data:image/png;base64,{encoded}"


def _safe_float(raw_value: Any) -> float:
    """Convert numeric value to finite rounded float for JSON chart payloads."""
    if raw_value is None:
        return 0.0
    try:
        numeric = float(raw_value)
    except (TypeError, ValueError):
        return 0.0
    if not math.isfinite(numeric):
        return 0.0
    return round(numeric, 2)


def _downsample_indices(total: int, max_points: int = 300) -> list[int]:
    """Return up to max_points ascending indices always including the final index."""
    if total <= 0:
        return []
    if total <= max_points:
        return list(range(total))
    raw = [int(round(step * (total - 1) / (max_points - 1))) for step in range(max_points)]
    deduped = sorted(set(raw))
    if deduped[-1] != total - 1:
        deduped[-1] = total - 1
    return deduped


def _format_scenario_label(filename: str) -> str:
    """Strip bundled prefix and format scenario stem for UI display."""
    stem = Path(filename).stem
    for prefix in ("example_", "template_"):
        if stem.startswith(prefix):
            stem = stem[len(prefix):]
            break
    return stem.replace("_", " ").title()


def list_available_scenarios(base_dir: Path) -> list[dict[str, object]]:
    """List bundled YAML scenario templates with day horizons."""
    scenarios_dir = base_dir / "scenarios"
    items: list[dict[str, object]] = []
    if not scenarios_dir.is_dir():
        return items
    for yaml_path in sorted(scenarios_dir.glob("*.yaml")):
        label = _format_scenario_label(yaml_path.name)
        days_val = 365
        try:
            loaded = load_scenario(str(yaml_path))
            days_val = loaded.days or 365
        except Exception:
            days_val = 365
        items.append({
            "name": yaml_path.name,
            "label": label,
            "title": _SCENARIO_TITLES.get(yaml_path.name, label),
            "group": "Templates" if yaml_path.name.startswith("template_") else "Examples",
            "fixture": yaml_path.name in _FIXTURE_SCENARIOS,
            "days": days_val,
        })
    return items


def _resolve_bundled_scenario(base_dir: Path, raw_name: str) -> tuple[str, Path | None]:
    """Return normalized scenario basename and matching bundled file if present."""
    safe_name = PurePosixPath(raw_name.replace("\\", "/")).name
    scenarios_dir = base_dir / "scenarios"
    if not scenarios_dir.is_dir():
        return safe_name, None
    allowed = {p.name: p for p in scenarios_dir.iterdir() if p.is_file()}
    return safe_name, allowed.get(safe_name)


def _resolve_static_asset(static_dir: Path, rel_path: str) -> Path | None:
    """Resolve an allowed relative static file path via allow-list lookup."""
    static_root = static_dir.resolve()
    if not static_root.is_dir():
        return None
    allowed = {p.relative_to(static_root).as_posix(): p for p in static_root.rglob("*") if p.is_file()}
    return allowed.get(rel_path)


def _resolve_scenario_model(base_dir: Path, payload: dict[str, Any]) -> tuple[ScenarioModel, str]:
    """Load and validate a ScenarioModel from bundled filename, YAML text, or Studio dict."""
    days_override = parse_days(payload.get("days"))

    yaml_text = payload.get("yamlText")
    if isinstance(yaml_text, str) and yaml_text.strip():
        raw_data = yaml.safe_load(yaml_text)
        if not isinstance(raw_data, dict):
            raise ValueError("Uploaded YAML must define a mapping at the root level.")
        if days_override is not None:
            raw_data["days"] = days_override
            raw_data.pop("end", None)
        model = ScenarioModel.model_validate(raw_data)
        _check_horizon(model)
        return model, "Custom YAML Scenario"

    custom_cfg = payload.get("config")
    if isinstance(custom_cfg, dict):
        copied_cfg = dict(custom_cfg)
        if days_override is not None:
            copied_cfg["days"] = days_override
            copied_cfg.pop("end", None)
        model = ScenarioModel.model_validate(copied_cfg)
        _check_horizon(model)
        return model, str(payload.get("label") or "Custom Studio Scenario")

    safe_name, scenario_path = _resolve_bundled_scenario(base_dir, str(payload.get("scenario", "example_mvp.yaml")))
    if scenario_path is None:
        raise FileNotFoundError(f"Scenario file not found: {safe_name}")
    overrides = [f"days={days_override}"] if days_override is not None else None
    model = load_scenario(str(scenario_path), overrides=overrides)
    _check_horizon(model)
    return model, safe_name


def _scenario_to_json_yaml(scenario: ScenarioModel) -> tuple[dict[str, Any], str]:
    """Serialize validated ScenarioModel into clean JSON dict and YAML text."""
    clean_dict = scenario.model_dump(mode="json", by_alias=True, exclude_none=True)
    clean_dict.pop("end", None)
    clean_yaml = yaml.safe_dump(clean_dict, sort_keys=False)
    return clean_dict, clean_yaml


def load_scenario_detail_payload(base_dir: Path, scenario_name: str) -> dict[str, Any]:
    """Load bundled scenario fields and normalized YAML for Visual Scenario Studio."""
    safe_name, scenario_path = _resolve_bundled_scenario(base_dir, scenario_name)
    if scenario_path is None:
        return {"ok": False, "error": f"Scenario file not found: {safe_name}"}
    scenario = load_scenario(str(scenario_path))
    clean_dict, clean_yaml = _scenario_to_json_yaml(scenario)
    return {"ok": True, "name": safe_name, "config": clean_dict, "yamlText": clean_yaml}


def validate_scenario_payload(base_dir: Path, payload: dict[str, Any]) -> dict[str, Any]:
    """Validate and normalize Visual Scenario Studio or uploaded YAML payload."""
    try:
        scenario, label = _resolve_scenario_model(base_dir, payload)
        clean_dict, clean_yaml = _scenario_to_json_yaml(scenario)
        return {"ok": True, "label": label, "config": clean_dict, "yamlText": clean_yaml}
    except (ValueError, KeyError, FileNotFoundError, yaml.YAMLError) as exc:
        return {"ok": False, "error": friendly_error(exc)}


def _png_chunk(tag: bytes, data: bytes) -> bytes:
    crc = zlib.crc32(tag + data) & 0xFFFFFFFF
    return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", crc)


def _draw_segment(buf: bytearray, width: int, height: int, x0: int, y0: int, x1: int, y1: int, rgb: tuple[int, int, int]) -> None:
    dx = abs(x1 - x0)
    dy = abs(y1 - y0)
    sx = 1 if x0 < x1 else -1
    sy = 1 if y0 < y1 else -1
    err = dx - dy
    red_c, green_c, blue_c = rgb
    while True:
        for oy in (-1, 0, 1):
            py = y0 + oy
            if 0 <= py < height:
                for ox in (0, 1):
                    px = x0 + ox
                    if 0 <= px < width:
                        idx = (py * width + px) * 3
                        buf[idx] = red_c
                        buf[idx + 1] = green_c
                        buf[idx + 2] = blue_c
        if x0 == x1 and y0 == y1:
            break
        e2 = 2 * err
        if e2 > -dy:
            err -= dy
            x0 += sx
        if e2 < dx:
            err += dx
            y0 += sy


def _encode_chart_png(series_list: list[tuple[list[float], tuple[int, int, int]]], width: int = 960, height: int = 540) -> str:
    """Encode multi-series line chart as a crisp HiDPI PNG data URL using stdlib zlib."""
    bg = bytes((18, 22, 28))
    buf = bytearray(bg * (width * height))
    pad_x, pad_y = 36, 28
    plot_w = max(1, width - 2 * pad_x)
    plot_h = max(1, height - 2 * pad_y)
    # Horizontal & vertical gridlines plus plot frame
    grid_rgb = b"\x26\x2d\x38"
    for frac in (0.2, 0.4, 0.6, 0.8):
        gy = pad_y + int(plot_h * frac)
        row_start = (gy * width + pad_x) * 3
        buf[row_start : row_start + plot_w * 3] = grid_rgb * plot_w
        gx = pad_x + int(plot_w * frac)
        for py in range(pad_y, pad_y + plot_h):
            off = (py * width + gx) * 3
            buf[off : off + 3] = grid_rgb

    all_vals = [float(sample_y) for ys, _ in series_list for sample_y in ys if math.isfinite(float(sample_y))]
    if all_vals:
        lo = min(all_vals)
        hi = max(all_vals)
        span = (hi - lo) if hi > lo else 1.0
        for ys, rgb in series_list:
            if len(ys) < 2:
                continue
            step = max(1, len(ys) // 320)
            pts = [float(ys[pt_idx]) for pt_idx in range(0, len(ys), step)]
            if len(ys) - 1 not in range(0, len(ys), step):
                pts.append(float(ys[-1]))
            coords = [
                (
                    pad_x + int((pt_idx / max(1, len(pts) - 1)) * (plot_w - 1)),
                    pad_y + int((1.0 - (pt_val - lo) / span) * (plot_h - 1)),
                )
                for pt_idx, pt_val in enumerate(pts)
            ]
            for seg_idx in range(len(coords) - 1):
                _draw_segment(buf, width, height, coords[seg_idx][0], coords[seg_idx][1], coords[seg_idx + 1][0], coords[seg_idx + 1][1], rgb)

    stride = width * 3
    row_sep = b"\x00"
    raw_rows = row_sep.join(memoryview(buf)[row_y * stride : (row_y + 1) * stride] for row_y in range(height))
    raw_bytes = row_sep + raw_rows

    ihdr = struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0)
    png_bytes = (
        b"\x89PNG\r\n\x1a\n"
        + _png_chunk(b"IHDR", ihdr)
        + _png_chunk(b"IDAT", zlib.compress(raw_bytes, 1))
        + _png_chunk(b"IEND", b"")
    )
    return "data:image/png;base64," + base64.b64encode(png_bytes).decode("ascii")


def _render_simulation_pngs(ledger: Any) -> dict[str, str]:
    recs = ledger.daily_records
    nw = [float(r.get("total_net_worth", 0.0)) for r in recs]
    liq = [float(r.get("liquid_net_worth", 0.0)) for r in recs]
    bal_series: list[tuple[list[float], tuple[int, int, int]]] = [(nw, (56, 189, 248)), (liq, (52, 211, 153))]
    nw_png = _encode_chart_png([(nw, (96, 165, 250))])
    bal_png = _encode_chart_png(bal_series)
    return {"balances": bal_png, "networth": nw_png, "cashflow": bal_png}


def _library_dir() -> Path:
    return user_data_dir() / "scenarios"


def _sanitize_library_id(raw_name: str) -> tuple[str, str]:
    """Return validated filesystem id and human title for a user library scenario."""
    stripped = str(raw_name or "").strip()
    if stripped.lower().endswith((".yaml", ".yml")):
        stripped = stripped.rsplit(".", 1)[0]
    if not stripped or len(stripped) > 80:
        raise ValueError("Scenario name must be between 1 and 80 characters.")
    if any(sep in stripped for sep in ("/", "\\", "\x00")) or ".." in stripped:
        raise ValueError("Scenario name contains forbidden path characters.")
    safe_id = re.sub(r"[^A-Za-z0-9_-]+", "_", stripped).strip("_")
    if not safe_id or not _LIB_ID_RE.match(safe_id):
        raise ValueError("Scenario name must include letters or numbers.")
    return safe_id, stripped


def list_library_scenarios() -> list[dict[str, Any]]:
    """List saved user scenarios stored in the per-user data directory."""
    lib_dir = _library_dir()
    if not lib_dir.is_dir():
        return []
    items: list[dict[str, Any]] = []
    with _LIBRARY_LOCK:
        paths = sorted(lib_dir.glob("*.yaml"), key=lambda p: p.stat().st_mtime, reverse=True)
        for path in paths:
            try:
                model = load_scenario(str(path))
                clean_dict, clean_yaml = _scenario_to_json_yaml(model)
                items.append({
                    "id": path.stem,
                    "name": path.stem.replace("_", " "),
                    "days": model.days or 365,
                    "config": clean_dict,
                    "yamlText": clean_yaml,
                })
            except Exception:
                continue
    return items


def _library_target_path(lib_dir: Path, safe_id: str) -> Path:
    """Resolve a safe library scenario file strictly inside lib_dir."""
    if not _LIB_ID_RE.match(safe_id):
        raise ValueError("Invalid saved scenario identifier.")
    base_str = os.path.abspath(str(lib_dir))
    candidate_str = os.path.normpath(os.path.join(base_str, f"{safe_id}.yaml"))
    if not candidate_str.startswith(base_str + os.sep):
        raise ValueError("Saved scenario path must stay inside library directory.")
    return Path(candidate_str)


def _lookup_existing_library_file(lib_dir: Path, item_id: str) -> Path:
    """Return an existing library YAML Path via allow-list directory scan."""
    if not lib_dir.is_dir():
        raise FileNotFoundError(f"Saved scenario not found: {item_id}")
    allowed = {path.stem: path for path in lib_dir.glob("*.yaml") if path.is_file()}
    found = allowed.get(item_id)
    if found is None:
        raise FileNotFoundError(f"Saved scenario not found: {item_id}")
    return found


def save_library_scenario(base_dir: Path, payload: dict[str, Any]) -> dict[str, Any]:
    """Validate and save a Studio or YAML scenario inside the user scenarios folder."""
    raw_name = str(payload.get("name") or "").strip()
    safe_id, display_name = _sanitize_library_id(raw_name)
    scenario, _ = _resolve_scenario_model(base_dir, payload)
    clean_dict, clean_yaml = _scenario_to_json_yaml(scenario)
    lib_dir = _library_dir()
    with _LIBRARY_LOCK:
        lib_dir.mkdir(parents=True, exist_ok=True)
        target = _library_target_path(lib_dir, safe_id)
        target.write_text(clean_yaml, encoding="utf-8")
    return {
        "ok": True,
        "item": {"id": safe_id, "name": display_name, "days": scenario.days or 365, "config": clean_dict, "yamlText": clean_yaml},
        "scenarios": list_library_scenarios(),
    }


def duplicate_library_scenario(payload: dict[str, Any]) -> dict[str, Any]:
    """Duplicate an existing saved scenario inside the user scenarios folder."""
    src_id = str(payload.get("id") or "").strip()
    if not _LIB_ID_RE.match(src_id):
        raise ValueError("Invalid saved scenario identifier.")
    lib_dir = _library_dir()
    with _LIBRARY_LOCK:
        src_path = _lookup_existing_library_file(lib_dir, src_id)
        raw_text = src_path.read_text(encoding="utf-8")
        existing_stems = {path.stem for path in lib_dir.glob("*.yaml") if path.is_file()}
        copy_num = 1
        candidate_id = f"{src_id}_copy"
        while candidate_id in existing_stems:
            copy_num += 1
            candidate_id = f"{src_id}_copy_{copy_num}"
        dst_path = _library_target_path(lib_dir, candidate_id)
        dst_path.write_text(raw_text, encoding="utf-8")
    return {"ok": True, "id": candidate_id, "scenarios": list_library_scenarios()}


def delete_library_scenario(payload: dict[str, Any]) -> dict[str, Any]:
    """Delete a saved scenario from the user scenarios folder."""
    item_id = str(payload.get("id") or "").strip()
    if not _LIB_ID_RE.match(item_id):
        raise ValueError("Invalid saved scenario identifier.")
    lib_dir = _library_dir()
    with _LIBRARY_LOCK:
        target = _lookup_existing_library_file(lib_dir, item_id)
        target.unlink()
    return {"ok": True, "scenarios": list_library_scenarios()}


def _register_cancel_event(raw_job_id: Any) -> tuple[str, threading.Event | None]:
    raw_job = str(raw_job_id or "")
    job_id = raw_job if _JOB_ID_RE.match(raw_job) else ""
    if not job_id:
        return "", None
    ev = threading.Event()
    with _CANCEL_LOCK:
        _CANCEL_EVENTS[job_id] = ev
    return job_id, ev


def _release_cancel_event(job_id: str) -> None:
    if not job_id:
        return
    with _CANCEL_LOCK:
        _CANCEL_EVENTS.pop(job_id, None)


def cancel_active_job(job_id: str) -> bool:
    """Signal a running simulation, Monte Carlo, or backtest job to cancel."""
    if not _JOB_ID_RE.match(job_id):
        return False
    with _CANCEL_LOCK:
        ev = _CANCEL_EVENTS.get(job_id)
        if ev is not None:
            ev.set()
            return True
    return False


def _deflate_ledger_real(scenario: ScenarioModel, ledger: Any) -> None:
    """Convert daily snapshots and transaction rows into start-date real purchasing power."""
    ledger.daily_records = deflate_daily_records(ledger.daily_records, ledger.inflation_indices)
    for record in ledger.records:
        factor = ledger.inflation_indices.get(record["date"], 1.0)
        if factor != 0.0:
            record["amount"] = round(float(record["amount"]) / factor, 2)
            record["balance"] = round(float(record["balance"]) / factor, 2)
    ledger.metrics = compute_summary(scenario, ledger)


def _tax_metadata(scenario: ScenarioModel) -> dict[str, Any]:
    tax_year = scenario.taxes.tax_year if scenario.taxes else default_tax_year(scenario.start.year)
    tax_state = scenario.taxes.state if (scenario.taxes and scenario.taxes.state) else None
    tax_state_source = get_state_preset(tax_state).source if tax_state else None
    return {"taxYear": tax_year, "taxState": tax_state, "taxStateSource": tax_state_source}


def _build_simulation_result(
    scenario: ScenarioModel,
    label: str,
    want_png: bool = True,
    real_dollars: bool = False,
    cancel_event: threading.Event | None = None,
) -> dict[str, Any]:
    """Execute deterministic daily simulation and return chart data and ledger rows."""
    ledger = run(scenario, cancel_event=cancel_event)
    if real_dollars:
        _deflate_ledger_real(scenario, ledger)
    nw_metrics = ledger.metrics.get("net_worth", {})
    debt_metrics = ledger.metrics.get("debt", {})
    achieved_count = sum(1 for item in ledger.goal_results if item.get("achieved"))
    total_goals = len(ledger.goal_results)
    charts = _render_simulation_pngs(ledger) if want_png else {}

    ledger_df = ledger.to_df()
    csv_text = ledger_df.to_csv(index=False) if not ledger_df.empty else "date,flow,amount,account,balance\n"
    rows: list[dict[str, object]] = []
    highlights: list[dict[str, object]] = []
    if not ledger_df.empty:
        for idx, rec in enumerate(ledger_df.to_dict(orient="records")):
            row_item: dict[str, object] = {
                "date": str(rec.get("date", "")),
                "flow": str(rec.get("flow", "")),
                "account": str(rec.get("account", "")),
                "amount": float(rec.get("amount", 0.0)),
                "balance": float(rec.get("balance", 0.0)),
            }
            if idx < 60:
                rows.append(row_item)
            if len(highlights) < 60 and not str(row_item["flow"]).endswith("Investment Growth"):
                highlights.append(row_item)
            if len(rows) >= 60 and len(highlights) >= 60:
                break

    daily_df = ledger.daily_df()
    ending_debt = float(daily_df["total_debt"].iloc[-1]) if (not daily_df.empty and "total_debt" in daily_df.columns) else 0.0
    summary_cols = {"date", "total_net_worth", "liquid_net_worth", "vested_net_worth", "total_assets", "total_debt"}
    if not daily_df.empty:
        sampled_idxs = _downsample_indices(len(daily_df), 300)
        sampled_daily = daily_df.iloc[sampled_idxs]
        sampled_dates = [str(date_entry) for date_entry in sampled_daily["date"].tolist()]
        account_cols = [str(col) for col in daily_df.columns if str(col) not in summary_cols]
        balance_series: list[dict[str, object]] = []
        for col in account_cols:
            col_values = [_safe_float(cell_val) for cell_val in sampled_daily[col].tolist()]
            balance_series.append({"name": col, "values": col_values})
        balances_data = {"dates": sampled_dates, "series": balance_series, "realDollars": real_dollars}
        networth_data = {
            "dates": sampled_dates,
            "total_net_worth": [_safe_float(cell_val) for cell_val in sampled_daily["total_net_worth"].tolist()],
            "liquid_net_worth": [_safe_float(cell_val) for cell_val in sampled_daily["liquid_net_worth"].tolist()],
            "total_assets": [_safe_float(cell_val) for cell_val in sampled_daily["total_assets"].tolist()],
            "total_debt": [_safe_float(cell_val) for cell_val in sampled_daily["total_debt"].tolist()],
            "realDollars": real_dollars,
        }
    else:
        balances_data = {"dates": [], "series": [], "realDollars": real_dollars}
        networth_data = {
            "dates": [],
            "total_net_worth": [],
            "liquid_net_worth": [],
            "total_assets": [],
            "total_debt": [],
            "realDollars": real_dollars,
        }

    cashflow_df = monthly_rollup_df(ledger)
    if not cashflow_df.empty:
        cf_idxs = _downsample_indices(len(cashflow_df), 120)
        sampled_cf = cashflow_df.iloc[cf_idxs]
        cashflow_data = {
            "months": [str(month_entry) for month_entry in sampled_cf["month"].tolist()],
            "income": [_safe_float(cell_val) for cell_val in sampled_cf["income"].tolist()],
            "expenses": [_safe_float(cell_val) for cell_val in sampled_cf["expenses"].tolist()],
            "net_cashflow": [_safe_float(cell_val) for cell_val in sampled_cf["net_cashflow"].tolist()],
            "realDollars": real_dollars,
        }
    else:
        cashflow_data = {"months": [], "income": [], "expenses": [], "net_cashflow": [], "realDollars": real_dollars}

    clean_dict, clean_yaml = _scenario_to_json_yaml(scenario)
    tax_meta = _tax_metadata(scenario)
    return {
        "ok": True,
        "message": f"Simulated {label} across {scenario.days} days.",
        "defaultChart": "balances",
        "realDollars": real_dollars,
        "kpis": {
            "endingNetWorth": float(nw_metrics.get("ending", 0.0)),
            "liquidNetWorth": float(nw_metrics.get("ending_liquid", 0.0)),
            "totalDebt": float(debt_metrics.get("ending", ending_debt)),
            "goalsMet": f"{achieved_count} / {total_goals}",
        },
        "charts": charts,
        "chartData": {
            "balances": balances_data,
            "networth": networth_data,
            "cashflow": cashflow_data,
        },
        "ledger": rows,
        "ledgerHighlights": highlights,
        **tax_meta,
        "csv": csv_text,
        "config": clean_dict,
        "yamlText": clean_yaml,
    }


def execute_simulation_payload(
    base_dir: Path,
    scenario_name: str,
    days_override: int | None,
    payload: dict[str, Any] | None = None,
    want_png: bool = True,
) -> dict[str, Any]:
    """Run deterministic daily simulation from bundled file, YAML, or Studio config."""
    effective = dict(payload or {})
    job_id, cancel_ev = _register_cancel_event(effective.get("jobId"))
    try:
        effective.setdefault("scenario", scenario_name)
        if days_override is not None:
            effective["days"] = days_override
        real_dollars = bool(effective.get("realDollars"))
        scenario, label = _resolve_scenario_model(base_dir, effective)
        return _build_simulation_result(
            scenario,
            label,
            want_png=want_png,
            real_dollars=real_dollars,
            cancel_event=cancel_ev,
        )
    except SimulationCancelledError:
        return {"ok": False, "cancelled": True, "error": "Simulation cancelled."}
    except (ValueError, KeyError, FileNotFoundError, yaml.YAMLError) as exc:
        return {"ok": False, "error": friendly_error(exc)}
    finally:
        _release_cancel_event(job_id)


def _render_monte_carlo_png(mc_result: Any) -> str:
    pct = mc_result.net_worth_percentiles
    series: list[tuple[list[float], tuple[int, int, int]]] = [
        (list(pct["p90"]), (52, 211, 153)),
        (list(pct["p50"]), (56, 189, 248)),
        (list(pct["p10"]), (248, 113, 113)),
    ]
    return _encode_chart_png(series)


def execute_monte_carlo_payload(
    base_dir: Path,
    scenario_name: str,
    days_override: int | None,
    payload: dict[str, Any] | None = None,
    want_png: bool = True,
) -> dict[str, Any]:
    """Execute 100 Monte Carlo runs and return percentile fan chart payload."""
    effective = dict(payload or {})
    job_id, cancel_ev = _register_cancel_event(effective.get("jobId"))
    try:
        effective.setdefault("scenario", scenario_name)
        if days_override is not None:
            effective["days"] = days_override
        scenario, label = _resolve_scenario_model(base_dir, effective)
    except (ValueError, KeyError, FileNotFoundError, yaml.YAMLError) as exc:
        _release_cancel_event(job_id)
        return {"ok": False, "error": friendly_error(exc)}

    real_dollars = bool(effective.get("realDollars"))
    requested_runs = int(effective.get("numRuns") or 100)
    num_runs = max(1, min(1000, requested_runs))

    def _on_progress(done: int, total: int) -> None:
        with _PROGRESS_LOCK:
            _PROGRESS[job_id] = (done, total)

    try:
        if job_id:
            with _PROGRESS_LOCK:
                _PROGRESS[job_id] = (0, num_runs)
        mc_result = run_monte_carlo(
            scenario,
            num_runs=num_runs,
            progress=_on_progress if job_id else None,
            cancel_event=cancel_ev,
            real_dollars=real_dollars,
        )
    except SimulationCancelledError:
        return {"ok": False, "cancelled": True, "error": "Monte Carlo simulation cancelled."}
    finally:
        _release_cancel_event(job_id)
        if job_id:
            with _PROGRESS_LOCK:
                _PROGRESS.pop(job_id, None)

    charts = {"analytics": _render_monte_carlo_png(mc_result)} if want_png else {}
    mc_idxs = _downsample_indices(len(mc_result.dates), 300)
    pct = mc_result.net_worth_percentiles
    mc_chart_data = {
        "kind": "montecarlo",
        "realDollars": real_dollars,
        "dates": [str(mc_result.dates[idx]) for idx in mc_idxs],
        "p10": [_safe_float(pct["p10"][idx]) for idx in mc_idxs],
        "p25": [_safe_float(pct["p25"][idx]) for idx in mc_idxs],
        "p50": [_safe_float(pct["p50"][idx]) for idx in mc_idxs],
        "p75": [_safe_float(pct["p75"][idx]) for idx in mc_idxs],
        "p90": [_safe_float(pct["p90"][idx]) for idx in mc_idxs],
        "probOverdrawn": float(mc_result.prob_ever_overdrawn),
        "probNegativeEnding": float(mc_result.prob_negative_ending_net_worth),
        "numRuns": int(mc_result.num_runs),
    }
    return {
        "ok": True,
        "message": f"Completed {mc_result.num_runs} Monte Carlo trials for {label}.",
        "defaultChart": "analytics",
        "realDollars": real_dollars,
        **_tax_metadata(scenario),
        "charts": charts,
        "chartData": {"analytics": mc_chart_data},
    }


def _render_tornado_png(sens_result: Any) -> str:
    recs = sens_result.table.to_dict(orient="records") if hasattr(sens_result, "table") else []
    highs = [float(r.get("high_ending_nw", 0.0)) for r in recs]
    lows = [float(r.get("low_ending_nw", 0.0)) for r in recs]
    return _encode_chart_png([(highs, (52, 211, 153)), (lows, (248, 113, 113))])


def execute_sensitivity_payload(
    base_dir: Path,
    scenario_name: str,
    days_override: int | None,
    payload: dict[str, Any] | None = None,
    want_png: bool = True,
) -> dict[str, Any]:
    """Execute parameter sensitivity sweep and return tornado chart payload."""
    try:
        effective = dict(payload or {})
        effective.setdefault("scenario", scenario_name)
        if days_override is not None:
            effective["days"] = days_override
        scenario, label = _resolve_scenario_model(base_dir, effective)
    except (ValueError, KeyError, FileNotFoundError, yaml.YAMLError) as exc:
        return {"ok": False, "error": friendly_error(exc)}

    sens_result = run_sensitivity_analysis(scenario)
    if sens_result.table.empty:
        return {
            "ok": True,
            "message": f"No sweepable levers configured in {label} for tornado sensitivity.",
            "defaultChart": "balances",
        }
    charts = {"analytics": _render_tornado_png(sens_result)} if want_png else {}
    bars: list[dict[str, object]] = []
    for rec in sens_result.table.to_dict(orient="records"):
        bars.append({
            "lever": str(rec.get("lever", "")),
            "category": str(rec.get("category", "")),
            "low": _safe_float(rec.get("low_ending_nw", 0.0)),
            "high": _safe_float(rec.get("high_ending_nw", 0.0)),
            "spread": _safe_float(rec.get("spread", 0.0)),
        })
    return {
        "ok": True,
        "message": f"Completed sensitivity sweep for {label}.",
        "defaultChart": "analytics",
        **_tax_metadata(scenario),
        "charts": charts,
        "chartData": {
            "analytics": {
                "kind": "tornado",
                "baseline": _safe_float(sens_result.baseline_ending_nw),
                "bars": bars,
            }
        },
    }


def _render_backtest_png(bt_result: Any) -> str:
    vals = [float(c.ending_net_worth) for c in getattr(bt_result, "cohorts", [])]
    return _encode_chart_png([(vals, (52, 211, 153))])


def execute_backtest_payload(
    base_dir: Path,
    scenario_name: str,
    days_override: int | None,
    payload: dict[str, Any] | None = None,
    want_png: bool = False,
) -> dict[str, Any]:
    """Run historical market return backtest across all valid starting years."""
    effective = dict(payload or {})
    job_id, cancel_ev = _register_cancel_event(effective.get("jobId"))
    try:
        effective.setdefault("scenario", scenario_name)
        if days_override is not None:
            effective["days"] = days_override
        scenario, label = _resolve_scenario_model(base_dir, effective)
        stock_weight = float(effective.get("stockWeight", 1.0))

        def _on_progress(done: int, total: int) -> None:
            if job_id:
                with _PROGRESS_LOCK:
                    _PROGRESS[job_id] = (done, total)

        bt = run_historical_backtest(
            scenario,
            stock_weight=stock_weight,
            progress=_on_progress if job_id else None,
            cancel_event=cancel_ev,
        )
        charts = {"analytics": _render_backtest_png(bt)} if want_png else {}
        return {
            "ok": True,
            "message": (
                f"Historical backtest ({bt.horizon_years}y, {label}): "
                f"{bt.successful_cohorts}/{bt.total_cohorts} starting years succeeded ({bt.success_rate * 100:.1f}%)."
            ),
            "defaultChart": "analytics",
            **_tax_metadata(scenario),
            "charts": charts,
            "chartData": {
                "analytics": {
                    "kind": "backtest",
                    "stockWeight": bt.stock_weight,
                    "horizonYears": bt.horizon_years,
                    "totalCohorts": bt.total_cohorts,
                    "successfulCohorts": bt.successful_cohorts,
                    "successRate": bt.success_rate,
                    "dataSource": bt.data_source,
                    "p10EndingNw": bt.p10_ending_nw,
                    "medianEndingNw": bt.median_ending_nw,
                    "p90EndingNw": bt.p90_ending_nw,
                    "worstYear": bt.worst_year,
                    "worstEndingNw": bt.worst_ending_nw,
                    "bestYear": bt.best_year,
                    "bestEndingNw": bt.best_ending_nw,
                    "cohorts": [
                        {
                            "startYear": c.start_year,
                            "endingNetWorth": c.ending_net_worth,
                            "minNetWorth": c.min_net_worth,
                            "succeeded": c.succeeded,
                        }
                        for c in bt.cohorts
                    ],
                }
            },
        }
    except SimulationCancelledError:
        return {"ok": False, "cancelled": True, "error": "Backtest cancelled."}
    except (ValueError, KeyError, FileNotFoundError, yaml.YAMLError) as exc:
        return {"ok": False, "error": friendly_error(exc)}
    finally:
        _release_cancel_event(job_id)
        if job_id:
            with _PROGRESS_LOCK:
                _PROGRESS.pop(job_id, None)


def execute_crisis_payload(
    base_dir: Path,
    scenario_name: str,
    days_override: int | None,
    payload: dict[str, Any] | None = None,
) -> dict[str, Any]:
    """Run deterministic historical crisis sequence stress test in the app."""
    try:
        effective = dict(payload or {})
        effective.setdefault("scenario", scenario_name)
        if days_override is not None:
            effective["days"] = days_override
        crisis_type = str(effective.get("crisisType") or "2008_gfc")
        scenario, label = _resolve_scenario_model(base_dir, effective)
        crisis = simulate_historical_crisis(scenario, crisis_type)
        return {
            "ok": True,
            "message": (
                f"Crisis stress test ({crisis_type}) on {label}: "
                f"max drawdown {crisis['max_drawdown_pct']:.1f}%, ending ${crisis['end_net_worth']:,.2f}."
            ),
            "crisis": {
                "crisisType": crisis["crisis_type"],
                "daysSimulated": crisis["days_simulated"],
                "startNetWorth": crisis["start_net_worth"],
                "endNetWorth": crisis["end_net_worth"],
                "maxDrawdownPct": crisis["max_drawdown_pct"],
                "isBankrupt": crisis["is_bankrupt"],
            },
        }
    except (ValueError, KeyError, FileNotFoundError, yaml.YAMLError) as exc:
        return {"ok": False, "error": friendly_error(exc)}


def execute_export_html_payload(
    base_dir: Path,
    scenario_name: str,
    days_override: int | None,
    payload: dict[str, Any] | None = None,
) -> dict[str, Any]:
    """Generate self-contained HTML report for download from the app."""
    try:
        effective = dict(payload or {})
        effective.setdefault("scenario", scenario_name)
        if days_override is not None:
            effective["days"] = days_override
        scenario, _ = _resolve_scenario_model(base_dir, effective)
        ledger = run(scenario)
        if effective.get("realDollars"):
            _deflate_ledger_real(scenario, ledger)
        report_mod = importlib.import_module("lifesim.report")
        with tempfile.TemporaryDirectory() as tmp_dir:
            report_path = Path(tmp_dir) / "report.html"
            report_mod.generate_html_report(scenario, ledger, str(report_path))
            html_text = report_path.read_text(encoding="utf-8")
        return {"ok": True, "filename": "lifesim_report.html", "html": html_text}
    except (ValueError, KeyError, FileNotFoundError, yaml.YAMLError) as exc:
        return {"ok": False, "error": friendly_error(exc)}


def execute_export_sqlite_payload(
    base_dir: Path,
    scenario_name: str,
    days_override: int | None,
    payload: dict[str, Any] | None = None,
) -> dict[str, Any]:
    """Export simulated transaction ledger and daily records as SQLite bytes."""
    try:
        effective = dict(payload or {})
        effective.setdefault("scenario", scenario_name)
        if days_override is not None:
            effective["days"] = days_override
        scenario, _ = _resolve_scenario_model(base_dir, effective)
        ledger = run(scenario)
        if effective.get("realDollars"):
            _deflate_ledger_real(scenario, ledger)
        with tempfile.TemporaryDirectory() as tmp_dir:
            db_path = Path(tmp_dir) / "ledger.sqlite"
            export_ledger_to_sqlite(ledger, str(db_path))
            db_b64 = base64.b64encode(db_path.read_bytes()).decode("ascii")
        return {"ok": True, "filename": "lifesim_ledger.sqlite", "sqliteBase64": db_b64}
    except (ValueError, KeyError, FileNotFoundError, yaml.YAMLError) as exc:
        return {"ok": False, "error": friendly_error(exc)}


def _render_compare_png(comp_result: Any) -> str:
    palette = [(56, 189, 248), (52, 211, 153), (251, 191, 36), (244, 114, 182)]
    series_list: list[tuple[list[float], tuple[int, int, int]]] = []
    for idx, (_name, ser) in enumerate(getattr(comp_result, "daily_net_worths", {}).items()):
        series_list.append(([float(v) for v in ser], palette[idx % len(palette)]))
    return _encode_chart_png(series_list)


def execute_compare_payload(base_dir: Path, payload: dict[str, Any], want_png: bool = True) -> dict[str, Any]:
    """Compare multiple bundled and/or custom scenarios side by side."""
    try:
        selected_names = payload.get("scenarios", [])
        if not isinstance(selected_names, list):
            return {"ok": False, "error": "Field 'scenarios' must be a list of scenario filenames."}

        days_override = parse_days(payload.get("days"))
        named_scenarios: dict[str, ScenarioModel] = {}

        for raw_name in selected_names:
            safe_name = Path(str(raw_name)).name
            scenario_path = (base_dir / "scenarios" / safe_name).resolve()
            if not scenario_path.is_file():
                continue
            overrides = [f"days={days_override}"] if days_override is not None else None
            label = _format_scenario_label(safe_name)
            model = load_scenario(str(scenario_path), overrides=overrides)
            _check_horizon(model)
            named_scenarios[label] = model

        custom_cfg = payload.get("customConfig")
        if isinstance(custom_cfg, dict):
            copied = dict(custom_cfg)
            if days_override is not None:
                copied["days"] = days_override
                copied.pop("end", None)
            custom_label = str(payload.get("customLabel") or "Custom Studio")
            model = ScenarioModel.model_validate(copied)
            _check_horizon(model)
            named_scenarios[custom_label] = model

        if len(named_scenarios) < 2:
            return {"ok": False, "error": "Select at least two scenarios to compare."}

        comp_result = compare_scenarios(named_scenarios)
        charts = {"comparison": _render_compare_png(comp_result)} if want_png else {}

        table_rows: list[dict[str, object]] = []
        for rec in comp_result.table.to_dict(orient="records"):
            table_rows.append({
                "scenario": str(rec.get("scenario", "")),
                "endingNetWorth": float(rec.get("ending_net_worth", 0.0)),
                "deltaVsBaseline": float(rec.get("delta_vs_baseline", 0.0)),
                "lowestChecking": float(rec.get("lowest_checking", 0.0)),
                "fiDate": str(rec.get("fi_date", "Not Reached")),
            })
        all_dates = sorted({dt for series in comp_result.daily_net_worths.values() for dt in series.index})
        comp_idxs = _downsample_indices(len(all_dates), 300)
        sampled_comp_dates = [all_dates[idx] for idx in comp_idxs]
        comp_series: list[dict[str, object]] = []
        for scen_label, series in comp_result.daily_net_worths.items():
            vals: list[float | None] = []
            for dt in sampled_comp_dates:
                raw_val = series.get(dt)
                vals.append(_safe_float(raw_val) if raw_val is not None else None)
            comp_series.append({"name": str(scen_label), "values": vals})
        return {
            "ok": True,
            "message": f"Compared {len(named_scenarios)} scenarios.",
            "defaultChart": "comparison",
            "charts": charts,
            "chartData": {
                "comparison": {
                    "dates": [str(dt) for dt in sampled_comp_dates],
                    "series": comp_series,
                }
            },
            "table": table_rows,
        }
    except (ValueError, KeyError, FileNotFoundError, yaml.YAMLError) as exc:
        return {"ok": False, "error": friendly_error(exc)}


class GuiHandler(BaseHTTPRequestHandler):
    """Serve TimeIsMoneySim WebView assets and simulation endpoints."""

    def __init__(self, base_dir: Path, *args: object, **kwargs: object) -> None:
        self.base_dir = base_dir
        self.static_dir = resolve_static_dir(base_dir)
        super().__init__(*args, **kwargs)  # type: ignore[arg-type]

    def log_message(self, format: str, *args: object) -> None:
        """Suppress HTTP server stderr logs."""
        del format, args

    def _app_mode(self) -> str:
        return str(getattr(self.server, "app_mode", "app-window"))

    def _touch_server(self) -> None:
        touch = getattr(self.server, "touch_activity", None)
        if callable(touch):
            touch()

    def _check_request(self, is_post: bool) -> None:
        """Refuse non-loopback hosts, foreign origins, wrong media types, and large bodies."""
        host = urlparse(f"//{self.headers.get('Host', '')}").hostname or ""
        if host.lower() not in _LOOPBACK_HOSTS:
            raise RequestRejected(HTTPStatus.FORBIDDEN, "Request refused: unexpected Host header.")
        origin = self.headers.get("Origin")
        if origin is not None and (urlparse(origin).hostname or "").lower() not in _LOOPBACK_HOSTS:
            raise RequestRejected(HTTPStatus.FORBIDDEN, "Request refused: cross-origin request.")
        if not is_post:
            return
        media_type = (self.headers.get("Content-Type") or "").split(";")[0].strip().lower()
        if media_type and media_type != "application/json":
            raise RequestRejected(HTTPStatus.UNSUPPORTED_MEDIA_TYPE, "Request body must be application/json.")
        try:
            length = int(self.headers.get("Content-Length") or 0)
        except ValueError:
            raise RequestRejected(HTTPStatus.BAD_REQUEST, "Invalid Content-Length.") from None
        if length < 0 or length > MAX_BODY_BYTES:
            raise RequestRejected(HTTPStatus.REQUEST_ENTITY_TOO_LARGE, "Request is larger than 1 MB.")

    def _send_json(self, status: int, payload: dict[str, Any]) -> None:
        data = json.dumps(payload).encode("utf-8")
        if status >= 400:
            self.close_connection = True
        self.send_response(status)
        self.send_header("Content-Type", "application/json; charset=utf-8")
        self.send_header("Content-Length", str(len(data)))
        self.send_header("Cache-Control", "no-store")
        if status >= 400:
            self.send_header("Connection", "close")
        self.end_headers()
        self.wfile.write(data)
        self.wfile.flush()

    def _send_bytes(self, status: int, mime_type: str, data: bytes) -> None:
        self.send_response(status)
        self.send_header("Content-Type", mime_type)
        self.send_header("Content-Length", str(len(data)))
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.wfile.write(data)

    def _handle_rejected_request(self, exc: RequestRejected, body_read: bool = False) -> None:
        self.close_connection = True
        if not body_read and exc.status != HTTPStatus.REQUEST_ENTITY_TOO_LARGE:
            try:
                raw_len = int(self.headers.get("Content-Length") or 0)
            except ValueError:
                raw_len = 0
            if 0 < raw_len <= 65_536:
                self.rfile.read(raw_len)
        self._send_json(exc.status, {"ok": False, "error": str(exc)})

    def _read_json(self) -> Any:
        length = int(self.headers.get("Content-Length", "0") or "0")
        raw = self.rfile.read(length) if length > 0 else b"{}"
        return json.loads(raw.decode("utf-8") or "{}")

    def do_GET(self) -> None:
        """Handle static UI files, icon, health, progress, prefs, and scenario APIs."""
        try:
            self._check_request(is_post=False)
            self._touch_server()
            parsed = urlparse(self.path)
            req_path = parsed.path
            if req_path == "/api/health":
                self._send_json(
                    HTTPStatus.OK,
                    {
                        "ok": True,
                        "app": "TimeIsMoneySim",
                        "version": __version__,
                        "taxYears": list(supported_years()),
                        "statePresets": [
                            {"code": p.code, "name": p.name, "taxYear": p.tax_year, "source": p.source}
                            for p in sorted(STATE_TAX_PRESETS.values(), key=lambda x: x.code)
                        ],
                        "historicalCrises": list(HISTORICAL_CRISES.keys()),
                        "historicalDataSource": HISTORICAL_DATA_SOURCE,
                        "mode": self._app_mode(),
                    },
                )
                return
            if req_path == "/api/scenarios":
                self._send_json(HTTPStatus.OK, {"ok": True, "scenarios": list_available_scenarios(self.base_dir)})
                return
            if req_path == "/api/library":
                self._send_json(HTTPStatus.OK, {"ok": True, "scenarios": list_library_scenarios()})
                return
            if req_path == "/api/scenario-detail":
                query = parse_qs(parsed.query)
                name = (query.get("name") or ["example_mvp.yaml"])[0]
                self._send_json(HTTPStatus.OK, load_scenario_detail_payload(self.base_dir, name))
                return
            if req_path == "/api/progress":
                query = parse_qs(parsed.query)
                job_id = (query.get("job") or [""])[0]
                with _PROGRESS_LOCK:
                    done, total = _PROGRESS.get(job_id, (0, 0))
                self._send_json(HTTPStatus.OK, {"ok": True, "done": done, "total": total})
                return
            if req_path == "/api/prefs":
                self._send_json(HTTPStatus.OK, {"ok": True, "prefs": _load_prefs()})
                return
            if req_path == "/icon.png":
                icon_file = self.base_dir / "assets" / "icon.png"
                if icon_file.is_file():
                    self._send_bytes(HTTPStatus.OK, "image/png", icon_file.read_bytes())
                    return
            if req_path == "/favicon.ico":
                ico_file = self.base_dir / "assets" / "icon.ico"
                if ico_file.is_file():
                    self._send_bytes(HTTPStatus.OK, "image/x-icon", ico_file.read_bytes())
                    return
                self._send_bytes(HTTPStatus.NO_CONTENT, "image/x-icon", b"")
                return
            rel = "index.html" if req_path in ("", "/") else req_path.lstrip("/")
            candidate = _resolve_static_asset(self.static_dir, rel)
            if candidate is None:
                self._send_bytes(HTTPStatus.NOT_FOUND, "text/plain; charset=utf-8", b"Not Found")
                return
            mime_type, _ = mimetypes.guess_type(candidate.name)
            self._send_bytes(HTTPStatus.OK, mime_type or "application/octet-stream", candidate.read_bytes())
        except RequestRejected as exc:
            self._handle_rejected_request(exc, body_read=False)
        except Exception as exc:
            _get_app_logger().error("GET %s failed: %s", self.path, traceback.format_exc())
            self._send_json(HTTPStatus.OK, {"ok": False, "error": friendly_error(exc)})

    def do_POST(self) -> None:
        """Handle simulation, Monte Carlo, sensitivity, comparison, prefs, and quit APIs."""
        req_path = urlparse(self.path).path
        body_read = False
        try:
            self._check_request(is_post=True)
            self._touch_server()
            payload = self._read_json()
            body_read = True
            if not isinstance(payload, dict):
                raise ValueError("Request body must be a JSON object.")
            if req_path == "/api/quit":
                if self._app_mode() != "browser-tab":
                    raise RequestRejected(HTTPStatus.FORBIDDEN, "Quit endpoint is only available in browser-tab mode.")
                self._send_json(HTTPStatus.OK, {"ok": True})
                threading.Thread(target=self.server.shutdown, daemon=True).start()
                return
            if req_path == "/api/prefs":
                saved = _save_prefs(payload)
                self._send_json(HTTPStatus.OK, {"ok": True, "prefs": saved})
                return
            if req_path == "/api/cancel":
                job_id = str(payload.get("jobId") or "")
                self._send_json(HTTPStatus.OK, {"ok": True, "cancelled": cancel_active_job(job_id)})
                return
            if req_path == "/api/library/save":
                self._send_json(HTTPStatus.OK, save_library_scenario(self.base_dir, payload))
                return
            if req_path == "/api/library/duplicate":
                self._send_json(HTTPStatus.OK, duplicate_library_scenario(payload))
                return
            if req_path == "/api/library/delete":
                self._send_json(HTTPStatus.OK, delete_library_scenario(payload))
                return
            scenario_name = str(payload.get("scenario", "example_mvp.yaml"))
            days_override = parse_days(payload.get("days"))
            want_png = payload.get("png") is not False
            if req_path in ("/api/simulate", "/api/simulate-custom"):
                self._send_json(
                    HTTPStatus.OK,
                    execute_simulation_payload(self.base_dir, scenario_name, days_override, payload=payload, want_png=want_png),
                )
                return
            if req_path == "/api/montecarlo":
                self._send_json(
                    HTTPStatus.OK,
                    execute_monte_carlo_payload(self.base_dir, scenario_name, days_override, payload=payload, want_png=want_png),
                )
                return
            if req_path == "/api/sensitivity":
                self._send_json(
                    HTTPStatus.OK,
                    execute_sensitivity_payload(self.base_dir, scenario_name, days_override, payload=payload, want_png=want_png),
                )
                return
            if req_path == "/api/backtest":
                self._send_json(
                    HTTPStatus.OK,
                    execute_backtest_payload(self.base_dir, scenario_name, days_override, payload=payload, want_png=want_png),
                )
                return
            if req_path == "/api/crisis":
                self._send_json(
                    HTTPStatus.OK,
                    execute_crisis_payload(self.base_dir, scenario_name, days_override, payload=payload),
                )
                return
            if req_path == "/api/export-html":
                self._send_json(
                    HTTPStatus.OK,
                    execute_export_html_payload(self.base_dir, scenario_name, days_override, payload=payload),
                )
                return
            if req_path == "/api/export-sqlite":
                self._send_json(
                    HTTPStatus.OK,
                    execute_export_sqlite_payload(self.base_dir, scenario_name, days_override, payload=payload),
                )
                return
            if req_path == "/api/compare":
                self._send_json(HTTPStatus.OK, execute_compare_payload(self.base_dir, payload, want_png=want_png))
                return
            if req_path == "/api/scenario-validate":
                self._send_json(HTTPStatus.OK, validate_scenario_payload(self.base_dir, payload))
                return
            self._send_json(HTTPStatus.NOT_FOUND, {"ok": False, "error": f"Unknown endpoint: {req_path}"})
        except RequestRejected as exc:
            self._handle_rejected_request(exc, body_read=body_read)
        except Exception as exc:
            _get_app_logger().error("POST %s failed: %s", req_path, traceback.format_exc())
            self._send_json(HTTPStatus.OK, {"ok": False, "error": friendly_error(exc)})


def _safe_write(stream_name: str, text: str) -> None:
    """Write text to stdout or stderr only when attached in non-windowed mode."""
    stream = getattr(sys, stream_name, None)
    if stream is not None:
        stream.write(text)
        stream.flush()


def run_self_test(base_url: str) -> None:
    """Verify UI root, health check, scenario listing, and MVP simulation over HTTP."""
    with urllib.request.urlopen(base_url, timeout=5) as resp:
        html = resp.read().decode("utf-8")
        if "TimeIsMoneySim" not in html:
            raise RuntimeError("Self-test failed: root HTML missing title.")
    with urllib.request.urlopen(f"{base_url}api/health", timeout=5) as resp:
        if not json.loads(resp.read().decode("utf-8")).get("ok"):
            raise RuntimeError("Self-test failed: health check returned false.")
    with urllib.request.urlopen(f"{base_url}api/scenarios", timeout=5) as resp:
        scenarios = json.loads(resp.read().decode("utf-8")).get("scenarios", [])
        if not scenarios:
            raise RuntimeError("Self-test failed: no scenarios returned.")
    req = urllib.request.Request(
        f"{base_url}api/simulate",
        data=json.dumps({"scenario": scenarios[0]["name"], "days": 60}).encode("utf-8"),
        headers={"Content-Type": "application/json"},
        method="POST",
    )
    with urllib.request.urlopen(req, timeout=60) as resp:
        sim = json.loads(resp.read().decode("utf-8"))
        if not sim.get("ok") or not sim.get("charts", {}).get("balances"):
            raise RuntimeError("Self-test failed: simulation or balance chart missing.")
    mc_req = urllib.request.Request(
        f"{base_url}api/montecarlo",
        data=json.dumps({"scenario": scenarios[0]["name"], "days": 30, "numRuns": 16, "png": False}).encode("utf-8"),
        headers={"Content-Type": "application/json"},
        method="POST",
    )
    with urllib.request.urlopen(mc_req, timeout=60) as resp:
        mc = json.loads(resp.read().decode("utf-8"))
        if not mc.get("ok") or mc.get("chartData", {}).get("analytics", {}).get("numRuns") != 16:
            raise RuntimeError("Self-test failed: parallel Monte Carlo check failed.")
    _safe_write("stdout", f"SELF_TEST_OK {base_url}\n")


def capture_screenshot(base_url: str, output_png: Path) -> None:
    """Capture headless browser screenshot using an isolated temporary profile."""
    resolved = output_png.expanduser().resolve()
    target_png = resolved if resolved.suffix.lower() == ".png" else resolved / "01_main.png"
    target_png.parent.mkdir(parents=True, exist_ok=True)
    browser = find_chromium_browser()
    if not browser:
        raise RuntimeError("No Chromium or Edge executable available.")
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as profile_dir:
        subprocess.run(
            [
                browser,
                "--headless=new",
                "--disable-gpu",
                "--no-sandbox",
                "--disable-dev-shm-usage",
                "--disable-background-networking",
                "--no-first-run",
                "--no-default-browser-check",
                "--hide-scrollbars",
                f"--user-data-dir={profile_dir}",
                "--window-size=1440,900",
                f"--screenshot={target_png}",
                base_url,
            ],
            check=True,
            timeout=120,
        )
    if not target_png.is_file() or target_png.stat().st_size < 1000:
        raise RuntimeError(f"Screenshot output missing or empty: {target_png}")
    _safe_write("stdout", f"SCREENSHOT_OK {target_png}\n")


def _wait_browser_idle_or_shutdown(server: GuiHttpServer, worker: threading.Thread, timeout_sec: float) -> None:
    """Monitor idle time in browser-tab mode and shut down server when idle."""
    while worker.is_alive():
        worker.join(timeout=1.0)
        if server.idle_seconds() >= timeout_sec:
            server.shutdown()
            break


def _launch_app_window(base_url: str, server: GuiHttpServer, worker: threading.Thread) -> None:
    """Open standalone WebView app window or fall back cleanly to default browser."""
    browser = find_chromium_browser()
    if browser:
        server.app_mode = "app-window"
        profile_root = user_data_dir() / "WindowProfile"
        profile_root.mkdir(parents=True, exist_ok=True)
        proc = subprocess.Popen(
            [
                browser,
                f"--app={base_url}",
                f"--user-data-dir={profile_root}",
                "--new-window",
                "--window-size=1440,900",
                "--no-first-run",
                "--no-default-browser-check",
            ]
        )
        proc.wait()
        server.shutdown()
        return
    server.app_mode = "browser-tab"
    _safe_write("stdout", f"TimeIsMoneySim is open in your browser at {base_url}. Close this window or click Quit in the app to stop.\n")
    webbrowser.open(base_url)
    _wait_browser_idle_or_shutdown(server, worker, BROWSER_IDLE_TIMEOUT_SEC)


def parse_args(argv: list[str] | None = None) -> argparse.Namespace:
    """Parse desktop GUI launch arguments."""
    parser = argparse.ArgumentParser(prog="lifesim-gui", description="TimeIsMoneySim Desktop GUI")
    parser.add_argument("--version", action="version", version=f"%(prog)s {__version__}")
    parser.add_argument("--self-test", action="store_true", help="Run HTTP health and simulation check then exit")
    parser.add_argument("--headless-server", type=int, default=None, help="Bind local port without launching browser")
    parser.add_argument("--screenshot", default=None, help="Capture screenshot to output PNG path and exit")
    return parser.parse_args(argv)


def main(argv: list[str] | None = None) -> int:
    """Launch TimeIsMoneySim loopback HTTP server and desktop UI."""
    multiprocessing.freeze_support()
    _install_exception_hook()
    args = parse_args(argv)
    base_dir = resolve_base_dir()
    port = int(args.headless_server) if args.headless_server is not None else 0
    server = GuiHttpServer(("127.0.0.1", port), partial(GuiHandler, base_dir))
    actual_port = server.server_address[1]
    base_url = f"http://127.0.0.1:{actual_port}/"

    worker = threading.Thread(target=server.serve_forever, daemon=True)
    worker.start()
    try:
        if args.self_test:
            run_self_test(base_url)
            return 0
        if args.screenshot:
            capture_screenshot(base_url, Path(args.screenshot))
            return 0
        if args.headless_server is not None:
            _safe_write("stdout", f"READY {base_url}\n")
            worker.join()
            return 0
        _launch_app_window(base_url, server, worker)
    except KeyboardInterrupt:
        _safe_write("stderr", "Shutting down TimeIsMoneySim GUI.\n")
    finally:
        server.shutdown()
        server.server_close()
    return 0


if __name__ == "__main__":
    multiprocessing.freeze_support()
    raise SystemExit(main())
