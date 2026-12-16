"""Payroll withholding tests by filing status, tax year, and Social Security cap."""

from __future__ import annotations

from datetime import date

import numpy as np
import pytest

from lifesim.config import (
    AmountModel,
    BonusSpec,
    ESPPSpec,
    PaycheckModel,
    Retirement401kSpec,
    RSUGrantModel,
    ScheduleModel,
    TaxBracket,
    TaxConfigModel,
    WithholdingSpec,
)
from lifesim.ledger import Ledger
from lifesim.payroll import PayrollState, process_bonus, process_espp_purchase, process_paycheck, process_rsu_vest


def _run_one_paycheck(status: str, tax_year: int, mode: str, salary: float = 150_000.0) -> PayrollState:
    pay = PaycheckModel(
        name="Main",
        schedule=ScheduleModel(biweekly="fri", anchor=date(tax_year, 1, 2)),
        annual_salary=salary,
        withholding=WithholdingSpec(
            mode=mode,
            effective_federal_rate=0.18,
            effective_state_rate=0.05,
        ),
    )
    tax_cfg = TaxConfigModel(enabled=True, filing_status=status, tax_year=tax_year)
    pstate = PayrollState(tax_year)
    balances: dict[str, int] = {"checking": 0}
    ledger = Ledger()
    process_paycheck(
        pay,
        date(tax_year, 1, 16),
        date(tax_year, 1, 1),
        pstate,
        balances,
        ledger,
        tax_config=tax_cfg,
        rng=np.random.default_rng(1),
    )
    return pstate


@pytest.mark.parametrize("status", ["single", "married_joint", "married_separate", "head_of_household"])
@pytest.mark.parametrize("tax_year", [2025, 2026])
def test_withholding_modes_by_status_and_year(status: str, tax_year: int) -> None:
    none_state = _run_one_paycheck(status, tax_year, "none")
    assert none_state.ytd_fed_withheld_cents == 0
    assert none_state.ytd_state_withheld_cents == 0

    eff_state = _run_one_paycheck(status, tax_year, "effective_rate")
    assert eff_state.ytd_fed_withheld_cents > 0
    assert eff_state.ytd_state_withheld_cents > 0

    bracket_state = _run_one_paycheck(status, tax_year, "brackets")
    assert bracket_state.ytd_fed_withheld_cents > 0


@pytest.mark.parametrize("tax_year", [2025, 2026])
def test_married_joint_withholding_lower_than_single(tax_year: int) -> None:
    single_state = _run_one_paycheck("single", tax_year, "brackets", salary=160_000.0)
    joint_state = _run_one_paycheck("married_joint", tax_year, "brackets", salary=160_000.0)
    assert joint_state.ytd_fed_withheld_cents < single_state.ytd_fed_withheld_cents


def test_social_security_wage_base_stops_tax_across_boundary() -> None:
    pay = PaycheckModel(
        name="HighEarner",
        schedule=ScheduleModel(monthly=15),
        annual_salary=240_000.0,
    )
    tax_cfg = TaxConfigModel(enabled=True, filing_status="single", tax_year=2026)
    pstate = PayrollState(2026)
    balances: dict[str, int] = {"checking": 0}
    ledger = Ledger()

    fica_deltas: list[int] = []
    for month_idx in range(1, 13):
        prev_fica = pstate.ytd_fica_withheld_cents
        process_paycheck(
            pay,
            date(2026, month_idx, 15),
            date(2026, 1, 1),
            pstate,
            balances,
            ledger,
            tax_config=tax_cfg,
            rng=np.random.default_rng(month_idx),
        )
        fica_deltas.append(pstate.ytd_fica_withheld_cents - prev_fica)

    # First months pay both 6.2% OASDI and 1.45% Medicare; later months pay only 1.45% Medicare.
    assert fica_deltas[0] > fica_deltas[-1]
    assert fica_deltas[9] < fica_deltas[0]


def test_state_brackets_bonus_rsu_and_espp_payroll() -> None:
    tax_cfg = TaxConfigModel(
        enabled=True,
        filing_status="single",
        tax_year=2026,
        state_brackets=[TaxBracket(rate=0.05, threshold=0.0)],
    )
    pay = PaycheckModel(
        name="TechJob",
        schedule=ScheduleModel(biweekly="fri", anchor=date(2026, 1, 2)),
        annual_salary=130_000.0,
        retirement_401k=Retirement401kSpec(
            enabled=True,
            traditional_pct=0.08,
            roth_pct=0.02,
            traditional_account="traditional_401k",
            roth_account="roth_401k",
        ),
        espp=ESPPSpec(enabled=True, contribution_pct=0.05, discount_pct=0.15, to_account="brokerage"),
    )
    pstate = PayrollState(2026)
    balances: dict[str, int] = {"checking": 0, "traditional_401k": 0, "roth_401k": 0, "brokerage": 0}
    ledger = Ledger()
    process_paycheck(
        pay, date(2026, 1, 16), date(2026, 1, 1), pstate, balances, ledger, tax_config=tax_cfg, rng=np.random.default_rng(2)
    )
    assert pstate.ytd_state_withheld_cents > 0

    bonus = BonusSpec(
        name="Annual",
        schedule=ScheduleModel(yearly={"month": 3, "day": 15}),
        target_pct_of_salary=0.10,
        apply_401k=True,
    )
    net_bonus = process_bonus(
        bonus, pay, date(2026, 3, 15), date(2026, 1, 1), pstate, balances, ledger, tax_config=tax_cfg, rng=np.random.default_rng(3)
    )
    assert net_bonus > 0

    pstate.ytd_espp_by_job_cents["TechJob"] = 850_00
    process_espp_purchase(pay, date(2026, 6, 30), pstate, balances, ledger)
    assert balances["brokerage"] >= 1000_00

    grant = RSUGrantModel(
        name="Grant1",
        schedule=ScheduleModel(yearly={"month": 5, "day": 1}),
        gross_vest_amount=AmountModel(fixed=10_000.0),
        to_account="brokerage",
    )
    cost_bases: dict[str, int] = {}
    process_rsu_vest(grant, date(2026, 5, 1), date(2026, 1, 1), pstate, balances, ledger, cost_bases=cost_bases)
    assert cost_bases["brokerage"] > 0
