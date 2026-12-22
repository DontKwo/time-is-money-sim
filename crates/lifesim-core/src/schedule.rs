use chrono::{Datelike, Duration, NaiveDate, Weekday};
use std::collections::HashMap;

use crate::rng::SimRng;
use crate::types::{IntOrStr, ScheduleModel, WeeklySpec, MonthlySpec, YearlyField, YearlySpec};

fn weekday_to_num(day: Weekday) -> i32 {
    match day {
        Weekday::Mon => 0,
        Weekday::Tue => 1,
        Weekday::Wed => 2,
        Weekday::Thu => 3,
        Weekday::Fri => 4,
        Weekday::Sat => 5,
        Weekday::Sun => 6,
    }
}

/// Map English day name or 3-letter code to Monday=0..Sunday=6 integer.
pub fn parse_weekday_num(raw: &str) -> i32 {
    match raw.trim().to_ascii_lowercase().as_str() {
        "mon" | "monday" => 0,
        "tue" | "tuesday" => 1,
        "wed" | "wednesday" => 2,
        "thu" | "thursday" => 3,
        "fri" | "friday" => 4,
        "sat" | "saturday" => 5,
        "sun" | "sunday" => 6,
        _ => 0,
    }
}

fn days_in_month(year: i32, month: u32) -> u32 {
    let next = if month == 12 {
        NaiveDate::from_ymd_opt(year + 1, 1, 1)
    } else {
        NaiveDate::from_ymd_opt(year, month + 1, 1)
    };
    let next_d = next.expect("valid next month");
    let first_d = NaiveDate::from_ymd_opt(year, month, 1).expect("valid first day");
    (next_d - first_d).num_days() as u32
}

/// Resolve numeric or symbolic ("last", "first", "mid") day spec inside a month.
pub fn resolve_day_of_month(year: i32, month: u32, spec: &IntOrStr) -> u32 {
    let last_day = days_in_month(year, month);
    match spec {
        IntOrStr::Int(d) => {
            if *d < 0 {
                let target = last_day as i32 + 1 + *d;
                target.clamp(1, last_day as i32) as u32
            } else {
                (*d).clamp(1, last_day as i32) as u32
            }
        }
        IntOrStr::Str(s) => match s.trim().to_ascii_lowercase().as_str() {
            "last" | "last_day" | "eom" => last_day,
            "first" | "first_day" | "bom" => 1,
            "mid" | "middle" => 15,
            other => other.parse::<i32>().map(|v| v.clamp(1, last_day as i32) as u32).unwrap_or(1),
        },
    }
}

fn nth_weekday_of_month(year: i32, month: u32, weekday_num: i32, n: i32) -> NaiveDate {
    let first = NaiveDate::from_ymd_opt(year, month, 1).expect("valid date");
    let first_wd = weekday_to_num(first.weekday());
    let offset = (weekday_num - first_wd).rem_euclid(7) as u32;
    let first_occ = 1 + offset;
    let day = first_occ + ((n - 1).max(0) as u32) * 7;
    NaiveDate::from_ymd_opt(year, month, day).expect("valid nth weekday")
}

fn last_weekday_of_month(year: i32, month: u32, weekday_num: i32) -> NaiveDate {
    let last_day = days_in_month(year, month);
    let last = NaiveDate::from_ymd_opt(year, month, last_day).expect("valid date");
    let last_wd = weekday_to_num(last.weekday());
    let back = (last_wd - weekday_num).rem_euclid(7) as i64;
    last - Duration::days(back)
}

fn observed_date(d: NaiveDate) -> NaiveDate {
    match weekday_to_num(d.weekday()) {
        5 => d - Duration::days(1),
        6 => d + Duration::days(1),
        _ => d,
    }
}

/// Check US Federal Reserve bank holidays including observed weekend shifts.
pub fn is_us_bank_holiday(d: NaiveDate) -> bool {
    let y = d.year();
    for check_year in [y - 1, y, y + 1] {
        if observed_date(NaiveDate::from_ymd_opt(check_year, 1, 1).expect("ny")) == d {
            return true;
        }
        if observed_date(NaiveDate::from_ymd_opt(check_year, 6, 19).expect("j19")) == d {
            return true;
        }
        if observed_date(NaiveDate::from_ymd_opt(check_year, 7, 4).expect("j4")) == d {
            return true;
        }
        if observed_date(NaiveDate::from_ymd_opt(check_year, 11, 11).expect("vet")) == d {
            return true;
        }
        if observed_date(NaiveDate::from_ymd_opt(check_year, 12, 25).expect("xmas")) == d {
            return true;
        }
    }
    if nth_weekday_of_month(y, 1, 0, 3) == d {
        return true;
    }
    if nth_weekday_of_month(y, 2, 0, 3) == d {
        return true;
    }
    if last_weekday_of_month(y, 5, 0) == d {
        return true;
    }
    if nth_weekday_of_month(y, 9, 0, 1) == d {
        return true;
    }
    if nth_weekday_of_month(y, 10, 0, 2) == d {
        return true;
    }
    if nth_weekday_of_month(y, 11, 3, 4) == d {
        return true;
    }
    false
}

/// Shift date onto valid business day per weekend_rule and respect_us_holidays.
pub fn shift_date(raw_date: NaiveDate, weekend_rule: &str, respect_us_holidays: bool) -> NaiveDate {
    if weekend_rule == "ignore" && !respect_us_holidays {
        return raw_date;
    }
    let step_days: i64 = if weekend_rule == "before" { -1 } else { 1 };
    let mut cur = raw_date;
    loop {
        let is_wknd = weekday_to_num(cur.weekday()) >= 5;
        let is_hol = respect_us_holidays && is_us_bank_holiday(cur);
        if (weekend_rule != "ignore" && is_wknd) || is_hol {
            cur += Duration::days(step_days);
        } else {
            return cur;
        }
    }
}

fn date_in_active_window(d: NaiveDate, sched: &ScheduleModel, sim_start: NaiveDate) -> bool {
    let eff_start = sched.start.unwrap_or(sim_start);
    if d < eff_start {
        return false;
    }
    if let Some(end_d) = sched.end {
        if d > end_d {
            return false;
        }
    }
    for win in &sched.pause_windows {
        if d >= win.start && d <= win.end {
            return false;
        }
    }
    if let Some(excl) = &sched.excluded_dates {
        if excl.contains(&d) {
            return false;
        }
    }
    true
}

fn matches_weekday_filters(d: NaiveDate, sched: &ScheduleModel) -> bool {
    let wd = weekday_to_num(d.weekday());
    if sched.weekdays_only && wd >= 5 {
        return false;
    }
    if sched.weekends_only && wd < 5 {
        return false;
    }
    if let Some(allowed) = &sched.allowed_weekdays {
        let allowed_nums: Vec<i32> = allowed.iter().map(|s| parse_weekday_num(s)).collect();
        if !allowed_nums.contains(&wd) {
            return false;
        }
    }
    true
}

/// Evaluate raw (pre-shift) schedule rule for a calendar date.
pub fn raw_matches(sched: &ScheduleModel, d: NaiveDate, sim_start: NaiveDate, sim_end: Option<NaiveDate>) -> bool {
    let eff_start = sched.start.unwrap_or(sim_start);
    let wd = weekday_to_num(d.weekday());
    if sched.daily {
        return true;
    }
    if let Some(n) = sched.every_n_days {
        return (d - eff_start).num_days().rem_euclid(i64::from(n)) == 0;
    }
    if let Some(biweekly_day) = &sched.biweekly {
        let target_wd = parse_weekday_num(biweekly_day);
        if wd != target_wd {
            return false;
        }
        let anchor = sched.anchor.unwrap_or(eff_start);
        let a_wd = weekday_to_num(anchor.weekday());
        let first_target = anchor + Duration::days(i64::from((target_wd - a_wd).rem_euclid(7)));
        return (d - first_target).num_days().rem_euclid(14) == 0;
    }
    if let Some(weekly) = &sched.weekly {
        let days: Vec<&str> = match weekly {
            WeeklySpec::One(s) => vec![s.as_str()],
            WeeklySpec::Many(list) => list.iter().map(String::as_str).collect(),
        };
        if days.iter().any(|s| parse_weekday_num(s) == wd) {
            return true;
        }
    }
    if let Some(enw) = &sched.every_n_weeks {
        let allowed: Vec<i32> = enw.weekdays.iter().map(|s| parse_weekday_num(s)).collect();
        if !allowed.contains(&wd) {
            return false;
        }
        let anchor = enw.anchor.unwrap_or(eff_start);
        let cur_mon = d - Duration::days(i64::from(wd));
        let anc_mon = anchor - Duration::days(i64::from(weekday_to_num(anchor.weekday())));
        let weeks_diff = (cur_mon - anc_mon).num_days() / 7;
        return weeks_diff.rem_euclid(i64::from(enw.n)) == 0;
    }
    if let Some(semi) = &sched.semimonthly {
        for spec in semi {
            if resolve_day_of_month(d.year(), d.month(), spec) == d.day() {
                return true;
            }
        }
    }
    if let Some(monthly) = &sched.monthly {
        let specs: Vec<&IntOrStr> = match monthly {
            MonthlySpec::One(x) => vec![x],
            MonthlySpec::Many(list) => list.iter().collect(),
        };
        for spec in specs {
            if resolve_day_of_month(d.year(), d.month(), spec) == d.day() {
                return true;
            }
        }
    }
    if let Some(nw) = &sched.nth_weekday {
        if let Some(months) = &nw.months {
            if !months.contains(&(d.month() as i32)) {
                return false;
            }
        }
        let target_wd = parse_weekday_num(&nw.weekday);
        if nw.nth == -1 {
            return d == last_weekday_of_month(d.year(), d.month(), target_wd);
        }
        return ((d.day() - 1) / 7) as i32 + 1 == nw.nth && wd == target_wd;
    }
    if let Some(q) = &sched.quarterly {
        if q.months.contains(&(d.month() as i32)) && resolve_day_of_month(d.year(), d.month(), &q.day) == d.day() {
            return true;
        }
    }
    if let Some(enm) = &sched.every_n_months {
        let anc_y = enm.anchor_year.unwrap_or_else(|| eff_start.year());
        let anc_m = enm.anchor_month.unwrap_or_else(|| eff_start.month() as i32);
        let months_diff = (d.year() - anc_y) * 12 + (d.month() as i32 - anc_m);
        if months_diff.rem_euclid(enm.n) == 0 && resolve_day_of_month(d.year(), d.month(), &enm.day) == d.day() {
            return true;
        }
    }
    if let Some(yearly) = &sched.yearly {
        let items: Vec<&YearlySpec> = match yearly {
            YearlyField::One(x) => vec![x],
            YearlyField::Many(list) => list.iter().collect(),
        };
        for item in items {
            if item.month == d.month() as i32 && resolve_day_of_month(d.year(), d.month(), &item.day) == d.day() {
                return true;
            }
        }
    }
    if let Some(once_s) = &sched.once {
        let target = match once_s.trim().to_ascii_lowercase().as_str() {
            "first_day" => sim_start,
            "last_day" => sim_end.unwrap_or(sim_start),
            _ => NaiveDate::parse_from_str(once_s.trim(), "%Y-%m-%d").unwrap_or(NaiveDate::MIN),
        };
        if d == target {
            return true;
        }
    }
    if let Some(dates) = &sched.dates {
        if dates.contains(&d) {
            return true;
        }
    }
    if let Some(dr) = &sched.date_range {
        if d >= dr.start && d <= dr.end {
            match dr.mode.as_str() {
                "first_day" => return d == dr.start,
                "last_day" => return d == dr.end,
                _ => return true,
            }
        }
    }
    false
}

/// Precompute daily fire counts over [sim_start, sim_end] honoring weekend shifts and Poisson rates.
pub fn build_fire_counts(
    sched: &ScheduleModel,
    sim_start: NaiveDate,
    sim_end: NaiveDate,
    rng: Option<&mut SimRng>,
) -> HashMap<NaiveDate, i32> {
    let mut fallback_rng = SimRng::from_seed(42);
    let active_rng = rng.unwrap_or(&mut fallback_rng);

    let total_days = (sim_end - sim_start).num_days() + 1;
    let mut counts: HashMap<NaiveDate, i32> = HashMap::new();

    let mut active_weekdays: Vec<i32> = vec![0, 1, 2, 3, 4, 5, 6];
    if let Some(allowed) = &sched.allowed_weekdays {
        active_weekdays = allowed.iter().map(|s| parse_weekday_num(s)).collect();
    } else if sched.weekdays_only {
        active_weekdays = vec![0, 1, 2, 3, 4];
    } else if sched.weekends_only {
        active_weekdays = vec![5, 6];
    }

    let avg_weight = if let Some(weights) = &sched.weekday_weights {
        let sum: f64 = active_weekdays
            .iter()
            .map(|wd| weights.get(weekday_key(*wd)).copied().unwrap_or(1.0))
            .sum();
        sum / active_weekdays.len().max(1) as f64
    } else {
        1.0
    };

    let has_poisson = sched.random_per_week.is_some()
        || sched.random_per_month.is_some()
        || sched.random_per_year.is_some();

    for offset in 0..total_days {
        let cand_date = sim_start + Duration::days(offset);
        if raw_matches(sched, cand_date, sim_start, Some(sim_end))
            && date_in_active_window(cand_date, sched, sim_start)
            && matches_weekday_filters(cand_date, sched)
        {
            let target = shift_date(cand_date, &sched.weekend_rule, sched.respect_us_holidays);
            if target >= sim_start && target <= sim_end {
                let entry = counts.entry(target).or_insert(0);
                *entry = if sched.allow_multiple_per_day { *entry + 1 } else { 1 };
            }
        }

        if let Some(prob) = sched.daily_prob {
            if date_in_active_window(cand_date, sched, sim_start)
                && matches_weekday_filters(cand_date, sched)
                && active_rng.uniform(0.0, 1.0) < prob
            {
                let target = shift_date(cand_date, &sched.weekend_rule, sched.respect_us_holidays);
                if target >= sim_start && target <= sim_end {
                    let entry = counts.entry(target).or_insert(0);
                    *entry = if sched.allow_multiple_per_day { *entry + 1 } else { 1 };
                }
            }
        }

        if has_poisson
            && date_in_active_window(cand_date, sched, sim_start)
            && matches_weekday_filters(cand_date, sched)
        {
            let base_rate = if let Some(pw) = sched.random_per_week {
                pw / 7.0
            } else if let Some(pm) = sched.random_per_month {
                pm / 30.4375
            } else {
                sched.random_per_year.unwrap_or(0.0) / 365.25
            };
            let wd = weekday_to_num(cand_date.weekday());
            let weight = sched
                .weekday_weights
                .as_ref()
                .and_then(|w| w.get(weekday_key(wd)).copied())
                .unwrap_or(1.0);
            let daily_lambda = base_rate * (weight / avg_weight.max(1e-6));
            let events_drawn = active_rng.poisson(daily_lambda) as i32;
            if events_drawn > 0 {
                let target = shift_date(cand_date, &sched.weekend_rule, sched.respect_us_holidays);
                if target >= sim_start && target <= sim_end {
                    let entry = counts.entry(target).or_insert(0);
                    *entry = if sched.allow_multiple_per_day { *entry + events_drawn } else { 1 };
                }
            }
        }
    }
    counts
}

fn weekday_key(wd: i32) -> &'static str {
    match wd {
        0 => "mon",
        1 => "tue",
        2 => "wed",
        3 => "thu",
        4 => "fri",
        5 => "sat",
        _ => "sun",
    }
}

/// Evaluate whether a schedule fires on a given day directly.
pub fn should_fire(sched: &ScheduleModel, d: NaiveDate, sim_start: NaiveDate, sim_end: Option<NaiveDate>) -> bool {
    if !matches_weekday_filters(d, sched) {
        return false;
    }
    if sched.weekend_rule == "ignore" && !sched.respect_us_holidays {
        return raw_matches(sched, d, sim_start, sim_end) && date_in_active_window(d, sched, sim_start);
    }
    for delta in -7..=7 {
        let cand = d + Duration::days(delta);
        if raw_matches(sched, cand, sim_start, sim_end)
            && date_in_active_window(cand, sched, sim_start)
            && shift_date(cand, &sched.weekend_rule, sched.respect_us_holidays) == d
        {
            return true;
        }
    }
    false
}
