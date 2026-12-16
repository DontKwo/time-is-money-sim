"""Federal tax tables by tax year and filing status."""

from __future__ import annotations

from dataclasses import dataclass

ORDINARY_RATES: tuple[float, ...] = (0.10, 0.12, 0.22, 0.24, 0.32, 0.35, 0.37)
LTCG_RATES: tuple[float, ...] = (0.00, 0.15, 0.20)


@dataclass(frozen=True)
class YearTable:
    """Bracket floors and amounts in whole dollars for one tax year."""

    ordinary: dict[str, tuple[int, ...]]
    ltcg: dict[str, tuple[int, ...]]
    standard_deduction: dict[str, int]
    salt_cap: dict[str, int]
    ss_wage_base: int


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
        standard_deduction={"single": 15_000, "married_joint": 30_000, "married_separate": 15_000, "head_of_household": 22_500},
        salt_cap={"single": 10_000, "married_joint": 10_000, "married_separate": 5_000, "head_of_household": 10_000},
        ss_wage_base=176_100,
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
    ),
}


def supported_years() -> tuple[int, ...]:
    """Return the tax years that have a table, oldest first."""
    return tuple(sorted(TAX_TABLES))


def get_table(tax_year: int) -> YearTable:
    """Return the table for a tax year or raise ValueError."""
    if tax_year not in TAX_TABLES:
        years = ", ".join(str(year) for year in supported_years())
        raise ValueError(f"tax_year must be one of: {years}")
    return TAX_TABLES[tax_year]
