"""Social Security Primary Insurance Amount (PIA), claiming adjustment, and benefit taxation."""

from __future__ import annotations

from typing import Optional

from lifesim.tax_tables import default_tax_year, get_table


def calculate_pia_cents(
    aime_cents: int,
    bend_point1_cents: Optional[int] = None,
    bend_point2_cents: Optional[int] = None,
    tax_year: Optional[int] = None,
) -> int:
    """Compute monthly Social Security PIA using SSA year-indexed bend points."""
    table = get_table(tax_year if tax_year is not None else default_tax_year())
    bp1 = bend_point1_cents if bend_point1_cents is not None else table.ss_bend_point1 * 100
    bp2 = bend_point2_cents if bend_point2_cents is not None else table.ss_bend_point2 * 100

    # 90% of first bend point, 32% between, 15% above
    if aime_cents <= bp1:
        return int(round(0.90 * aime_cents))
    if aime_cents <= bp2:
        part1 = 0.90 * bp1
        part2 = 0.32 * (aime_cents - bp1)
        return int(round(part1 + part2))
    part1 = 0.90 * bp1
    part2 = 0.32 * (bp2 - bp1)
    part3 = 0.15 * (aime_cents - bp2)
    return int(round(part1 + part2 + part3))


def calculate_claiming_multiplier(claiming_age: float, fra: float = 67.0) -> float:
    """Scale PIA for early (reduced) or delayed (up to 8%/yr credit until age 70) claiming."""
    if claiming_age == fra:
        return 1.0
    if claiming_age < fra:
        months_early = (fra - claiming_age) * 12
        early_rate_36 = 5.0 / 9.0 / 100.0
        early_rate_over_36 = 5.0 / 12.0 / 100.0
        if months_early <= 36:
            return 1.0 - months_early * early_rate_36
        max_first_tier = 36.0 * early_rate_36
        extra_months = months_early - 36.0
        return 1.0 - max_first_tier - extra_months * early_rate_over_36
    years_delayed = min(claiming_age, 70.0) - fra
    if years_delayed > 0:
        return 1.0 + (years_delayed * 0.08)
    return 1.0


def calculate_taxable_benefits_cents(
    ss_benefits_cents: int,
    other_income_cents: int,
    filing_status: str = "single",
) -> int:
    """Compute federally taxable Social Security benefits from provisional income."""
    provisional_income_cents = other_income_cents + int(round(0.5 * ss_benefits_cents))

    if filing_status == "married_joint":
        base1_cents, base2_cents = 32000_00, 44000_00
    else:
        base1_cents, base2_cents = 25000_00, 34000_00

    if provisional_income_cents <= base1_cents:
        return 0
    if provisional_income_cents <= base2_cents:
        return min(
            int(round(0.5 * ss_benefits_cents)),
            int(round(0.5 * (provisional_income_cents - base1_cents))),
        )
    part1 = int(round(0.85 * (provisional_income_cents - base2_cents)))
    part2 = min(int(round(0.5 * ss_benefits_cents)), int(round(0.5 * (base2_cents - base1_cents))))
    return min(int(round(0.85 * ss_benefits_cents)), part1 + part2)
