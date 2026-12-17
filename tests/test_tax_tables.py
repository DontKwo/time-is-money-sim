"""Tax table selection, statutory limits, inflation indexing, and state presets."""

from __future__ import annotations

from datetime import date
from pathlib import Path

from pydantic import ValidationError
import pytest

from lifesim.config import (
    AccountModel,
    AmountModel,
    HSASpec,
    InflationModel,
    PaycheckModel,
    Retirement401kSpec,
    ScenarioModel,
    ScheduleModel,
    TaxBracket,
    TaxConfigModel,
    load_scenario,
)
from lifesim.engine import run
from lifesim.social_security import calculate_pia_cents
from lifesim.tax_tables import STATE_TAX_PRESETS, TAX_TABLES, get_table, supported_years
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
        ("single", 2025, 37_067.00),
        ("married_joint", 2025, 26_898.00),
        ("head_of_household", 2025, 33_438.00),
        ("married_separate", 2025, 37_067.00),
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
    assert table.limit_401k_elective > 0
    assert table.limit_401k_total >= table.limit_401k_elective
    assert table.hsa_limit_family > table.hsa_limit_self > 0
    assert table.ss_bend_point2 > table.ss_bend_point1 > 0
    assert "IRS" in table.source or "Public Law" in table.source


def test_defaults_follow_newest_and_start_year() -> None:
    cfg = TaxConfigModel()
    assert cfg.tax_year == 2026
    assert [b.threshold for b in cfg.federal_brackets] == [0.0, 12400.0, 50400.0, 105700.0, 201775.0, 256225.0, 640600.0]
    assert cfg.ss_wage_base == 184500.0
    assert cfg.index_tax_brackets is True

    scenario_2025 = ScenarioModel(
        start=date(2025, 1, 1),
        days=30,
        accounts={
            "checking": AccountModel(kind="checking", balance=5000.0),
            "traditional_401k": AccountModel(kind="traditional_401k", balance=0.0),
            "hsa": AccountModel(kind="hsa", balance=0.0),
        },
        taxes=TaxConfigModel(enabled=True),
        paychecks=[
            PaycheckModel(
                name="Job",
                schedule=ScheduleModel(biweekly="fri"),
                annual_salary=100_000.0,
                retirement_401k=Retirement401kSpec(),
                hsa=HSASpec(),
            )
        ],
    )
    assert scenario_2025.taxes is not None and scenario_2025.taxes.tax_year == 2025
    assert scenario_2025.taxes.ss_wage_base == 176100.0
    assert scenario_2025.paychecks[0].retirement_401k is not None
    assert scenario_2025.paychecks[0].retirement_401k.annual_employee_limit == 23500.0
    assert scenario_2025.paychecks[0].retirement_401k.annual_total_limit == 70000.0
    assert scenario_2025.paychecks[0].hsa is not None
    assert scenario_2025.paychecks[0].hsa.annual_limit == 4300.0

    # 2026 scenario uses 2026 IRS Notice 2025-67 and Rev. Proc. 2025-19 caps
    assert get_table(2026).limit_401k_elective == 24500
    assert get_table(2026).hsa_limit_self == 4400
    assert calculate_pia_cents(2000_00, tax_year=2025) != calculate_pia_cents(2000_00, tax_year=2026)


def test_explicit_brackets_win() -> None:
    cfg = TaxConfigModel(filing_status="married_joint", federal_brackets=[TaxBracket(rate=0.10, threshold=0.0)])
    assert len(cfg.federal_brackets) == 1


def test_unknown_year_and_state_rejected() -> None:
    with pytest.raises(ValidationError):
        TaxConfigModel(tax_year=1999)
    with pytest.raises(ValidationError):
        TaxConfigModel(state="ZZ")


@pytest.mark.parametrize("state_code", sorted(STATE_TAX_PRESETS))
def test_ten_most_populous_state_presets(state_code: str) -> None:
    cfg = TaxConfigModel(enabled=True, filing_status="single", state=state_code.lower())
    assert cfg.state == state_code
    assert len(cfg.state_brackets) >= 1
    assert STATE_TAX_PRESETS[state_code].source


def test_state_preset_tax_effect() -> None:
    acc = YearTaxAccumulator(2025)
    acc.ytd_taxable_ordinary_cents = 100_000_00
    tx_owed = compute_april_settlement_cents(acc, TaxConfigModel(enabled=True, tax_year=2025, state="TX"))
    ca_owed = compute_april_settlement_cents(acc, TaxConfigModel(enabled=True, tax_year=2025, state="CA"))
    assert ca_owed > tx_owed


    # PL 119-21 SALT cap defaults ($40,000 single vs $20,000 married_separate)
    salt_acc = YearTaxAccumulator(2025)
    salt_acc.ytd_taxable_ordinary_cents = 150_000_00
    salt_acc.ytd_mortgage_interest_cents = 10_000_00
    salt_acc.ytd_property_tax_cents = 45_000_00
    single_2025_owed = compute_april_settlement_cents(salt_acc, TaxConfigModel(enabled=True, tax_year=2025, filing_status="single"))
    mfs_2025_owed = compute_april_settlement_cents(
        salt_acc, TaxConfigModel(enabled=True, tax_year=2025, filing_status="married_separate")
    )
    assert mfs_2025_owed > single_2025_owed


def test_ten_year_bracket_inflation_indexing() -> None:
    acc = YearTaxAccumulator(2035)
    acc.ytd_taxable_ordinary_cents = 120_000_00
    indexed_cfg = TaxConfigModel(enabled=True, tax_year=2025, index_tax_brackets=True)
    nominal_cfg = TaxConfigModel(enabled=True, tax_year=2025, index_tax_brackets=False)
    indexed_tax = compute_april_settlement_cents(acc, indexed_cfg, inflation_index=1.35)
    nominal_tax = compute_april_settlement_cents(acc, nominal_cfg, inflation_index=1.35)
    assert indexed_tax < nominal_tax

    def _run_horizon(index_brackets: bool) -> float:
        scenario = ScenarioModel(
            start=date(2026, 1, 1),
            days=3650,
            inflation=InflationModel(rate=0.03),
            accounts={"checking": AccountModel(kind="checking", balance=50_000.0)},
            paychecks=[
                PaycheckModel(
                    name="Salary",
                    schedule=ScheduleModel(biweekly="fri"),
                    annual_salary=110_000.0,
                    annual_raise_pct=0.03,
                )
            ],
            taxes=TaxConfigModel(enabled=True, tax_year=2026, index_tax_brackets=index_brackets),
        )
        ledger = run(scenario)
        return float(ledger.daily_records[-1]["checking"])

    assert _run_horizon(True) > _run_horizon(False)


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
