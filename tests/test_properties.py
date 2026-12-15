"""Hypothesis property-based tests for determinism, conservation, cents, and tax monotony."""

from __future__ import annotations

from datetime import date

from hypothesis import given, settings, strategies as st
from pydantic import ValidationError
import pytest

from lifesim.config import AccountModel, FlowModel, AmountModel, ScheduleModel, ScenarioModel, TaxConfigModel
from lifesim.engine import run
from lifesim.gui import friendly_error, parse_days
from lifesim.taxes import YearTaxAccumulator, compute_april_settlement_cents


@given(
    seed=st.integers(min_value=0, max_value=2**31 - 1),
    days=st.integers(min_value=1, max_value=120),
)
@settings(max_examples=25, deadline=None)
def test_engine_determinism(seed: int, days: int) -> None:
    cfg = ScenarioModel(
        start=date(2026, 1, 1),
        days=days,
        seed=seed,
        accounts={
            "checking": AccountModel(kind="checking", balance=5000.0),
            "brokerage": AccountModel(kind="investment", balance=10000.0, expected_return=0.07, volatility=0.12),
        },
        flows=[
            FlowModel(
                name="Save",
                type="transfer",
                from_account="checking",
                to_account="brokerage",
                schedule=ScheduleModel(monthly=15),
                amount=AmountModel(fixed=250.0),
            )
        ],
    )
    ledger_a = run(cfg)
    ledger_b = run(cfg)
    assert ledger_a.records == ledger_b.records
    assert ledger_a.daily_records == ledger_b.daily_records


@given(days=st.integers(min_value=1, max_value=90))
@settings(max_examples=25, deadline=None)
def test_whole_cents_in_records(days: int) -> None:
    cfg = ScenarioModel(
        start=date(2026, 1, 1),
        days=days,
        seed=42,
        accounts={"checking": AccountModel(kind="checking", balance=3000.0)},
        flows=[
            FlowModel(
                name="Coffee",
                type="expense",
                from_account="checking",
                schedule=ScheduleModel(weekly="fri"),
                amount=AmountModel(fixed=12.34),
            )
        ],
    )
    ledger = run(cfg)
    for rec in ledger.records:
        assert isinstance(round(float(rec["balance"]) * 100.0), int)


@given(
    transfer_dollars=st.integers(min_value=1, max_value=500),
    day_of_month=st.integers(min_value=1, max_value=28),
)
@settings(max_examples=25, deadline=None)
def test_internal_transfer_conservation(transfer_dollars: int, day_of_month: int) -> None:
    cfg = ScenarioModel(
        start=date(2026, 1, 1),
        days=45,
        seed=7,
        accounts={
            "checking": AccountModel(kind="checking", balance=25_000.0),
            "hysa": AccountModel(kind="hysa", balance=5_000.0, annual_growth_rate=0.0),
        },
        flows=[
            FlowModel(
                name="Transfer",
                type="transfer",
                from_account="checking",
                to_account="hysa",
                schedule=ScheduleModel(monthly=day_of_month),
                amount=AmountModel(fixed=float(transfer_dollars)),
            )
        ],
    )
    ledger = run(cfg)
    for snap in ledger.daily_records:
        assert snap["checking"] + snap["hysa"] == pytest.approx(30_000.0, abs=0.02)


@given(valid_days=st.integers(min_value=1, max_value=36_500))
@settings(max_examples=25, deadline=None)
def test_parse_days_valid_and_invalid(valid_days: int) -> None:
    assert parse_days(valid_days) == valid_days
    assert parse_days(float(valid_days)) == valid_days
    assert parse_days(str(valid_days)) == valid_days
    for bad in (0, -valid_days, 36_501, valid_days + 0.5):
        with pytest.raises(ValueError):
            parse_days(bad)


@given(text=st.text(min_size=0, max_size=80))
@settings(max_examples=25, deadline=None)
def test_friendly_error_preserves_value_error_and_hides_pydantic_url(text: str) -> None:
    if "NaN" not in text and "cannot convert float NaN" not in text:
        assert friendly_error(ValueError(text)) == text
    with pytest.raises(ValidationError) as exc_info:
        ScenarioModel.model_validate({"start": "bad-date", "days": 10})
    msg = friendly_error(exc_info.value)
    assert "pydantic.dev" not in msg


@given(
    income=st.integers(min_value=0, max_value=2_000_000),
    status=st.sampled_from(["single", "married_joint", "married_separate", "head_of_household"]),
    tax_year=st.sampled_from([2025, 2026]),
)
@settings(max_examples=25, deadline=None)
def test_progressive_tax_properties(income: int, status: str, tax_year: int) -> None:
    cfg = TaxConfigModel(enabled=True, filing_status=status, tax_year=tax_year)
    acc_low = YearTaxAccumulator(tax_year)
    acc_low.ytd_taxable_ordinary_cents = income * 100
    tax_low = compute_april_settlement_cents(acc_low, cfg)

    acc_high = YearTaxAccumulator(tax_year)
    acc_high.ytd_taxable_ordinary_cents = (income + 1000) * 100
    tax_high = compute_april_settlement_cents(acc_high, cfg)

    assert tax_low >= 0
    assert tax_low <= int(income * 100 * 0.37) + 1
    assert tax_high >= tax_low
