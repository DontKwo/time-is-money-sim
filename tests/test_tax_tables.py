"""Tax table selection by year and filing status."""

from __future__ import annotations

from pathlib import Path

from pydantic import ValidationError
import pytest

from lifesim.config import TaxBracket, TaxConfigModel, load_scenario
from lifesim.tax_tables import TAX_TABLES, supported_years
from lifesim.taxes import YearTaxAccumulator, compute_april_settlement_cents, compute_ltcg_tax_cents

STATUSES = ("single", "married_joint", "married_separate", "head_of_household")


def _owed(status: str, tax_year: int) -> float:
    """Federal tax in dollars on 200,000 of ordinary income, nothing withheld."""
    acc = YearTaxAccumulator(tax_year)
    acc.ytd_taxable_ordinary_cents = 200_000_00
    cfg = TaxConfigModel(enabled=True, filing_status=status, tax_year=tax_year)
    return compute_april_settlement_cents(acc, cfg) / 100.0


@pytest.mark.parametrize(
    ("status", "tax_year", "expected"),
    [
        ("single", 2025, 37_247.00),
        ("married_joint", 2025, 27_228.00),
        ("head_of_household", 2025, 33_708.00),
        ("married_separate", 2025, 37_247.00),
        ("single", 2026, 36_734.00),
        ("married_joint", 2026, 26_340.00),
        ("head_of_household", 2026, 32_991.00),
        ("married_separate", 2026, 36_734.00),
    ],
)
def test_tax_on_200k(status: str, tax_year: int, expected: float) -> None:
    assert _owed(status, tax_year) == pytest.approx(expected, abs=0.01)


@pytest.mark.parametrize("tax_year", sorted(TAX_TABLES))
def test_table_shape(tax_year: int) -> None:
    table = TAX_TABLES[tax_year]
    for status in STATUSES:
        floors = table.ordinary[status]
        assert len(floors) == 7 and floors[0] == 0 and list(floors) == sorted(set(floors))
        gains = table.ltcg[status]
        assert len(gains) == 3 and gains[0] == 0 and list(gains) == sorted(set(gains))
        assert table.standard_deduction[status] > 0 and table.salt_cap[status] > 0
    single, joint, separate = (table.ordinary[s] for s in STATUSES[:3])
    assert [2 * floor for floor in single[1:6]] == list(joint[1:6])
    assert separate[:6] == single[:6]
    assert separate[6] * 2 == joint[6]
    assert table.ltcg["married_joint"][1] == 2 * table.ltcg["single"][1]


def test_defaults_unchanged() -> None:
    cfg = TaxConfigModel()
    assert cfg.tax_year == 2025
    assert [b.threshold for b in cfg.federal_brackets] == [0.0, 11925.0, 48475.0, 103350.0, 197300.0, 250525.0, 626350.0]
    assert cfg.ss_wage_base == 176100.0


def test_explicit_brackets_win() -> None:
    cfg = TaxConfigModel(filing_status="married_joint", federal_brackets=[TaxBracket(rate=0.10, threshold=0.0)])
    assert len(cfg.federal_brackets) == 1


def test_unknown_year_rejected() -> None:
    with pytest.raises(ValidationError):
        TaxConfigModel(tax_year=1999)


def test_bundled_scenarios_start_within_table_range() -> None:
    for path in sorted(Path("scenarios").glob("*.yaml")):
        assert load_scenario(str(path)).start.year <= max(supported_years()), path.name


def test_ltcg_stacking_and_state_brackets() -> None:
    cfg = TaxConfigModel(
        enabled=True,
        filing_status="married_joint",
        tax_year=2026,
        state_brackets=[TaxBracket(rate=0.04, threshold=0.0), TaxBracket(rate=0.06, threshold=50_000.0)],
    )
    assert compute_ltcg_tax_cents(20_000_00, 0, cfg.ltcg_brackets) == 0
    assert compute_ltcg_tax_cents(50_000_00, 30_000_00, cfg.ltcg_brackets) == 0
    stacked = compute_ltcg_tax_cents(80_000_00, 40_000_00, cfg.ltcg_brackets)
    assert stacked == int(round(21_100_00 * 0.15))

    acc = YearTaxAccumulator(2026)
    acc.ytd_taxable_ordinary_cents = 150_000_00
    acc.ytd_realized_cap_gains_cents = 60_000_00
    acc.ytd_property_tax_cents = 50_000_00
    acc.ytd_mortgage_interest_cents = 10_000_00
    owed = compute_april_settlement_cents(acc, cfg)
    assert owed > 0
