from typing import List, Tuple
from lifesim.config import TaxBracket, TaxConfigModel
from lifesim.tax_tables import get_table


class YearTaxAccumulator:
    def __init__(self, year: int) -> None:
        self.year = year
        self.ytd_gross_cents: int = 0
        self.ytd_fica_wages_cents: int = 0
        self.ytd_taxable_ordinary_cents: int = 0
        self.ytd_taxable_interest_cents: int = 0
        self.ytd_qualified_dividends_cents: int = 0
        self.ytd_realized_cap_gains_cents: int = 0
        self.ytd_traditional_ira_deductible_cents: int = 0
        self.ytd_mortgage_interest_cents: int = 0
        self.ytd_property_tax_cents: int = 0
        self.ytd_fed_withheld_cents: int = 0
        self.ytd_state_withheld_cents: int = 0
        self.ytd_fica_withheld_cents: int = 0
        self.ytd_529_non_qualified_earnings_cents: int = 0
        self.ytd_state_529_deductible_cents: int = 0


def compute_fica_cents(
    period_fica_wages_cents: int,
    ytd_prior_fica_wages_cents: int,
    ss_wage_base_cents: int = 17_610_000,
    additional_medicare_threshold_cents: int = 20_000_000,
) -> Tuple[int, int, int]:
    if period_fica_wages_cents <= 0:
        return (0, 0, 0)

    # Social Security: 6.2% up to annual wage base
    ss_remaining_room = max(0, ss_wage_base_cents - ytd_prior_fica_wages_cents)
    ss_taxable_cents = min(period_fica_wages_cents, ss_remaining_room)
    ss_tax_cents = int(round(ss_taxable_cents * 0.062))

    # Base Medicare: 1.45% on all FICA wages
    medicare_base_cents = int(round(period_fica_wages_cents * 0.0145))

    # Additional Medicare: 0.9% on wages above threshold
    prior_wages = ytd_prior_fica_wages_cents
    new_wages = prior_wages + period_fica_wages_cents
    if new_wages > additional_medicare_threshold_cents:
        subject_floor = max(prior_wages, additional_medicare_threshold_cents)
        additional_taxable = new_wages - subject_floor
        medicare_additional_cents = int(round(additional_taxable * 0.009))
    else:
        medicare_additional_cents = 0

    total_medicare_cents = medicare_base_cents + medicare_additional_cents
    total_fica_cents = ss_tax_cents + total_medicare_cents
    return (ss_tax_cents, total_medicare_cents, total_fica_cents)


def compute_progressive_tax_cents(taxable_income_cents: int, brackets: List[TaxBracket]) -> int:
    if taxable_income_cents <= 0 or not brackets:
        return 0

    sorted_brackets = sorted(brackets, key=lambda item: item.threshold)
    total_tax_cents = 0

    for idx, bracket in enumerate(sorted_brackets):
        floor_cents = int(round(bracket.threshold * 100.0))
        if taxable_income_cents <= floor_cents:
            continue

        if idx + 1 < len(sorted_brackets):
            ceiling_cents = int(round(sorted_brackets[idx + 1].threshold * 100.0))
            taxable_chunk = min(taxable_income_cents, ceiling_cents) - floor_cents
        else:
            taxable_chunk = taxable_income_cents - floor_cents

        tax_cents = int(round(taxable_chunk * bracket.rate))
        total_tax_cents += tax_cents

    return total_tax_cents


def compute_ltcg_tax_cents(ordinary_taxable_cents: int, ltcg_cents: int, brackets: List[TaxBracket]) -> int:
    if ltcg_cents <= 0 or not brackets:
        return 0

    start_cents = max(0, ordinary_taxable_cents)
    end_cents = start_cents + ltcg_cents
    sorted_brackets = sorted(brackets, key=lambda item: item.threshold)
    total_tax_cents = 0

    for idx, bracket in enumerate(sorted_brackets):
        floor_cents = int(round(bracket.threshold * 100.0))
        if end_cents <= floor_cents:
            continue

        if idx + 1 < len(sorted_brackets):
            ceiling_cents = int(round(sorted_brackets[idx + 1].threshold * 100.0))
            bracket_end = min(end_cents, ceiling_cents)
        else:
            bracket_end = end_cents

        bracket_start = max(start_cents, floor_cents)
        if bracket_end > bracket_start:
            taxable_chunk = bracket_end - bracket_start
            tax_cents = int(round(taxable_chunk * bracket.rate))
            total_tax_cents += tax_cents

    return total_tax_cents


def _scale_brackets(brackets: List[TaxBracket], inflation_index: float) -> List[TaxBracket]:
    """Scale tax bracket dollar floors by cumulative inflation while preserving zero thresholds."""
    if inflation_index <= 0.0 or inflation_index == 1.0:
        return brackets
    return [
        TaxBracket(rate=bracket.rate, threshold=round(bracket.threshold * inflation_index, 2))
        for bracket in brackets
    ]


def compute_april_settlement_cents(
    tax_state: YearTaxAccumulator,
    config: TaxConfigModel,
    inflation_index: float = 1.0,
) -> int:
    # Resolve standard deduction and SALT cap from tax table unless explicitly configured
    table = get_table(config.tax_year)
    if config.standard_deduction is not None:
        standard_deduction_dollars = config.standard_deduction
    else:
        standard_deduction_dollars = float(table.standard_deduction[config.filing_status])

    scale = inflation_index if (config.index_tax_brackets and inflation_index > 0.0) else 1.0
    standard_deduction_cents = int(round(standard_deduction_dollars * scale * 100.0))

    if config.salt_cap is not None:
        salt_cap_cents = int(round(config.salt_cap * 100.0))
    else:
        salt_cap_cents = table.salt_cap[config.filing_status] * 100

    allowable_salt_cents = min(salt_cap_cents, tax_state.ytd_property_tax_cents)
    itemized_deductions_cents = tax_state.ytd_mortgage_interest_cents + allowable_salt_cents
    deductions_cents = max(standard_deduction_cents, itemized_deductions_cents) + tax_state.ytd_traditional_ira_deductible_cents

    ordinary_gross_cents = tax_state.ytd_taxable_ordinary_cents + tax_state.ytd_taxable_interest_cents + tax_state.ytd_529_non_qualified_earnings_cents
    taxable_ordinary_cents = max(0, ordinary_gross_cents - deductions_cents)

    fed_brackets = _scale_brackets(config.federal_brackets, scale)
    ltcg_brackets = _scale_brackets(config.ltcg_brackets, scale)
    state_brackets = _scale_brackets(config.state_brackets, scale)

    fed_ordinary_tax_cents = compute_progressive_tax_cents(taxable_ordinary_cents, fed_brackets)
    total_ltcg_cents = tax_state.ytd_realized_cap_gains_cents + tax_state.ytd_qualified_dividends_cents
    fed_ltcg_tax_cents = compute_ltcg_tax_cents(taxable_ordinary_cents, total_ltcg_cents, ltcg_brackets)

    penalty_529_cents = int(round(tax_state.ytd_529_non_qualified_earnings_cents * 0.10))
    total_fed_tax_cents = fed_ordinary_tax_cents + fed_ltcg_tax_cents + penalty_529_cents

    combined_state_taxable = taxable_ordinary_cents + total_ltcg_cents
    combined_state_taxable = max(0, combined_state_taxable - tax_state.ytd_state_529_deductible_cents)
    if state_brackets:
        total_state_tax_cents = compute_progressive_tax_cents(combined_state_taxable, state_brackets)
    else:
        total_state_tax_cents = int(round(combined_state_taxable * config.state_flat_rate))

    total_tax_liability_cents = total_fed_tax_cents + total_state_tax_cents
    total_withheld_cents = tax_state.ytd_fed_withheld_cents + tax_state.ytd_state_withheld_cents
    return total_tax_liability_cents - total_withheld_cents


def calc_aca_premium_tax_credit(
    magi_cents: int,
    federal_poverty_level_cents: int,
    benchmark_silver_cents: int,
) -> int:
    if federal_poverty_level_cents <= 0:
        return 0
    fpl_pct = magi_cents / federal_poverty_level_cents
    if fpl_pct < 1.0 or fpl_pct > 4.0:
        return 0

    # Scale from 2.0% at 100% FPL to 9.5% at 400% FPL
    expected_pct = 0.02 + 0.025 * (fpl_pct - 1.0)
    expected_contribution = int(round(magi_cents * expected_pct))

    return max(0, benchmark_silver_cents - expected_contribution)
