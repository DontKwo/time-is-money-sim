"""Export TimeIsMoneySim YAML scenarios into static JSON bundles for Web and Android."""

from __future__ import annotations

import json
import shutil
import sys
from pathlib import Path
from typing import Any

from lifesim.config import load_scenario
from lifesim.tax_tables import STATE_TAX_PRESETS

SCENARIO_TITLES = {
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

SKIP_SCENARIOS = frozenset({"example_mvp.yaml", "example_transfer.yaml"})


def build_web_presets(repo_root: Path) -> dict[str, Any]:
    """Serialize bundled YAML scenarios and tax presets into a static dictionary."""
    scenarios_dir = repo_root / "scenarios"
    items: list[dict[str, Any]] = []
    details: dict[str, dict[str, Any]] = {}

    for path in sorted(scenarios_dir.glob("*.yaml")):
        if path.name in SKIP_SCENARIOS:
            continue
        model = load_scenario(str(path))
        cfg = json.loads(model.model_dump_json())
        title = SCENARIO_TITLES.get(path.name, path.stem.replace("_", " ").title())
        items.append({"name": path.name, "title": title, "days": int(model.days)})
        details[path.name] = {"config": cfg, "yamlText": path.read_text(encoding="utf-8")}

    state_presets = [
        {"code": preset.code, "name": preset.name, "taxYear": preset.tax_year, "source": preset.source}
        for preset in sorted(STATE_TAX_PRESETS.values(), key=lambda item: item.code)
    ]
    return {"scenarios": items, "details": details, "statePresets": state_presets}


def export_static_site(repo_root: Path, out_dir: Path) -> Path:
    """Copy GUI static files, icon, and compiled presets JSON into out_dir."""
    out_dir.mkdir(parents=True, exist_ok=True)
    gui_static = repo_root / "lifesim" / "gui_static"
    for item in gui_static.iterdir():
        if item.is_file():
            shutil.copy2(item, out_dir / item.name)

    for asset_name in ("icon.png", "icon.ico"):
        src = repo_root / "assets" / asset_name
        if src.is_file():
            shutil.copy2(src, out_dir / ("favicon.ico" if asset_name == "icon.ico" else asset_name))

    presets_dir = out_dir / "presets"
    presets_dir.mkdir(parents=True, exist_ok=True)
    presets_file = presets_dir / "presets.json"
    presets_file.write_text(
        json.dumps(build_web_presets(repo_root), separators=(",", ":")),
        encoding="utf-8",
        newline="\n",
    )
    return presets_file


def main() -> int:
    """CLI entry point generating static Web/Android bundle for TimeIsMoneySim."""
    repo_root = Path(__file__).resolve().parent.parent
    out_dir = Path(sys.argv[1]) if len(sys.argv) > 1 else repo_root / "dist-pages"
    target = export_static_site(repo_root, out_dir)
    print(f"Exported TimeIsMoneySim static presets -> {target}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
