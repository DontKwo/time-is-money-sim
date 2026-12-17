"""Federal and state tax tables, statutory IRS limits, and SSA parameters by year."""

from __future__ import annotations

from dataclasses import dataclass
from typing import Any

ORDINARY_RATES: tuple[float, ...] = (0.10, 0.12, 0.22, 0.24, 0.32, 0.35, 0.37)
LTCG_RATES: tuple[float, ...] = (0.00, 0.15, 0.20)
FILING_STATUSES: tuple[str, ...] = ("single", "married_joint", "married_separate", "head_of_household")


@dataclass(frozen=True)
class YearTable:
    """Federal brackets, deductions, statutory caps, and SSA parameters for one year."""

    ordinary: dict[str, tuple[int, ...]]
    ltcg: dict[str, tuple[int, ...]]
    standard_deduction: dict[str, int]
    salt_cap: dict[str, int]
    ss_wage_base: int
    limit_401k_elective: int
    limit_401k_total: int
    hsa_limit_self: int
    hsa_limit_family: int
    ss_bend_point1: int
    ss_bend_point2: int
    source: str


@dataclass(frozen=True)
class StateTaxPreset:
    """State income tax bracket table and official revenue source for one state."""

    code: str
    name: str
    tax_year: int
    brackets_by_status: dict[str, tuple[tuple[float, int], ...]]
    source: str


# 2025 federal brackets per IRS Rev. Proc. 2024-40; standard deduction & SALT cap per Public Law 119-21 (OBBBA);
# 401(k) limits per IRS Notice 2024-80; HSA limits per IRS Rev. Proc. 2024-25; SSA base & bend points per SSA 2025 Fact Sheet.
TAX_TABLES: dict[int, YearTable] = {
    2025: YearTable(
        ordinary={
            "single": (0, 11_925, 48_475, 103_350, 197_300, 250_525, 626_350),
            "married_joint": (0, 23_850, 96_950, 206_700, 394_600, 501_050, 751_600),
            "married_separate": (0, 11_925, 48_475, 103_350, 197_300, 250_525, 375_800),
            "head_of_household": (0, 17_000, 64_850, 103_350, 197_300, 250_500, 626_350),
        },
        ltcg={
            "single": (0, 48_350, 533_400),
            "married_joint": (0, 96_700, 600_050),
            "married_separate": (0, 48_350, 300_000),
            "head_of_household": (0, 64_750, 566_700),
        },
        standard_deduction={"single": 15_750, "married_joint": 31_500, "married_separate": 15_750, "head_of_household": 23_625},
        salt_cap={"single": 40_000, "married_joint": 40_000, "married_separate": 20_000, "head_of_household": 40_000},
        ss_wage_base=176_100,
        limit_401k_elective=23_500,
        limit_401k_total=70_000,
        hsa_limit_self=4_300,
        hsa_limit_family=8_550,
        ss_bend_point1=1_226,
        ss_bend_point2=7_391,
        source="IRS Rev. Proc. 2024-40, Public Law 119-21, Notice 2024-80, Rev. Proc. 2024-25, SSA 2025",
    ),
    2026: YearTable(
        ordinary={
            "single": (0, 12_400, 50_400, 105_700, 201_775, 256_225, 640_600),
            "married_joint": (0, 24_800, 100_800, 211_400, 403_550, 512_450, 768_700),
            "married_separate": (0, 12_400, 50_400, 105_700, 201_775, 256_225, 384_350),
            "head_of_household": (0, 17_700, 67_450, 105_700, 201_750, 256_200, 640_600),
        },
        ltcg={
            "single": (0, 49_450, 545_500),
            "married_joint": (0, 98_900, 613_700),
            "married_separate": (0, 49_450, 306_850),
            "head_of_household": (0, 66_200, 579_600),
        },
        standard_deduction={"single": 16_100, "married_joint": 32_200, "married_separate": 16_100, "head_of_household": 24_150},
        salt_cap={"single": 40_400, "married_joint": 40_400, "married_separate": 20_200, "head_of_household": 40_400},
        ss_wage_base=184_500,
        limit_401k_elective=24_500,
        limit_401k_total=72_000,
        hsa_limit_self=4_400,
        hsa_limit_family=8_750,
        ss_bend_point1=1_286,
        ss_bend_point2=7_749,
        source="IRS Rev. Proc. 2025-32, Public Law 119-21, Notice 2025-67, Rev. Proc. 2025-19, SSA 2026",
    ),
}

_CA_SINGLE: tuple[tuple[float, int], ...] = (
    (0.01, 0),
    (0.02, 11_080),
    (0.04, 26_265),
    (0.06, 41_453),
    (0.08, 57_543),
    (0.093, 72_725),
    (0.103, 371_480),
    (0.113, 445_772),
    (0.123, 742_954),
    (0.133, 1_000_000),
)
_CA_JOINT: tuple[tuple[float, int], ...] = (
    (0.01, 0),
    (0.02, 22_160),
    (0.04, 52_530),
    (0.06, 82_906),
    (0.08, 115_086),
    (0.093, 145_450),
    (0.103, 742_960),
    (0.113, 891_544),
    (0.123, 1_000_000),
    (0.133, 1_485_908),
)
_CA_HOH: tuple[tuple[float, int], ...] = (
    (0.01, 0),
    (0.02, 22_173),
    (0.04, 52_533),
    (0.06, 67_716),
    (0.08, 83_805),
    (0.093, 98_990),
    (0.103, 505_208),
    (0.113, 606_251),
    (0.123, 1_000_000),
    (0.133, 1_010_417),
)

_NY_SINGLE: tuple[tuple[float, int], ...] = (
    (0.039, 0),
    (0.044, 8_500),
    (0.0515, 11_700),
    (0.054, 13_900),
    (0.059, 80_650),
    (0.0685, 215_400),
    (0.0965, 1_077_550),
    (0.103, 5_000_000),
    (0.109, 25_000_000),
)
_NY_JOINT: tuple[tuple[float, int], ...] = (
    (0.039, 0),
    (0.044, 17_150),
    (0.0515, 23_600),
    (0.054, 27_900),
    (0.059, 161_550),
    (0.0685, 323_200),
    (0.0965, 2_155_350),
    (0.103, 5_000_000),
    (0.109, 25_000_000),
)
_NY_HOH: tuple[tuple[float, int], ...] = (
    (0.039, 0),
    (0.044, 12_800),
    (0.0515, 17_650),
    (0.054, 20_900),
    (0.059, 107_650),
    (0.0685, 269_300),
    (0.0965, 1_616_450),
    (0.103, 5_000_000),
    (0.109, 25_000_000),
)


def _uniform_state(brackets: tuple[tuple[float, int], ...]) -> dict[str, tuple[tuple[float, int], ...]]:
    return {status: brackets for status in FILING_STATUSES}


STATE_TAX_PRESETS: dict[str, StateTaxPreset] = {
    "CA": StateTaxPreset(
        code="CA",
        name="California",
        tax_year=2025,
        brackets_by_status={
            "single": _CA_SINGLE,
            "married_separate": _CA_SINGLE,
            "married_joint": _CA_JOINT,
            "head_of_household": _CA_HOH,
        },
        source="California Franchise Tax Board (2025 Form 540 Tax Rate Schedules)",
    ),
    "TX": StateTaxPreset(
        code="TX",
        name="Texas",
        tax_year=2025,
        brackets_by_status=_uniform_state(((0.0, 0),)),
        source="Texas Comptroller of Public Accounts (no individual income tax)",
    ),
    "FL": StateTaxPreset(
        code="FL",
        name="Florida",
        tax_year=2025,
        brackets_by_status=_uniform_state(((0.0, 0),)),
        source="Florida Department of Revenue (no individual income tax)",
    ),
    "NY": StateTaxPreset(
        code="NY",
        name="New York",
        tax_year=2025,
        brackets_by_status={
            "single": _NY_SINGLE,
            "married_separate": _NY_SINGLE,
            "married_joint": _NY_JOINT,
            "head_of_household": _NY_HOH,
        },
        source="New York State Department of Taxation and Finance (2025 Form IT-201)",
    ),
    "PA": StateTaxPreset(
        code="PA",
        name="Pennsylvania",
        tax_year=2025,
        brackets_by_status=_uniform_state(((0.0307, 0),)),
        source="Pennsylvania Department of Revenue (2025 Form PA-40 flat 3.07%)",
    ),
    "IL": StateTaxPreset(
        code="IL",
        name="Illinois",
        tax_year=2025,
        brackets_by_status=_uniform_state(((0.0495, 0),)),
        source="Illinois Department of Revenue (2025 Form IL-1040 flat 4.95%)",
    ),
    "OH": StateTaxPreset(
        code="OH",
        name="Ohio",
        tax_year=2025,
        brackets_by_status=_uniform_state(((0.0, 0), (0.0275, 26_050), (0.03125, 100_000))),
        source="Ohio Department of Taxation (2025 Form IT 1040 nonbusiness brackets)",
    ),
    "GA": StateTaxPreset(
        code="GA",
        name="Georgia",
        tax_year=2025,
        brackets_by_status=_uniform_state(((0.0519, 0),)),
        source="Georgia Department of Revenue (2025 HB 111 / Form 500 flat 5.19%)",
    ),
    "NC": StateTaxPreset(
        code="NC",
        name="North Carolina",
        tax_year=2025,
        brackets_by_status=_uniform_state(((0.0425, 0),)),
        source="North Carolina Department of Revenue (2025 Form D-400 flat 4.25%)",
    ),
    "MI": StateTaxPreset(
        code="MI",
        name="Michigan",
        tax_year=2025,
        brackets_by_status=_uniform_state(((0.0425, 0),)),
        source="Michigan Department of Treasury (2025 Form MI-1040 flat 4.25%)",
    ),
}


def supported_years() -> tuple[int, ...]:
    """Return the tax years that have a table, oldest first."""
    return tuple(sorted(TAX_TABLES))


def default_tax_year(start_year: int | None = None) -> int:
    """Return the newest supported tax year, or clamp start_year into the supported range."""
    years = supported_years()
    if start_year is None:
        return years[-1]
    return min(max(start_year, years[0]), years[-1])


def get_table(tax_year: int) -> YearTable:
    """Return the table for a tax year or raise ValueError."""
    if tax_year not in TAX_TABLES:
        years = ", ".join(str(year) for year in supported_years())
        raise ValueError(f"tax_year must be one of: {years}")
    return TAX_TABLES[tax_year]


def get_state_preset(code: str) -> StateTaxPreset:
    """Return the state income tax preset for a two-letter state postal code."""
    normalized = code.strip().upper()
    if normalized not in STATE_TAX_PRESETS:
        supported = ", ".join(sorted(STATE_TAX_PRESETS))
        raise ValueError(f"state must be one of: {supported}")
    return STATE_TAX_PRESETS[normalized]


def list_state_presets() -> list[dict[str, Any]]:
    """Serialize all state tax presets for UI dropdowns and documentation."""
    items: list[dict[str, Any]] = []
    for code, preset in sorted(STATE_TAX_PRESETS.items()):
        brackets_map: dict[str, list[dict[str, float]]] = {}
        for status, pairs in preset.brackets_by_status.items():
            brackets_map[status] = [{"rate": rate_val, "threshold": float(floor_val)} for rate_val, floor_val in pairs]
        items.append(
            {
                "code": code,
                "name": preset.name,
                "taxYear": preset.tax_year,
                "source": preset.source,
                "bracketsByStatus": brackets_map,
            }
        )
    return items
