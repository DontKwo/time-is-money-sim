use chrono::{Datelike, NaiveDate};
use std::collections::HashMap;

use crate::py_round;
use crate::rng::SimRng;
use crate::types::{AmountModel, FlowModel, HoursPerPeriod, SeasonalitySpec};

/// Sample unrounded dollar figure from distribution or parametric estimate specs.
pub fn sample_base_dollars(amount: &AmountModel, rng: &mut SimRng) -> f64 {
    if let Some(fixed) = amount.fixed {
        return fixed;
    }
    if let Some(normal) = &amount.normal {
        if normal.len() == 2 {
            return rng.normal(normal[0], normal[1]);
        }
    }
    if let Some(uniform) = &amount.uniform {
        if uniform.len() == 2 {
            return rng.uniform(uniform[0], uniform[1]);
        }
    }
    if let Some(lognorm) = &amount.lognormal {
        if lognorm.len() == 2 {
            return rng.lognormal(lognorm[0], lognorm[1]);
        }
    }
    if let Some(lognorm_d) = &amount.lognormal_dollars {
        if lognorm_d.len() == 2 {
            let median = lognorm_d[0].max(0.01);
            return rng.lognormal(median.ln(), lognorm_d[1]);
        }
    }
    if let Some(tri) = &amount.triangular {
        if tri.len() == 3 {
            return rng.triangular(tri[0], tri[1], tri[2]);
        }
    }
    if let Some(choice) = &amount.choice {
        let mut pairs: Vec<(f64, f64)> = Vec::with_capacity(choice.len());
        for pair in choice {
            if pair.len() >= 2 {
                pairs.push((pair[0], pair[1]));
            }
        }
        return rng.weighted_choice(&pairs);
    }
    if let Some(gas) = &amount.gas_estimate {
        if gas.mpg > 0.0 {
            return (gas.miles_per_period / gas.mpg) * gas.cost_per_gallon;
        }
        return 0.0;
    }
    if let Some(gro) = &amount.grocery_estimate {
        return gro.people as f64 * gro.cost_per_person_per_period;
    }
    if let Some(hp) = &amount.hourly_pay {
        let hours_worked = match &hp.hours_per_period {
            HoursPerPeriod::Fixed(v) => (*v).max(0.0),
            HoursPerPeriod::Normal(vals) => {
                if vals.len() == 2 {
                    rng.normal(vals[0], vals[1]).max(0.0)
                } else {
                    vals.first().copied().unwrap_or(0.0).max(0.0)
                }
            }
        };
        if hours_worked > hp.overtime_threshold {
            let reg_pay = hp.overtime_threshold * hp.hourly_rate;
            let ot_hours = hours_worked - hp.overtime_threshold;
            let ot_pay = ot_hours * hp.hourly_rate * hp.overtime_multiplier;
            return reg_pay + ot_pay;
        }
        return hours_worked * hp.hourly_rate;
    }
    0.0
}

fn clamp_and_round_dollars(raw_dollars: f64, spec: &AmountModel) -> i64 {
    let mut dollars = raw_dollars;
    if let Some(min_v) = spec.min_amount {
        dollars = dollars.max(min_v);
    }
    if let Some(max_v) = spec.max_amount {
        dollars = dollars.min(max_v);
    }
    if let Some(round_step) = spec.round_to {
        if round_step > 0.0 {
            dollars = (dollars / round_step).round_ties_even() * round_step;
        }
    }
    py_round(dollars * 100.0).max(0)
}

/// Convert static/stochastic AmountModel into non-negative integer cents.
pub fn get_amount_cents(amount: &AmountModel, rng: &mut SimRng) -> i64 {
    let base = sample_base_dollars(amount, rng);
    clamp_and_round_dollars(base, amount)
}

fn seasonality_multiplier(spec: &SeasonalitySpec, month: u32) -> f64 {
    if let Some(monthly_map) = &spec.monthly {
        if let Some(&mult) = monthly_map.get(&(month as i32)) {
            return mult;
        }
    }
    match month {
        12 | 1 | 2 => spec.winter,
        3 | 4 | 5 => spec.spring,
        6 | 7 | 8 => spec.summer,
        _ => spec.fall,
    }
}

/// Resolve daily flow amount in cents including steps, escalation, seasonality, and bounds.
pub fn resolve_flow_amount_cents(
    flow: &FlowModel,
    current_date: NaiveDate,
    sim_start: NaiveDate,
    rng: &mut SimRng,
    last_executed_flow_cents: Option<i64>,
    balances: Option<&HashMap<String, i64>>,
    macro_inflation_index: f64,
) -> i64 {
    let mut active_amount = &flow.amount;
    for step in &flow.steps {
        let after_start = current_date >= step.start;
        let before_end = step.end.map_or(true, |ed| current_date <= ed);
        if after_start && before_end {
            active_amount = &step.amount;
            break;
        }
    }

    let mut base_dollars = if let Some(pof) = &active_amount.percent_of_flow {
        let ref_cents = last_executed_flow_cents.unwrap_or(0);
        (ref_cents as f64 / 100.0) * pof.pct
    } else if let Some(poa) = &active_amount.percent_of_account {
        let acc_cents = balances.and_then(|b| b.get(&poa.account)).copied().unwrap_or(0);
        let divisor = if poa.divisor == 0.0 { 1.0 } else { poa.divisor };
        ((acc_cents as f64 / 100.0) * poa.pct) / divisor
    } else {
        sample_base_dollars(active_amount, rng)
    };

    if let Some(seas) = &flow.seasonality {
        base_dollars *= seasonality_multiplier(seas, current_date.month());
    }
    if flow.inflation_adjusted {
        base_dollars *= macro_inflation_index;
    }

    if flow.annual_escalation_rate != 0.0 {
        let anchor_date = flow.schedule.start.unwrap_or(sim_start);
        let mult = match flow.escalation_mode.as_str() {
            "jan_1" => {
                let years_elapsed = (current_date.year() - sim_start.year()).max(0);
                (1.0 + flow.annual_escalation_rate).powi(years_elapsed)
            }
            "anniversary" => {
                let adj = if (current_date.month(), current_date.day()) < (anchor_date.month(), anchor_date.day()) {
                    1
                } else {
                    0
                };
                let years_elapsed = (current_date.year() - anchor_date.year() - adj).max(0);
                (1.0 + flow.annual_escalation_rate).powi(years_elapsed)
            }
            _ => {
                let days_elapsed = (current_date - anchor_date).num_days().max(0) as f64;
                (1.0 + flow.annual_escalation_rate).powf(days_elapsed / 365.25)
            }
        };
        base_dollars *= mult;
    }

    if flow.share_fraction != 1.0 {
        base_dollars *= flow.share_fraction;
    }

    let mut cents = clamp_and_round_dollars(base_dollars, active_amount);
    if flow.date_range_total {
        if let Some(dr) = &flow.schedule.date_range {
            if dr.mode == "spread_evenly" {
                let total_days = (dr.end - dr.start).num_days() + 1;
                if total_days > 0 {
                    let base_daily = cents / total_days;
                    let rem = cents % total_days;
                    let day_idx = (current_date - dr.start).num_days();
                    let extra = if day_idx >= 0 && day_idx < rem { 1 } else { 0 };
                    cents = base_daily + extra;
                }
            }
        }
    }
    cents.max(0)
}
