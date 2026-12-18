from concurrent.futures import FIRST_COMPLETED, ProcessPoolExecutor, wait
from dataclasses import dataclass, field
from datetime import date, timedelta
import multiprocessing
import os
import threading
from typing import Any, Callable, Dict, List, Optional, Tuple
import numpy as np

from .analysis import deflate_daily_records
from .config import ScenarioModel, RateStepModel
from .engine import SimulationCancelledError, run


HISTORICAL_CRISES = {
    "1929_depression": [
        {"duration_days": 365, "rate": -0.119, "volatility": 0.25},
        {"duration_days": 365, "rate": -0.251, "volatility": 0.35},
        {"duration_days": 365, "rate": -0.438, "volatility": 0.40},
        {"duration_days": 365, "rate": -0.082, "volatility": 0.30},
    ],
    "1973_stagflation": [
        {"duration_days": 365, "rate": -0.147, "volatility": 0.20},
        {"duration_days": 365, "rate": -0.265, "volatility": 0.25},
        {"duration_days": 365, "rate": 0.372, "volatility": 0.15},
    ],
    "2000_dotcom": [
        {"duration_days": 365, "rate": -0.091, "volatility": 0.20},
        {"duration_days": 365, "rate": -0.119, "volatility": 0.25},
        {"duration_days": 365, "rate": -0.221, "volatility": 0.30},
    ],
    "2008_gfc": [
        {"duration_days": 365, "rate": -0.385, "volatility": 0.45},
        {"duration_days": 365, "rate": 0.265, "volatility": 0.20},
        {"duration_days": 365, "rate": 0.151, "volatility": 0.15},
    ],
}


def simulate_historical_crisis(scenario: ScenarioModel, crisis_type: str) -> dict[str, Any]:
    if crisis_type not in HISTORICAL_CRISES:
        raise ValueError(f"Unknown crisis_type: {crisis_type}. Must be one of {list(HISTORICAL_CRISES.keys())}")

    crisis_scenario = scenario.model_copy(deep=True)
    sequence = HISTORICAL_CRISES[crisis_type]

    for acc_name, acc in crisis_scenario.accounts.items():
        if acc.kind in ("investment", "traditional_401k", "roth_401k", "traditional_ira", "roth_ira", "hsa", "529"):
            acc.rate_steps = []
            current_start = crisis_scenario.start

            for step in sequence:
                end_date = current_start + timedelta(days=step["duration_days"] - 1)
                acc.rate_steps.append(
                    RateStepModel(
                        start=current_start,
                        end=end_date,
                        rate=step["rate"],
                        volatility=step["volatility"],
                    )
                )
                current_start = end_date + timedelta(days=1)

            acc.rate_steps.append(
                RateStepModel(
                    start=current_start,
                    end=None,
                    rate=acc.expected_return if acc.expected_return is not None else acc.annual_growth_rate,
                    volatility=acc.volatility,
                )
            )

    ledger = run(crisis_scenario)
    daily_df = ledger.daily_df()

    total_net_worth = daily_df["total_net_worth"].values
    max_drawdown = 0.0
    peak = total_net_worth[0]

    for nw in total_net_worth:
        if nw > peak:
            peak = nw
        dd = (peak - nw) / peak if peak > 0 else 0.0
        if dd > max_drawdown:
            max_drawdown = dd

    return {
        "crisis_type": crisis_type,
        "days_simulated": len(daily_df),
        "start_net_worth": float(total_net_worth[0]),
        "end_net_worth": float(total_net_worth[-1]),
        "max_drawdown_pct": float(max_drawdown * 100.0),
        "is_bankrupt": float(total_net_worth[-1]) < 0.0,
    }


@dataclass
class MonteCarloResult:
    num_runs: int
    days: int
    dates: List[date]
    net_worth_percentiles: Dict[str, np.ndarray]
    liquid_net_worth_percentiles: Dict[str, np.ndarray]
    prob_ever_overdrawn: float
    prob_negative_ending_net_worth: float
    min_checking_p5: float
    goal_stats: List[Dict[str, Any]]
    summary_metrics: Dict[str, Any] = field(default_factory=dict)


def _extract_mc_arrays(
    trial_ledger: Any,
    total_days: int,
    trial_index: int,
) -> tuple[list[date], np.ndarray, np.ndarray, float, bool]:
    recs = trial_ledger.daily_records[:total_days]
    nw_vals = np.fromiter((float(r["total_net_worth"]) for r in recs), dtype=np.float64, count=len(recs))
    liquid_vals = np.fromiter((float(r["liquid_net_worth"]) for r in recs), dtype=np.float64, count=len(recs))
    if recs and "checking" in recs[0]:
        lowest_checking = float(recs[0]["checking"])
        ever_overdrawn = False
        for r in recs:
            chk = float(r["checking"])
            if chk < lowest_checking:
                lowest_checking = chk
            if chk < 0.0:
                ever_overdrawn = True
    else:
        lowest_checking = 0.0
        ever_overdrawn = False
    sim_dates = [r["date"] for r in recs] if trial_index == 0 else []
    return sim_dates, nw_vals, liquid_vals, lowest_checking, ever_overdrawn


def _run_mc_trial_worker(task: Tuple[Dict[str, Any], int, int, bool]) -> Dict[str, Any]:
    """Execute one seeded Monte Carlo trial inside a spawn-safe worker process."""
    scenario_data, trial_index, trial_seed, real_dollars = task
    trial_scenario = ScenarioModel.model_validate(scenario_data)
    trial_scenario.seed = trial_seed
    trial_ledger = run(trial_scenario, compute_metrics=False)
    if real_dollars:
        trial_ledger.daily_records = deflate_daily_records(trial_ledger.daily_records, trial_ledger.inflation_indices)
    total_days = trial_scenario.days or len(trial_ledger.daily_records)
    sim_dates, nw_vals, liquid_vals, lowest_checking, ever_overdrawn = _extract_mc_arrays(trial_ledger, total_days, trial_index)
    return {
        "trial_index": trial_index,
        "dates": sim_dates,
        "nw": nw_vals,
        "liquid": liquid_vals,
        "lowest_checking": lowest_checking,
        "ever_overdrawn": ever_overdrawn,
        "goal_results": trial_ledger.goal_results,
    }


def _collect_trial_into_matrices(
    trial_result: Dict[str, Any],
    total_days: int,
    nw_matrix: np.ndarray,
    liquid_matrix: np.ndarray,
    min_checking_runs: np.ndarray,
    goal_achieved_counts: Dict[str, int],
    goal_days_to_achieve: Dict[str, List[int]],
) -> Tuple[bool, bool, List[date]]:
    """Record a completed trial result into preallocated Monte Carlo matrices."""
    trial_index = int(trial_result["trial_index"])
    nw_vals = trial_result["nw"]
    nw_matrix[trial_index, :] = nw_vals[:total_days]
    liquid_matrix[trial_index, :] = trial_result["liquid"][:total_days]
    min_checking_runs[trial_index] = float(trial_result["lowest_checking"])
    overdrawn = bool(trial_result["ever_overdrawn"])
    negative_end = bool(nw_matrix[trial_index, -1] < 0.0)
    for goal_result in trial_result["goal_results"]:
        goal_name = str(goal_result["name"])
        if goal_result["achieved"]:
            goal_achieved_counts[goal_name] = goal_achieved_counts.get(goal_name, 0) + 1
            if goal_result["days_to_achieve"] is not None:
                goal_days_to_achieve[goal_name].append(int(goal_result["days_to_achieve"]))
    return overdrawn, negative_end, list(trial_result.get("dates") or [])


def run_monte_carlo(
    scenario: ScenarioModel,
    num_runs: int = 500,
    progress: Callable[[int, int], None] | None = None,
    workers: int | None = None,
    cancel_event: Optional[threading.Event] = None,
    real_dollars: bool = False,
) -> MonteCarloResult:
    """Run seeded Monte Carlo trials serially or in parallel and compute percentile fans."""
    base_seed = scenario.seed if scenario.seed is not None else 42
    total_days = int(scenario.days or 1)

    nw_matrix = np.zeros((num_runs, total_days), dtype=np.float64)
    liquid_matrix = np.zeros((num_runs, total_days), dtype=np.float64)
    min_checking_runs = np.zeros(num_runs, dtype=np.float64)

    ever_overdrawn_count = 0
    negative_ending_nw_count = 0
    goal_achieved_counts: Dict[str, int] = {goal.name: 0 for goal in scenario.goals}
    goal_days_to_achieve: Dict[str, List[int]] = {goal.name: [] for goal in scenario.goals}
    sim_dates: List[date] = []

    cpu_budget = max(1, min(os.cpu_count() or 1, num_runs))
    resolved_workers = cpu_budget if workers is None else max(1, min(workers, num_runs))
    use_parallel = (workers is not None and resolved_workers > 1 and num_runs >= 16) or (
        workers is None and resolved_workers > 1 and (num_runs * total_days) >= 120_000
    )

    if use_parallel:
        scenario_data = scenario.model_dump(mode="python")
        tasks = [
            (scenario_data, trial_index, (base_seed + trial_index * 10007) % (2**31), real_dollars)
            for trial_index in range(num_runs)
        ]
        spawn_ctx = multiprocessing.get_context("spawn")
        completed_count = 0
        pool = ProcessPoolExecutor(max_workers=resolved_workers, mp_context=spawn_ctx)
        cancelled_run = False
        try:
            pending = {pool.submit(_run_mc_trial_worker, task) for task in tasks}
            while pending:
                if cancel_event is not None and cancel_event.is_set():
                    cancelled_run = True
                    raise SimulationCancelledError("Monte Carlo simulation cancelled by user.")
                done_now, pending = wait(pending, timeout=0.1, return_when=FIRST_COMPLETED)
                for fut in done_now:
                    if cancel_event is not None and cancel_event.is_set():
                        cancelled_run = True
                        raise SimulationCancelledError("Monte Carlo simulation cancelled by user.")
                    trial_result = fut.result()
                    overdrawn, negative_end, dates_candidate = _collect_trial_into_matrices(
                        trial_result,
                        total_days,
                        nw_matrix,
                        liquid_matrix,
                        min_checking_runs,
                        goal_achieved_counts,
                        goal_days_to_achieve,
                    )
                    if overdrawn:
                        ever_overdrawn_count += 1
                    if negative_end:
                        negative_ending_nw_count += 1
                    if trial_result["trial_index"] == 0 and dates_candidate:
                        sim_dates = dates_candidate
                    completed_count += 1
                    if progress is not None:
                        progress(completed_count, num_runs)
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
        for trial_index in range(num_runs):
            if cancel_event is not None and cancel_event.is_set():
                raise SimulationCancelledError("Monte Carlo simulation cancelled by user.")
            trial_seed = (base_seed + trial_index * 10007) % (2**31)
            trial_scenario = scenario.model_copy(update={"seed": trial_seed})

            trial_ledger = run(trial_scenario, cancel_event=cancel_event, compute_metrics=False)
            if real_dollars:
                trial_ledger.daily_records = deflate_daily_records(
                    trial_ledger.daily_records, trial_ledger.inflation_indices
                )
            dates_cand, nw_vals, liquid_vals, lowest_chk, ever_overdrawn = _extract_mc_arrays(
                trial_ledger, total_days, trial_index
            )

            if trial_index == 0:
                sim_dates = dates_cand

            nw_matrix[trial_index, :] = nw_vals
            liquid_matrix[trial_index, :] = liquid_vals
            min_checking_runs[trial_index] = lowest_chk
            if ever_overdrawn:
                ever_overdrawn_count += 1

            if nw_matrix[trial_index, -1] < 0.0:
                negative_ending_nw_count += 1

            for goal_result in trial_ledger.goal_results:
                goal_name = goal_result["name"]
                if goal_result["achieved"]:
                    goal_achieved_counts[goal_name] = goal_achieved_counts.get(goal_name, 0) + 1
                    if goal_result["days_to_achieve"] is not None:
                        goal_days_to_achieve[goal_name].append(goal_result["days_to_achieve"])

            if progress is not None:
                progress(trial_index + 1, num_runs)

    percentile_levels = [5, 10, 25, 50, 75, 90, 95]
    percentile_keys = ["p5", "p10", "p25", "p50", "p75", "p90", "p95"]

    nw_percentiles: Dict[str, np.ndarray] = {}
    liquid_percentiles: Dict[str, np.ndarray] = {}

    for level, key in zip(percentile_levels, percentile_keys):
        nw_percentiles[key] = np.percentile(nw_matrix, level, axis=0)
        liquid_percentiles[key] = np.percentile(liquid_matrix, level, axis=0)

    goal_stats: List[Dict[str, Any]] = []
    for goal in scenario.goals:
        goal_name = goal.name
        achieved_count = goal_achieved_counts.get(goal_name, 0)
        prob_achieved = round(achieved_count / max(1, num_runs), 4)
        days_list = goal_days_to_achieve.get(goal_name, [])

        if days_list:
            median_days = int(np.median(days_list))
            median_date = str(scenario.start + timedelta(days=median_days))
        else:
            median_days = None
            median_date = None

        goal_stats.append({
            "name": goal_name,
            "prob_achieved": prob_achieved,
            "median_achieved_date": median_date,
            "median_days_to_achieve": median_days,
        })

    min_checking_p5 = float(np.percentile(min_checking_runs, 5))
    prob_overdrawn = round(ever_overdrawn_count / max(1, num_runs), 4)
    prob_negative_nw = round(negative_ending_nw_count / max(1, num_runs), 4)

    return MonteCarloResult(
        num_runs=num_runs,
        days=total_days,
        dates=sim_dates,
        net_worth_percentiles=nw_percentiles,
        liquid_net_worth_percentiles=liquid_percentiles,
        prob_ever_overdrawn=prob_overdrawn,
        prob_negative_ending_net_worth=prob_negative_nw,
        min_checking_p5=round(min_checking_p5, 2),
        goal_stats=goal_stats,
    )

