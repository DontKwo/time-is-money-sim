"""Historical annual US equity/bond market replay backtesting (NYU Stern 1928-2025)."""

from __future__ import annotations

from concurrent.futures import FIRST_COMPLETED, ProcessPoolExecutor, wait
from dataclasses import dataclass
from datetime import date, timedelta
import math
import multiprocessing
import os
import threading
from typing import Any, Callable, Dict, List, Optional, Tuple
import numpy as np

from .config import RateStepModel, ScenarioModel
from .engine import SimulationCancelledError, run

HISTORICAL_DATA_SOURCE = (
    "NYU Stern Historical Returns on Stocks, Bonds and Bills (Aswath Damodaran, 1928-2025)"
)

# Annual nominal total returns: (year, sp500_return, treasury_10y_return)
HISTORICAL_ANNUAL_RETURNS: Tuple[Tuple[int, float, float], ...] = (
    (1928, 0.4381, 0.0084),
    (1929, -0.0830, 0.0420),
    (1930, -0.2512, 0.0454),
    (1931, -0.4384, -0.0256),
    (1932, -0.0864, 0.0879),
    (1933, 0.4998, 0.0186),
    (1934, -0.0119, 0.0796),
    (1935, 0.4674, 0.0447),
    (1936, 0.3194, 0.0502),
    (1937, -0.3534, 0.0138),
    (1938, 0.2928, 0.0421),
    (1939, -0.0110, 0.0441),
    (1940, -0.1067, 0.0540),
    (1941, -0.1277, -0.0202),
    (1942, 0.1917, 0.0229),
    (1943, 0.2538, 0.0195),
    (1944, 0.1974, 0.0205),
    (1945, 0.3644, 0.0396),
    (1946, -0.0807, 0.0312),
    (1947, 0.0571, 0.0096),
    (1948, 0.0550, 0.0250),
    (1949, 0.1879, 0.0488),
    (1950, 0.3171, -0.0035),
    (1951, 0.2402, -0.0102),
    (1952, 0.1837, 0.0177),
    (1953, -0.0099, 0.0502),
    (1954, 0.5262, 0.0332),
    (1955, 0.3156, -0.0231),
    (1956, 0.0656, -0.0271),
    (1957, -0.1078, 0.0684),
    (1958, 0.4372, -0.0492),
    (1959, 0.1196, -0.0269),
    (1960, 0.0047, 0.1287),
    (1961, 0.2689, -0.0107),
    (1962, -0.0873, 0.0558),
    (1963, 0.2280, 0.0163),
    (1964, 0.1648, 0.0373),
    (1965, 0.1245, 0.0065),
    (1966, -0.1006, 0.0337),
    (1967, 0.2399, -0.0413),
    (1968, 0.1106, 0.0276),
    (1969, -0.0850, -0.0501),
    (1970, 0.0401, 0.1648),
    (1971, 0.1431, 0.0578),
    (1972, 0.1898, 0.0238),
    (1973, -0.1466, 0.0347),
    (1974, -0.2647, 0.0105),
    (1975, 0.3720, 0.0140),
    (1976, 0.2393, 0.1658),
    (1977, -0.0718, 0.0109),
    (1978, 0.0656, -0.0113),
    (1979, 0.1844, -0.0121),
    (1980, 0.3250, -0.0299),
    (1981, -0.0491, 0.0835),
    (1982, 0.2155, 0.3281),
    (1983, 0.2256, 0.0148),
    (1984, 0.0615, 0.1495),
    (1985, 0.3173, 0.2571),
    (1986, 0.1867, 0.2295),
    (1987, 0.0581, -0.0361),
    (1988, 0.1661, 0.0887),
    (1989, 0.3169, 0.1884),
    (1990, -0.0310, 0.0636),
    (1991, 0.3047, 0.1542),
    (1992, 0.0762, 0.0767),
    (1993, 0.1008, 0.1434),
    (1994, 0.0132, -0.0804),
    (1995, 0.3758, 0.2351),
    (1996, 0.2268, -0.0099),
    (1997, 0.3310, 0.1059),
    (1998, 0.2834, 0.1492),
    (1999, 0.2089, -0.0825),
    (2000, -0.0903, 0.1756),
    (2001, -0.1185, 0.0556),
    (2002, -0.2197, 0.1512),
    (2003, 0.2836, 0.0038),
    (2004, 0.1074, 0.0928),
    (2005, 0.0483, 0.0285),
    (2006, 0.1561, 0.0207),
    (2007, 0.0548, 0.1021),
    (2008, -0.3655, 0.2010),
    (2009, 0.2594, -0.1112),
    (2010, 0.1482, 0.0846),
    (2011, 0.0210, 0.1604),
    (2012, 0.1589, 0.0297),
    (2013, 0.3215, -0.0910),
    (2014, 0.1352, 0.1075),
    (2015, 0.0138, 0.0126),
    (2016, 0.1193, 0.0069),
    (2017, 0.2183, 0.0230),
    (2018, -0.0438, 0.0179),
    (2019, 0.3149, 0.0964),
    (2020, 0.1802, 0.1133),
    (2021, 0.2847, -0.0442),
    (2022, -0.1804, -0.1783),
    (2023, 0.2606, 0.0388),
    (2024, 0.2488, -0.0164),
    (2025, 0.1778, 0.0780),
)

INVESTMENT_ACCOUNT_KINDS: Tuple[str, ...] = (
    "investment",
    "traditional_401k",
    "roth_401k",
    "traditional_ira",
    "roth_ira",
    "hsa",
    "529",
    "college_529",
)


@dataclass
class BacktestCohort:
    """Outcome summary for one historical starting-year window."""

    start_year: int
    ending_net_worth: float
    min_net_worth: float
    ending_liquid: float
    succeeded: bool
    goals_achieved: int
    goals_total: int


@dataclass
class BacktestResult:
    """Aggregated historical backtest statistics across all tested starting years."""

    stock_weight: float
    horizon_years: int
    total_cohorts: int
    successful_cohorts: int
    success_rate: float
    data_source: str
    p10_ending_nw: float
    median_ending_nw: float
    p90_ending_nw: float
    worst_year: int
    worst_ending_nw: float
    best_year: int
    best_ending_nw: float
    cohorts: List[BacktestCohort]


def _build_cohort_scenario(
    scenario: ScenarioModel,
    start_idx: int,
    horizon_years: int,
    stock_weight: float,
) -> ScenarioModel:
    cohort = scenario.model_copy(deep=True)
    total_rows = len(HISTORICAL_ANNUAL_RETURNS)
    sim_end: date = cohort.end or (cohort.start + timedelta(days=max(0, (cohort.days or 1) - 1)))

    steps: List[RateStepModel] = []
    for year_offset in range(horizon_years):
        step_start = date(cohort.start.year + year_offset, cohort.start.month, min(cohort.start.day, 28))
        if year_offset == 0:
            step_start = cohort.start
        next_start = date(cohort.start.year + year_offset + 1, cohort.start.month, min(cohort.start.day, 28))
        step_end = min(sim_end, next_start - timedelta(days=1))
        if step_start > sim_end:
            break
        unused_year, eq_ret, bond_ret = HISTORICAL_ANNUAL_RETURNS[(start_idx + year_offset) % total_rows]
        blended = round(stock_weight * eq_ret + (1.0 - stock_weight) * bond_ret, 6)
        steps.append(RateStepModel(start=step_start, end=step_end, rate=blended, volatility=0.0))

    for acc in cohort.accounts.values():
        if acc.kind in INVESTMENT_ACCOUNT_KINDS:
            acc.rate_steps = [RateStepModel(start=s.start, end=s.end, rate=s.rate, volatility=0.0) for s in steps]
            acc.volatility = 0.0
    return cohort


def _evaluate_cohort_result(scenario: ScenarioModel, start_idx: int, horizon_years: int, stock_weight: float) -> Dict[str, Any]:
    cohort_model = _build_cohort_scenario(scenario, start_idx, horizon_years, stock_weight)
    ledger = run(cohort_model)
    daily_df = ledger.daily_df()
    start_year = HISTORICAL_ANNUAL_RETURNS[start_idx][0]
    if daily_df.empty:
        return {
            "start_year": start_year,
            "ending_net_worth": 0.0,
            "min_net_worth": 0.0,
            "ending_liquid": 0.0,
            "succeeded": True,
            "goals_achieved": 0,
            "goals_total": len(ledger.goal_results),
        }
    start_nw = float(daily_df["total_net_worth"].iloc[0])
    ending_nw = float(daily_df["total_net_worth"].iloc[-1])
    min_nw = float(daily_df["total_net_worth"].min())
    ending_liquid = float(daily_df["liquid_net_worth"].iloc[-1])
    goals_total = len(ledger.goal_results)
    goals_achieved = sum(1 for item in ledger.goal_results if item.get("achieved"))
    solvent = ending_nw >= 0.0 and (min_nw >= 0.0 if start_nw >= 0.0 else True)
    succeeded = solvent and (goals_achieved == goals_total if goals_total > 0 else ending_nw > 0.0)
    return {
        "start_year": start_year,
        "ending_net_worth": round(ending_nw, 2),
        "min_net_worth": round(min_nw, 2),
        "ending_liquid": round(ending_liquid, 2),
        "succeeded": succeeded,
        "goals_achieved": goals_achieved,
        "goals_total": goals_total,
    }


def _run_backtest_worker(task: Tuple[Dict[str, Any], int, int, float]) -> Dict[str, Any]:
    scenario_data, start_idx, horizon_years, stock_weight = task
    scenario_model = ScenarioModel.model_validate(scenario_data)
    return _evaluate_cohort_result(scenario_model, start_idx, horizon_years, stock_weight)


def run_historical_backtest(
    scenario: ScenarioModel,
    stock_weight: float = 1.0,
    progress: Callable[[int, int], None] | None = None,
    workers: int | None = None,
    cancel_event: Optional[threading.Event] = None,
) -> BacktestResult:
    """Replay historical annual return windows across every eligible starting year."""
    if not 0.0 <= stock_weight <= 1.0:
        raise ValueError("stock_weight must be between 0.0 and 1.0.")

    total_days = int(scenario.days or 365)
    horizon_years = max(1, int(math.ceil(total_days / 365.25)))
    total_rows = len(HISTORICAL_ANNUAL_RETURNS)
    cohort_count = (total_rows - horizon_years + 1) if horizon_years <= total_rows else total_rows

    cpu_budget = max(1, min(os.cpu_count() or 1, cohort_count))
    resolved_workers = cpu_budget if workers is None else max(1, min(workers, cohort_count))
    use_parallel = resolved_workers > 1 and cohort_count >= 16

    raw_results: List[Dict[str, Any]] = []
    if use_parallel:
        scenario_data = scenario.model_dump(mode="python")
        tasks = [(scenario_data, idx, horizon_years, stock_weight) for idx in range(cohort_count)]
        spawn_ctx = multiprocessing.get_context("spawn")
        done_count = 0
        pool = ProcessPoolExecutor(max_workers=resolved_workers, mp_context=spawn_ctx)
        cancelled_run = False
        try:
            pending = {pool.submit(_run_backtest_worker, task) for task in tasks}
            while pending:
                if cancel_event is not None and cancel_event.is_set():
                    cancelled_run = True
                    raise SimulationCancelledError("Backtest cancelled by user.")
                done_now, pending = wait(pending, timeout=0.1, return_when=FIRST_COMPLETED)
                for fut in done_now:
                    if cancel_event is not None and cancel_event.is_set():
                        cancelled_run = True
                        raise SimulationCancelledError("Backtest cancelled by user.")
                    raw_results.append(fut.result())
                    done_count += 1
                    if progress is not None:
                        progress(done_count, cohort_count)
        except SimulationCancelledError:
            cancelled_run = True
            for proc in getattr(pool, "_processes", {}).values():
                proc.terminate()
            pool.shutdown(wait=False, cancel_futures=True)
            raise
        finally:
            if not cancelled_run:
                pool.shutdown(wait=True)
    else:
        for idx in range(cohort_count):
            if cancel_event is not None and cancel_event.is_set():
                raise SimulationCancelledError("Backtest cancelled by user.")
            raw_results.append(_evaluate_cohort_result(scenario, idx, horizon_years, stock_weight))
            if progress is not None:
                progress(idx + 1, cohort_count)

    raw_results.sort(key=lambda item: int(item["start_year"]))
    cohorts = [
        BacktestCohort(
            start_year=int(row["start_year"]),
            ending_net_worth=float(row["ending_net_worth"]),
            min_net_worth=float(row["min_net_worth"]),
            ending_liquid=float(row["ending_liquid"]),
            succeeded=bool(row["succeeded"]),
            goals_achieved=int(row["goals_achieved"]),
            goals_total=int(row["goals_total"]),
        )
        for row in raw_results
    ]
    successful_cohorts = sum(1 for item in cohorts if item.succeeded)
    success_rate = round(successful_cohorts / max(1, len(cohorts)), 4)
    ending_values = np.array([item.ending_net_worth for item in cohorts], dtype=np.float64)
    worst_cohort = min(cohorts, key=lambda item: item.ending_net_worth)
    best_cohort = max(cohorts, key=lambda item: item.ending_net_worth)

    return BacktestResult(
        stock_weight=round(stock_weight, 4),
        horizon_years=horizon_years,
        total_cohorts=len(cohorts),
        successful_cohorts=successful_cohorts,
        success_rate=success_rate,
        data_source=HISTORICAL_DATA_SOURCE,
        p10_ending_nw=round(float(np.percentile(ending_values, 10)), 2),
        median_ending_nw=round(float(np.percentile(ending_values, 50)), 2),
        p90_ending_nw=round(float(np.percentile(ending_values, 90)), 2),
        worst_year=worst_cohort.start_year,
        worst_ending_nw=worst_cohort.ending_net_worth,
        best_year=best_cohort.start_year,
        best_ending_nw=best_cohort.ending_net_worth,
        cohorts=cohorts,
    )
