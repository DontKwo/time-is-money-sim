use chrono::{Duration, NaiveDate};
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

use crate::macro_model::InflationModel;
use crate::tax_tables::{default_tax_year, get_state_brackets, get_table, FilingStatus};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum IntOrStr {
    Int(i32),
    Str(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum WeeklySpec {
    One(String),
    Many(Vec<String>),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum MonthlySpec {
    One(IntOrStr),
    Many(Vec<IntOrStr>),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct YearlySpec {
    pub month: i32,
    pub day: IntOrStr,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum YearlyField {
    One(YearlySpec),
    Many(Vec<YearlySpec>),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NthWeekdaySpec {
    pub nth: i32,
    pub weekday: String,
    #[serde(default)]
    pub months: Option<Vec<i32>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EveryNWeeksSpec {
    pub n: i32,
    #[serde(default)]
    pub weekdays: Vec<String>,
    #[serde(default)]
    pub anchor: Option<NaiveDate>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EveryNMonthsSpec {
    pub n: i32,
    #[serde(default = "default_day_one")]
    pub day: IntOrStr,
    #[serde(default)]
    pub anchor_year: Option<i32>,
    #[serde(default)]
    pub anchor_month: Option<i32>,
}

fn default_day_one() -> IntOrStr {
    IntOrStr::Int(1)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuarterlySpec {
    #[serde(default = "default_day_one")]
    pub day: IntOrStr,
    #[serde(default = "default_quarter_months")]
    pub months: Vec<i32>,
}

fn default_quarter_months() -> Vec<i32> {
    vec![1, 4, 7, 10]
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DateWindowSpec {
    pub start: NaiveDate,
    pub end: NaiveDate,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DateRangeSpec {
    pub start: NaiveDate,
    pub end: NaiveDate,
    #[serde(default = "default_date_range_mode")]
    pub mode: String,
}

fn default_date_range_mode() -> String {
    "daily".to_string()
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ScheduleModel {
    pub start: Option<NaiveDate>,
    pub end: Option<NaiveDate>,
    pub pause_windows: Vec<DateWindowSpec>,
    pub daily: bool,
    pub every_n_days: Option<i32>,
    pub biweekly: Option<String>,
    pub anchor: Option<NaiveDate>,
    pub weekly: Option<WeeklySpec>,
    pub every_n_weeks: Option<EveryNWeeksSpec>,
    pub semimonthly: Option<Vec<IntOrStr>>,
    pub monthly: Option<MonthlySpec>,
    pub nth_weekday: Option<NthWeekdaySpec>,
    pub quarterly: Option<QuarterlySpec>,
    pub every_n_months: Option<EveryNMonthsSpec>,
    pub yearly: Option<YearlyField>,
    pub once: Option<String>,
    pub dates: Option<Vec<NaiveDate>>,
    pub date_range: Option<DateRangeSpec>,
    pub daily_prob: Option<f64>,
    pub random_per_week: Option<f64>,
    pub random_per_month: Option<f64>,
    pub random_per_year: Option<f64>,
    pub weekday_weights: Option<HashMap<String, f64>>,
    pub allow_multiple_per_day: bool,
    pub weekdays_only: bool,
    pub weekends_only: bool,
    pub allowed_weekdays: Option<Vec<String>>,
    pub excluded_dates: Option<Vec<NaiveDate>>,
    #[serde(default = "default_weekend_rule")]
    pub weekend_rule: String,
    pub respect_us_holidays: bool,
}

fn default_weekend_rule() -> String {
    "ignore".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RateStepModel {
    pub start: NaiveDate,
    #[serde(default)]
    pub end: Option<NaiveDate>,
    pub rate: f64,
    #[serde(default)]
    pub volatility: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct CardAutopaySpec {
    pub enabled: bool,
    pub from_account: String,
    pub mode: String,
    pub fixed_amount: f64,
}

impl Default for CardAutopaySpec {
    fn default() -> Self {
        Self {
            enabled: true,
            from_account: "checking".to_string(),
            mode: "statement_balance".to_string(),
            fixed_amount: 0.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AccountModel {
    pub kind: String,
    pub balance: f64,
    pub principal: Option<f64>,
    pub initial_cost_basis: Option<f64>,
    pub overdraft_limit: Option<f64>,
    pub overdraft_fee: Option<f64>,
    pub max_overdraft_fees_per_day: i32,
    pub min_balance_for_fee_waiver: f64,
    pub monthly_maintenance_fee: f64,
    pub annual_growth_rate: f64,
    pub apy: Option<f64>,
    pub expected_return: Option<f64>,
    pub volatility: f64,
    pub expense_ratio: f64,
    pub dividend_yield: f64,
    pub dividend_schedule: String,
    pub drip: bool,
    pub dividend_to_account: Option<String>,
    pub return_includes_dividends: bool,
    pub interest_posting: String,
    pub rate_steps: Vec<RateStepModel>,
    pub cd_maturity_date: Option<NaiveDate>,
    pub cd_penalty_days_interest: i32,
    pub annual_contribution_limit: Option<f64>,
    pub state_tax_deduction_limit: Option<f64>,
    pub apr: f64,
    pub promo_apr: Option<f64>,
    pub promo_end: Option<NaiveDate>,
    pub credit_limit: Option<f64>,
    pub statement_day: i32,
    pub due_day: i32,
    pub min_payment_pct: f64,
    pub min_payment_floor: f64,
    pub late_fee: f64,
    pub annual_fee: f64,
    pub annual_fee_month: i32,
    pub cashback_pct: f64,
    pub category_cashback: HashMap<String, f64>,
    pub rewards_to_account: Option<String>,
    pub autopay: Option<CardAutopaySpec>,
    pub term_months: Option<i32>,
    pub monthly_payment: Option<f64>,
    pub payment_day: i32,
    pub payment_from_account: Option<String>,
    pub payment_start: Option<NaiveDate>,
    pub payment_end: Option<NaiveDate>,
    pub extra_monthly_principal: f64,
    pub asset_value: f64,
    pub asset_appreciation_rate: f64,
    pub property_tax_annual_pct: f64,
    pub home_insurance_annual: f64,
    pub pmi_annual_pct: f64,
    pub pmi_drop_ltv: f64,
}

impl Default for AccountModel {
    fn default() -> Self {
        Self {
            kind: "checking".to_string(),
            balance: 0.0,
            principal: None,
            initial_cost_basis: None,
            overdraft_limit: None,
            overdraft_fee: Some(0.0),
            max_overdraft_fees_per_day: 3,
            min_balance_for_fee_waiver: 0.0,
            monthly_maintenance_fee: 0.0,
            annual_growth_rate: 0.0,
            apy: None,
            expected_return: None,
            volatility: 0.0,
            expense_ratio: 0.0,
            dividend_yield: 0.0,
            dividend_schedule: "quarterly".to_string(),
            drip: true,
            dividend_to_account: None,
            return_includes_dividends: true,
            interest_posting: "daily".to_string(),
            rate_steps: Vec::new(),
            cd_maturity_date: None,
            cd_penalty_days_interest: 90,
            annual_contribution_limit: None,
            state_tax_deduction_limit: None,
            apr: 0.0,
            promo_apr: None,
            promo_end: None,
            credit_limit: None,
            statement_day: 25,
            due_day: 20,
            min_payment_pct: 0.02,
            min_payment_floor: 25.0,
            late_fee: 35.0,
            annual_fee: 0.0,
            annual_fee_month: 1,
            cashback_pct: 0.0,
            category_cashback: HashMap::new(),
            rewards_to_account: None,
            autopay: None,
            term_months: None,
            monthly_payment: None,
            payment_day: 1,
            payment_from_account: None,
            payment_start: None,
            payment_end: None,
            extra_monthly_principal: 0.0,
            asset_value: 0.0,
            asset_appreciation_rate: 0.0,
            property_tax_annual_pct: 0.0,
            home_insurance_annual: 0.0,
            pmi_annual_pct: 0.0,
            pmi_drop_ltv: 0.78,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GasEstimate {
    pub mpg: f64,
    pub cost_per_gallon: f64,
    pub miles_per_period: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GroceryEstimate {
    pub people: i32,
    pub cost_per_person_per_period: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum HoursPerPeriod {
    Fixed(f64),
    Normal(Vec<f64>),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HourlyPayEstimate {
    pub hourly_rate: f64,
    pub hours_per_period: HoursPerPeriod,
    #[serde(default = "default_overtime_threshold")]
    pub overtime_threshold: f64,
    #[serde(default = "default_overtime_mult")]
    pub overtime_multiplier: f64,
}

fn default_overtime_threshold() -> f64 {
    40.0
}

fn default_overtime_mult() -> f64 {
    1.5
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PercentOfFlowSpec {
    pub flow: String,
    pub pct: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PercentOfAccountSpec {
    pub account: String,
    pub pct: f64,
    #[serde(default = "default_divisor")]
    pub divisor: f64,
}

fn default_divisor() -> f64 {
    1.0
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SeasonalitySpec {
    pub monthly: Option<HashMap<i32, f64>>,
    pub winter: f64,
    pub spring: f64,
    pub summer: f64,
    pub fall: f64,
}

impl Default for SeasonalitySpec {
    fn default() -> Self {
        Self {
            monthly: None,
            winter: 1.0,
            spring: 1.0,
            summer: 1.0,
            fall: 1.0,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AmountModel {
    pub fixed: Option<f64>,
    pub normal: Option<Vec<f64>>,
    pub uniform: Option<Vec<f64>>,
    pub lognormal: Option<Vec<f64>>,
    pub lognormal_dollars: Option<Vec<f64>>,
    pub triangular: Option<Vec<f64>>,
    pub choice: Option<Vec<Vec<f64>>>,
    pub gas_estimate: Option<GasEstimate>,
    pub grocery_estimate: Option<GroceryEstimate>,
    pub hourly_pay: Option<HourlyPayEstimate>,
    pub percent_of_flow: Option<PercentOfFlowSpec>,
    pub percent_of_account: Option<PercentOfAccountSpec>,
    pub min_amount: Option<f64>,
    pub max_amount: Option<f64>,
    pub round_to: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FlowStepModel {
    pub start: NaiveDate,
    #[serde(default)]
    pub end: Option<NaiveDate>,
    pub amount: AmountModel,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct FlowModel {
    pub name: String,
    #[serde(rename = "type")]
    pub flow_type: String,
    pub schedule: ScheduleModel,
    pub amount: AmountModel,
    #[serde(rename = "from")]
    pub from_account: Option<String>,
    #[serde(rename = "to")]
    pub to_account: Option<String>,
    pub category: Option<String>,
    pub tags: Vec<String>,
    pub skip_prob: Option<f64>,
    pub enabled: bool,
    pub share_fraction: f64,
    pub inflation_adjusted: bool,
    pub annual_escalation_rate: f64,
    pub escalation_mode: String,
    pub seasonality: Option<SeasonalitySpec>,
    pub steps: Vec<FlowStepModel>,
    pub date_range_total: bool,
    pub employer_match_multiplier: f64,
    pub employer_match_cap_per_event: Option<f64>,
}

impl Default for FlowModel {
    fn default() -> Self {
        Self {
            name: String::new(),
            flow_type: "expense".to_string(),
            schedule: ScheduleModel::default(),
            amount: AmountModel::default(),
            from_account: None,
            to_account: None,
            category: None,
            tags: Vec::new(),
            skip_prob: Some(0.0),
            enabled: true,
            share_fraction: 1.0,
            inflation_adjusted: false,
            annual_escalation_rate: 0.0,
            escalation_mode: "anniversary".to_string(),
            seasonality: None,
            steps: Vec::new(),
            date_range_total: false,
            employer_match_multiplier: 0.0,
            employer_match_cap_per_event: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutoTransferModel {
    #[serde(rename = "from")]
    pub from_account: String,
    #[serde(rename = "to")]
    pub to_account: String,
    #[serde(default)]
    pub minimum_balance: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaxBracket {
    pub rate: f64,
    pub threshold: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct TaxConfigModel {
    pub enabled: bool,
    pub filing_status: FilingStatus,
    pub tax_year: Option<i32>,
    pub standard_deduction: Option<f64>,
    pub salt_cap: Option<f64>,
    pub federal_brackets: Option<Vec<TaxBracket>>,
    pub ltcg_brackets: Option<Vec<TaxBracket>>,
    pub state: Option<String>,
    pub state_flat_rate: f64,
    pub state_brackets: Option<Vec<TaxBracket>>,
    pub ss_wage_base: Option<f64>,
    pub additional_medicare_threshold: f64,
    pub april_true_up: bool,
    pub index_tax_brackets: bool,
    pub settlement_account: String,
}

impl Default for TaxConfigModel {
    fn default() -> Self {
        Self {
            enabled: false,
            filing_status: FilingStatus::Single,
            tax_year: None,
            standard_deduction: None,
            salt_cap: None,
            federal_brackets: None,
            ltcg_brackets: None,
            state: None,
            state_flat_rate: 0.0,
            state_brackets: None,
            ss_wage_base: None,
            additional_medicare_threshold: 200_000.0,
            april_true_up: true,
            index_tax_brackets: true,
            settlement_account: "checking".to_string(),
        }
    }
}

impl TaxConfigModel {
    /// Populate omitted federal, wage base, and state brackets from tax tables.
    pub fn normalize(&mut self, start_year: i32) {
        let resolved_year = self.tax_year.unwrap_or_else(|| {
            if start_year <= 2025 {
                2025
            } else {
                default_tax_year()
            }
        });
        self.tax_year = Some(resolved_year);
        let table = get_table(resolved_year);

        if self.federal_brackets.is_none() {
            let pairs = table.ordinary_brackets(self.filing_status);
            self.federal_brackets = Some(pairs.into_iter().map(|(rate, threshold)| TaxBracket { rate, threshold }).collect());
        }
        if self.ltcg_brackets.is_none() {
            let pairs = table.ltcg_brackets(self.filing_status);
            self.ltcg_brackets = Some(pairs.into_iter().map(|(rate, threshold)| TaxBracket { rate, threshold }).collect());
        }
        if self.ss_wage_base.is_none() {
            self.ss_wage_base = Some(table.ss_wage_base as f64);
        }
        if let Some(code) = self.state.clone() {
            if let Some((preset, brackets)) = get_state_brackets(&code, self.filing_status) {
                self.state = Some(preset.code.to_string());
                if self.state_brackets.is_none() {
                    self.state_brackets = Some(
                        brackets
                            .into_iter()
                            .map(|(rate, threshold)| TaxBracket { rate, threshold })
                            .collect(),
                    );
                }
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SocialSecurityModel {
    pub enabled: bool,
    pub start_date: NaiveDate,
    pub monthly_benefit: f64,
    pub annual_cola: f64,
    pub to_account: String,
    pub taxable_pct: f64,
}

impl Default for SocialSecurityModel {
    fn default() -> Self {
        Self {
            enabled: false,
            start_date: NaiveDate::from_ymd_opt(2050, 1, 1).expect("valid date"),
            monthly_benefit: 0.0,
            annual_cola: 0.025,
            to_account: "checking".to_string(),
            taxable_pct: 0.85,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SalaryStepModel {
    pub start: NaiveDate,
    pub annual_salary: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct BonusSpec {
    pub name: String,
    pub enabled: bool,
    pub schedule: ScheduleModel,
    pub gross_amount: Option<AmountModel>,
    pub target_pct_of_salary: Option<f64>,
    pub multiplier: Option<AmountModel>,
    pub supplemental_federal_rate: f64,
    pub apply_401k: bool,
}

impl Default for BonusSpec {
    fn default() -> Self {
        Self {
            name: String::new(),
            enabled: true,
            schedule: ScheduleModel::default(),
            gross_amount: None,
            target_pct_of_salary: None,
            multiplier: None,
            supplemental_federal_rate: 0.22,
            apply_401k: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MatchTier {
    pub match_rate: f64,
    pub band_pct: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct VestingSpec {
    pub kind: String,
    pub hire_date: Option<NaiveDate>,
    pub cliff_months: i32,
    pub graded_schedule: HashMap<i32, f64>,
}

impl Default for VestingSpec {
    fn default() -> Self {
        Self {
            kind: "immediate".to_string(),
            hire_date: None,
            cliff_months: 0,
            graded_schedule: HashMap::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct EmployerMatchSpec {
    pub enabled: bool,
    pub match_rate: f64,
    pub up_to_pct: f64,
    pub tiers: Vec<MatchTier>,
    pub employer_fixed_pct: f64,
    pub annual_true_up: bool,
    pub to_account: String,
    pub vesting: Option<VestingSpec>,
}

impl Default for EmployerMatchSpec {
    fn default() -> Self {
        Self {
            enabled: true,
            match_rate: 1.0,
            up_to_pct: 0.0,
            tiers: Vec::new(),
            employer_fixed_pct: 0.0,
            annual_true_up: false,
            to_account: "traditional_401k".to_string(),
            vesting: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Retirement401kSpec {
    pub enabled: bool,
    pub traditional_pct: f64,
    pub roth_pct: f64,
    pub after_tax_roth_pct: f64,
    pub traditional_fixed: f64,
    pub roth_fixed: f64,
    pub auto_escalate_pct_per_year: f64,
    pub auto_escalate_max_pct: f64,
    pub traditional_account: Option<String>,
    pub roth_account: Option<String>,
    pub employer_match: Option<EmployerMatchSpec>,
    pub annual_employee_limit: Option<f64>,
    pub catch_up_limit: f64,
    pub annual_total_limit: Option<f64>,
}

impl Default for Retirement401kSpec {
    fn default() -> Self {
        Self {
            enabled: true,
            traditional_pct: 0.0,
            roth_pct: 0.0,
            after_tax_roth_pct: 0.0,
            traditional_fixed: 0.0,
            roth_fixed: 0.0,
            auto_escalate_pct_per_year: 0.0,
            auto_escalate_max_pct: 1.0,
            traditional_account: Some("traditional_401k".to_string()),
            roth_account: None,
            employer_match: None,
            annual_employee_limit: None,
            catch_up_limit: 0.0,
            annual_total_limit: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct FSASpec {
    pub enabled: bool,
    pub to_account: String,
    pub annual_contribution: f64,
}

impl Default for FSASpec {
    fn default() -> Self {
        Self {
            enabled: true,
            to_account: "fsa".to_string(),
            annual_contribution: 0.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct HSASpec {
    pub enabled: bool,
    pub to_account: String,
    pub employee_per_period: f64,
    pub employee_pct: f64,
    pub employer_per_period: f64,
    pub employer_annual_seed: f64,
    pub annual_limit: Option<f64>,
}

impl Default for HSASpec {
    fn default() -> Self {
        Self {
            enabled: true,
            to_account: "hsa".to_string(),
            employee_per_period: 0.0,
            employee_pct: 0.0,
            employer_per_period: 0.0,
            employer_annual_seed: 0.0,
            annual_limit: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ESPPSpec {
    pub enabled: bool,
    pub contribution_pct: f64,
    pub discount_pct: f64,
    pub purchase_months: Vec<i32>,
    pub annual_irs_limit: f64,
    pub to_account: String,
}

impl Default for ESPPSpec {
    fn default() -> Self {
        Self {
            enabled: false,
            contribution_pct: 0.0,
            discount_pct: 0.15,
            purchase_months: vec![6, 12],
            annual_irs_limit: 25_000.0,
            to_account: "brokerage".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct WithholdingSpec {
    pub mode: String,
    pub effective_federal_rate: f64,
    pub effective_state_rate: f64,
    pub local_tax_rate: f64,
    pub include_fica: bool,
}

impl Default for WithholdingSpec {
    fn default() -> Self {
        Self {
            mode: "brackets".to_string(),
            effective_federal_rate: 0.0,
            effective_state_rate: 0.0,
            local_tax_rate: 0.0,
            include_fica: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct DirectDepositSplit {
    pub to: String,
    pub fixed: Option<f64>,
    pub pct: Option<f64>,
    pub remainder: bool,
}

impl Default for DirectDepositSplit {
    fn default() -> Self {
        Self {
            to: "checking".to_string(),
            fixed: None,
            pct: None,
            remainder: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PaycheckModel {
    pub name: String,
    pub enabled: bool,
    pub schedule: ScheduleModel,
    pub annual_salary: Option<f64>,
    pub gross_per_period: Option<AmountModel>,
    pub hourly_pay: Option<HourlyPayEstimate>,
    pub pay_periods_per_year: Option<i32>,
    pub annual_raise_pct: f64,
    pub raise_month: i32,
    pub raise_day: i32,
    pub salary_steps: Vec<SalaryStepModel>,
    pub bonuses: Vec<BonusSpec>,
    pub retirement_401k: Option<Retirement401kSpec>,
    pub hsa: Option<HSASpec>,
    pub fsa: Option<FSASpec>,
    pub pretax_deductions_per_period: f64,
    pub posttax_deductions_per_period: f64,
    pub espp: Option<ESPPSpec>,
    pub withholding: WithholdingSpec,
    pub direct_deposit: Vec<DirectDepositSplit>,
    pub tags: Vec<String>,
}

impl Default for PaycheckModel {
    fn default() -> Self {
        Self {
            name: String::new(),
            enabled: true,
            schedule: ScheduleModel::default(),
            annual_salary: None,
            gross_per_period: None,
            hourly_pay: None,
            pay_periods_per_year: None,
            annual_raise_pct: 0.0,
            raise_month: 1,
            raise_day: 1,
            salary_steps: Vec::new(),
            bonuses: Vec::new(),
            retirement_401k: None,
            hsa: None,
            fsa: None,
            pretax_deductions_per_period: 0.0,
            posttax_deductions_per_period: 0.0,
            espp: None,
            withholding: WithholdingSpec::default(),
            direct_deposit: Vec::new(),
            tags: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct RSUGrantModel {
    pub name: String,
    pub enabled: bool,
    pub schedule: ScheduleModel,
    pub gross_vest_amount: Option<AmountModel>,
    pub shares_per_vest: Option<f64>,
    pub initial_share_price: Option<f64>,
    pub growth_rate: f64,
    pub withhold_tax_rate: f64,
    pub to_account: String,
    pub auto_sell_to_account: Option<String>,
}

impl Default for RSUGrantModel {
    fn default() -> Self {
        Self {
            name: String::new(),
            enabled: true,
            schedule: ScheduleModel::default(),
            gross_vest_amount: None,
            shares_per_vest: None,
            initial_share_price: None,
            growth_rate: 0.0,
            withhold_tax_rate: 0.3,
            to_account: "brokerage".to_string(),
            auto_sell_to_account: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SweepAllocation {
    pub to_account: String,
    pub weight: f64,
    pub respect_annual_limit: bool,
    pub overflow_to_account: Option<String>,
}

impl Default for SweepAllocation {
    fn default() -> Self {
        Self {
            to_account: String::new(),
            weight: 1.0,
            respect_annual_limit: true,
            overflow_to_account: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PolicyModel {
    pub name: String,
    pub kind: String,
    pub enabled: bool,
    pub start: Option<NaiveDate>,
    pub end: Option<NaiveDate>,
    pub priority: i32,
    pub schedule: Option<ScheduleModel>,
    pub to_account: Option<String>,
    pub from_account: Option<String>,
    pub from_accounts: Vec<String>,
    pub minimum_balance: f64,
    pub restore_to_balance: Option<f64>,
    pub trigger_tag: String,
    pub pct_of_inflow: Option<f64>,
    pub fixed_amount: Option<f64>,
    pub respect_annual_limit: bool,
    pub overflow_to_account: Option<String>,
    pub keep_checking_buffer: f64,
    pub conversion_amount: Option<f64>,
    pub seasoning_years: i32,
    pub target_balance: Option<f64>,
    pub target_months_expenses: Option<f64>,
    pub threshold: f64,
    pub keep_buffer: f64,
    pub allocations: Vec<SweepAllocation>,
    pub strategy: String,
    pub target_accounts: Vec<String>,
    pub extra_payment: f64,
    pub total_monthly_budget: Option<f64>,
    pub target_weights: HashMap<String, f64>,
    pub drift_band: f64,
    pub target_checking_balance: Option<f64>,
    pub fixed_withdrawal: Option<f64>,
    pub swr_annual_pct: Option<f64>,
    pub withdrawal_order: Option<Vec<String>>,
    pub pretax_gross_up_rate: f64,
    pub target_flows: Vec<String>,
    pub lookahead_days: i32,
    pub after_tax_source_account: Option<String>,
    pub roth_target_account: Option<String>,
    pub annual_contribution_limit: Option<f64>,
}

impl Default for PolicyModel {
    fn default() -> Self {
        Self {
            name: String::new(),
            kind: "shortfall_cover".to_string(),
            enabled: true,
            start: None,
            end: None,
            priority: 100,
            schedule: None,
            to_account: None,
            from_account: None,
            from_accounts: Vec::new(),
            minimum_balance: 0.0,
            restore_to_balance: None,
            trigger_tag: "payday".to_string(),
            pct_of_inflow: None,
            fixed_amount: None,
            respect_annual_limit: true,
            overflow_to_account: None,
            keep_checking_buffer: 2000.0,
            conversion_amount: None,
            seasoning_years: 5,
            target_balance: None,
            target_months_expenses: None,
            threshold: 5000.0,
            keep_buffer: 3000.0,
            allocations: Vec::new(),
            strategy: "avalanche".to_string(),
            target_accounts: Vec::new(),
            extra_payment: 0.0,
            total_monthly_budget: None,
            target_weights: HashMap::new(),
            drift_band: 0.05,
            target_checking_balance: None,
            fixed_withdrawal: None,
            swr_annual_pct: None,
            withdrawal_order: None,
            pretax_gross_up_rate: 0.15,
            target_flows: Vec::new(),
            lookahead_days: 365,
            after_tax_source_account: None,
            roth_target_account: None,
            annual_contribution_limit: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct OneTimeChargeSpec {
    pub name: Option<String>,
    #[serde(rename = "type")]
    pub charge_type: String,
    pub amount: AmountModel,
    pub from_account: Option<String>,
    pub to_account: Option<String>,
    pub category: String,
}

impl Default for OneTimeChargeSpec {
    fn default() -> Self {
        Self {
            name: None,
            charge_type: "expense".to_string(),
            amount: AmountModel::default(),
            from_account: None,
            to_account: None,
            category: "events".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RefinanceSpec {
    pub loan_account: String,
    pub new_apr: f64,
    pub new_term_months: i32,
    #[serde(default)]
    pub closing_cost: f64,
    #[serde(default = "default_checking_name")]
    pub closing_cost_from_account: String,
}

fn default_checking_name() -> String {
    "checking".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct EventModel {
    pub name: String,
    pub enabled: bool,
    pub date: Option<NaiveDate>,
    pub end_date: Option<NaiveDate>,
    pub enable_flows: Vec<String>,
    pub disable_flows: Vec<String>,
    pub enable_paychecks: Vec<String>,
    pub disable_paychecks: Vec<String>,
    pub terminate_job: Option<String>,
    pub set_flow_amount: HashMap<String, AmountModel>,
    pub one_time_flow: Option<OneTimeChargeSpec>,
    pub open_account: IndexMap<String, AccountModel>,
    pub refinance_loan: Option<RefinanceSpec>,
    pub start: Option<NaiveDate>,
    pub end: Option<NaiveDate>,
    pub poisson_per_year: Option<f64>,
    pub amount: Option<AmountModel>,
    #[serde(rename = "type")]
    pub event_type: String,
    pub account: Option<String>,
    pub category: String,
    pub cooldown_days: i32,
    pub insurance_deductible: Option<f64>,
    pub insurance_coinsurance_pct: f64,
    pub insurance_oop_max: Option<f64>,
}

impl Default for EventModel {
    fn default() -> Self {
        Self {
            name: String::new(),
            enabled: true,
            date: None,
            end_date: None,
            enable_flows: Vec::new(),
            disable_flows: Vec::new(),
            enable_paychecks: Vec::new(),
            disable_paychecks: Vec::new(),
            terminate_job: None,
            set_flow_amount: HashMap::new(),
            one_time_flow: None,
            open_account: IndexMap::new(),
            refinance_loan: None,
            start: None,
            end: None,
            poisson_per_year: None,
            amount: None,
            event_type: "expense".to_string(),
            account: None,
            category: "shocks".to_string(),
            cooldown_days: 0,
            insurance_deductible: None,
            insurance_coinsurance_pct: 0.2,
            insurance_oop_max: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct GoalModel {
    pub name: String,
    pub kind: String,
    pub target_amount: f64,
    pub account: Option<String>,
    pub target_date: Option<NaiveDate>,
    pub swr: f64,
    pub retirement_age_years_away: Option<f64>,
    pub real_return_assumption: f64,
}

impl Default for GoalModel {
    fn default() -> Self {
        Self {
            name: String::new(),
            kind: "net_worth".to_string(),
            target_amount: 0.0,
            account: None,
            target_date: None,
            swr: 0.04,
            retirement_age_years_away: None,
            real_return_assumption: 0.05,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ScenarioModel {
    pub start: NaiveDate,
    pub birth_date: Option<NaiveDate>,
    pub rmd_enabled: bool,
    pub rmd_target_account: String,
    pub days: Option<i32>,
    pub end: Option<NaiveDate>,
    pub seed: Option<i64>,
    pub include: Vec<String>,
    pub exclude: Vec<String>,
    pub accounts: IndexMap<String, AccountModel>,
    pub flows: Vec<FlowModel>,
    pub auto_transfers: Vec<AutoTransferModel>,
    pub inflation: InflationModel,
    pub taxes: Option<TaxConfigModel>,
    pub social_security: Option<SocialSecurityModel>,
    pub paychecks: Vec<PaycheckModel>,
    pub rsu_grants: Vec<RSUGrantModel>,
    pub policies: Vec<PolicyModel>,
    pub events: Vec<EventModel>,
    pub goals: Vec<GoalModel>,
}

impl Default for ScenarioModel {
    fn default() -> Self {
        Self {
            start: NaiveDate::from_ymd_opt(2026, 1, 1).expect("valid date"),
            birth_date: None,
            rmd_enabled: false,
            rmd_target_account: "checking".to_string(),
            days: Some(365),
            end: None,
            seed: Some(42),
            include: Vec::new(),
            exclude: Vec::new(),
            accounts: IndexMap::new(),
            flows: Vec::new(),
            auto_transfers: Vec::new(),
            inflation: InflationModel::default(),
            taxes: None,
            social_security: None,
            paychecks: Vec::new(),
            rsu_grants: Vec::new(),
            policies: Vec::new(),
            events: Vec::new(),
            goals: Vec::new(),
        }
    }
}

impl ScenarioModel {
    /// Normalize horizon, apply tax year defaults, and validate referential integrity.
    pub fn normalize_and_validate(&mut self) -> Result<(), String> {
        if self.days.is_none() && self.end.is_none() {
            return Err("At least one of 'days' or 'end' must be provided.".to_string());
        }
        if self.days.is_none() {
            if let Some(end_d) = self.end {
                let count = (end_d - self.start).num_days() + 1;
                if count < 1 {
                    return Err(format!("end date {end_d} must be on or after start date {}", self.start));
                }
                self.days = Some(count as i32);
            }
        } else if self.end.is_none() {
            if let Some(d) = self.days {
                if d < 1 {
                    return Err(format!("days must be >= 1, got {d}"));
                }
                self.end = Some(self.start + Duration::days((d - 1) as i64));
            }
        } else if let (Some(d), Some(end_d)) = (self.days, self.end) {
            let expected = (end_d - self.start).num_days() + 1;
            if expected < 1 {
                return Err(format!("end date {end_d} must be on or after start date {}", self.start));
            }
            if i64::from(d) != expected {
                return Err(format!("days ({d}) does not match start-to-end span ({expected})"));
            }
        }

        let resolved_year = self.taxes.as_ref().and_then(|t| t.tax_year).unwrap_or_else(|| {
            if chrono::Datelike::year(&self.start) <= 2025 {
                2025
            } else {
                default_tax_year()
            }
        });
        if let Some(taxes) = self.taxes.as_mut() {
            taxes.normalize(chrono::Datelike::year(&self.start));
        }
        let year_table = get_table(resolved_year);
        for paycheck in &mut self.paychecks {
            if let Some(ret) = paycheck.retirement_401k.as_mut() {
                if ret.annual_employee_limit.is_none() {
                    ret.annual_employee_limit = Some(year_table.limit_401k_elective as f64);
                }
                if ret.annual_total_limit.is_none() {
                    ret.annual_total_limit = Some(year_table.limit_401k_total as f64);
                }
            }
            if let Some(hsa) = paycheck.hsa.as_mut() {
                if hsa.annual_limit.is_none() {
                    hsa.annual_limit = Some(year_table.hsa_limit_self as f64);
                }
            }
        }

        let mut known_accounts: HashSet<String> = self.accounts.keys().cloned().collect();
        for ev in &self.events {
            for k in ev.open_account.keys() {
                known_accounts.insert(k.clone());
            }
        }
        let ensure_known = |entity_type: &str, entity_name: &str, field_name: &str, target: &str| -> Result<(), String> {
            if !known_accounts.contains(target) {
                return Err(format!("{entity_type} '{entity_name}' references non-existent target in '{field_name}'"));
            }
            Ok(())
        };
        let check = |entity_type: &str, entity_name: &str, field_name: &str, acc: &Option<String>| -> Result<(), String> {
            if let Some(name) = acc {
                ensure_known(entity_type, entity_name, field_name, name)?;
            }
            Ok(())
        };

        for flow in &self.flows {
            check("flow", &flow.name, "from", &flow.from_account)?;
            check("flow", &flow.name, "to", &flow.to_account)?;
        }
        for (idx, tr) in self.auto_transfers.iter().enumerate() {
            let label = format!("#{idx}");
            ensure_known("auto_transfer", &label, "from", &tr.from_account)?;
            ensure_known("auto_transfer", &label, "to", &tr.to_account)?;
        }
        for pc in &self.paychecks {
            for dd in &pc.direct_deposit {
                ensure_known("paycheck", &pc.name, "direct_deposit.to", &dd.to)?;
            }
            if let Some(fsa) = &pc.fsa {
                ensure_known("paycheck", &pc.name, "fsa.to", &fsa.to_account)?;
            }
            if let Some(hsa) = &pc.hsa {
                ensure_known("paycheck", &pc.name, "hsa.to", &hsa.to_account)?;
            }
            if let Some(ret) = &pc.retirement_401k {
                check("paycheck", &pc.name, "retirement_401k.traditional", &ret.traditional_account)?;
                check("paycheck", &pc.name, "retirement_401k.roth", &ret.roth_account)?;
                if let Some(m) = &ret.employer_match {
                    ensure_known("paycheck", &pc.name, "retirement_401k.employer_match.to", &m.to_account)?;
                }
            }
            if let Some(espp) = &pc.espp {
                ensure_known("paycheck", &pc.name, "espp.to", &espp.to_account)?;
            }
        }
        for rsu in &self.rsu_grants {
            ensure_known("rsu_grant", &rsu.name, "to", &rsu.to_account)?;
        }
        for pol in &self.policies {
            check("policy", &pol.name, "to", &pol.to_account)?;
            check("policy", &pol.name, "from", &pol.from_account)?;
            for acc in &pol.from_accounts {
                ensure_known("policy", &pol.name, "from_accounts", acc)?;
            }
            for acc in &pol.target_accounts {
                ensure_known("policy", &pol.name, "target_accounts", acc)?;
            }
            for alloc in &pol.allocations {
                ensure_known("policy", &pol.name, "allocations.to", &alloc.to_account)?;
                check("policy", &pol.name, "allocations.overflow_to", &alloc.overflow_to_account)?;
            }
            check("policy", &pol.name, "overflow_to", &pol.overflow_to_account)?;
            if let Some(wo) = &pol.withdrawal_order {
                for acc in wo {
                    ensure_known("policy", &pol.name, "withdrawal_order", acc)?;
                }
            }
            if pol.kind == "mega_backdoor_roth" {
                check("policy", &pol.name, "after_tax_source", &pol.after_tax_source_account)?;
                check("policy", &pol.name, "roth_target", &pol.roth_target_account)?;
            }
        }
        if let Some(taxes) = &self.taxes {
            ensure_known("taxes", "taxes", "settlement_account", &taxes.settlement_account)?;
        }
        if self.rmd_enabled {
            ensure_known("scenario", "rmd", "rmd_target_account", &self.rmd_target_account)?;
        }
        for goal in &self.goals {
            if goal.kind == "account_balance" {
                check("goal", &goal.name, "account", &goal.account)?;
            }
        }
        Ok(())
    }
}

/// Apply key.path=yaml_value CLI overrides onto a serde_yaml_ng Value tree.
pub fn apply_cli_overrides(root: &mut serde_yaml_ng::Value, overrides: &[String]) -> Result<(), String> {
    for raw in overrides {
        let Some((key_path, val_str)) = raw.split_once('=') else {
            return Err(format!("Invalid override '{raw}'; expected key=value"));
        };
        let parsed: serde_yaml_ng::Value =
            serde_yaml_ng::from_str(val_str).map_err(|e| format!("Invalid YAML value in override '{raw}': {e}"))?;
        let tokens: Vec<&str> = key_path.split('.').collect();
        if tokens.is_empty() {
            continue;
        }
        let mut cursor = &mut *root;
        for token in &tokens[..tokens.len() - 1] {
            cursor = match cursor {
                serde_yaml_ng::Value::Mapping(map) => {
                    let key = serde_yaml_ng::Value::String((*token).to_string());
                    if !map.contains_key(&key) {
                        map.insert(key.clone(), serde_yaml_ng::Value::Mapping(serde_yaml_ng::Mapping::new()));
                    }
                    map.get_mut(&key).expect("key inserted")
                }
                serde_yaml_ng::Value::Sequence(seq) => {
                    if let Ok(idx) = token.parse::<usize>() {
                        seq.get_mut(idx)
                            .ok_or_else(|| format!("Index {idx} out of range for '{key_path}'"))?
                    } else {
                        let pos = seq
                            .iter()
                            .position(|item| {
                                item.as_mapping()
                                    .and_then(|m| m.get(serde_yaml_ng::Value::String("name".to_string())))
                                    .and_then(|v| v.as_str())
                                    == Some(*token)
                            })
                            .ok_or_else(|| format!("Item with name '{token}' not found in list"))?;
                        &mut seq[pos]
                    }
                }
                _ => return Err(format!("Cannot traverse into scalar node at '{token}'")),
            };
        }

        let final_tok = tokens[tokens.len() - 1];
        match cursor {
            serde_yaml_ng::Value::Mapping(map) => {
                map.insert(serde_yaml_ng::Value::String(final_tok.to_string()), parsed);
            }
            serde_yaml_ng::Value::Sequence(seq) => {
                let idx = final_tok
                    .parse::<usize>()
                    .map_err(|_| format!("Cannot set non-numeric index '{final_tok}' on list"))?;
                if idx >= seq.len() {
                    return Err(format!("Index {idx} out of range"));
                }
                seq[idx] = parsed;
            }
            _ => return Err(format!("Cannot set '{final_tok}' on scalar node")),
        }
    }
    Ok(())
}

/// Embedded YAML modules matching `defaults/*.yaml`.
pub fn embedded_default_yaml(name: &str) -> Option<&'static str> {
    let norm = name.trim().replace('\\', "/");
    match norm.as_str() {
        "defaults/debt.yaml" | "debt.yaml" => Some(include_str!("../../../defaults/debt.yaml")),
        "defaults/food.yaml" | "food.yaml" => Some(include_str!("../../../defaults/food.yaml")),
        "defaults/health.yaml" | "health.yaml" => Some(include_str!("../../../defaults/health.yaml")),
        "defaults/housing.yaml" | "housing.yaml" => Some(include_str!("../../../defaults/housing.yaml")),
        "defaults/income.yaml" | "income.yaml" => Some(include_str!("../../../defaults/income.yaml")),
        "defaults/lifestyle.yaml" | "lifestyle.yaml" => Some(include_str!("../../../defaults/lifestyle.yaml")),
        "defaults/retirement_401k.yaml" | "retirement_401k.yaml" => Some(include_str!("../../../defaults/retirement_401k.yaml")),
        "defaults/shocks.yaml" | "shocks.yaml" => Some(include_str!("../../../defaults/shocks.yaml")),
        "defaults/subscriptions.yaml" | "subscriptions.yaml" => Some(include_str!("../../../defaults/subscriptions.yaml")),
        "defaults/transport.yaml" | "transport.yaml" => Some(include_str!("../../../defaults/transport.yaml")),
        _ => None,
    }
}

/// Embedded scenario YAML matching `scenarios/*.yaml`.
pub fn embedded_scenario_yaml(name: &str) -> Option<&'static str> {
    let norm = name.trim().rsplit(['/', '\\']).next()?;
    match norm {
        "example_401k_match.yaml" => Some(include_str!("../../../scenarios/example_401k_match.yaml")),
        "example_credit_and_hysa.yaml" => Some(include_str!("../../../scenarios/example_credit_and_hysa.yaml")),
        "example_debt_payoff.yaml" => Some(include_str!("../../../scenarios/example_debt_payoff.yaml")),
        "example_fire_lifecycle.yaml" => Some(include_str!("../../../scenarios/example_fire_lifecycle.yaml")),
        "example_mvp.yaml" => Some(include_str!("../../../scenarios/example_mvp.yaml")),
        "example_transfer.yaml" => Some(include_str!("../../../scenarios/example_transfer.yaml")),
        "template_coast_fire.yaml" => Some(include_str!("../../../scenarios/template_coast_fire.yaml")),
        "template_house_downpayment_buy.yaml" => Some(include_str!("../../../scenarios/template_house_downpayment_buy.yaml")),
        "template_house_vs_invest_rent.yaml" => Some(include_str!("../../../scenarios/template_house_vs_invest_rent.yaml")),
        "template_new_grad_payoff.yaml" => Some(include_str!("../../../scenarios/template_new_grad_payoff.yaml")),
        "template_roth_conversion_ladder.yaml" => Some(include_str!("../../../scenarios/template_roth_conversion_ladder.yaml")),
        _ => None,
    }
}

/// Human-friendly titles for bundled UI scenarios.
pub fn default_scenario_titles() -> BTreeMap<&'static str, &'static str> {
    let mut map = BTreeMap::new();
    map.insert("example_401k_match.yaml", "401(k) Match");
    map.insert("example_credit_and_hysa.yaml", "Credit Card and Savings");
    map.insert("example_debt_payoff.yaml", "Debt Payoff");
    map.insert("example_fire_lifecycle.yaml", "FIRE Lifecycle");
    map.insert("template_coast_fire.yaml", "Coast FIRE");
    map.insert("template_house_downpayment_buy.yaml", "House: Save and Buy");
    map.insert("template_house_vs_invest_rent.yaml", "House vs. Rent and Invest");
    map.insert("template_new_grad_payoff.yaml", "New Grad Debt Payoff");
    map.insert("template_roth_conversion_ladder.yaml", "Roth Conversion Ladder");
    map
}

/// List bundled public scenario filenames matching UI catalog.
pub fn list_bundled_scenarios() -> Vec<&'static str> {
    default_scenario_titles().keys().copied().collect()
}

fn merge_yaml_includes(
    mut root_val: serde_yaml_ng::Value,
    base_dir: Option<&Path>,
) -> Result<serde_yaml_ng::Value, String> {
    let map = root_val
        .as_mapping_mut()
        .ok_or_else(|| "Scenario YAML must deserialize to a mapping.".to_string())?;

    let includes: Vec<String> = map
        .get(serde_yaml_ng::Value::String("include".to_string()))
        .and_then(|v| v.as_sequence())
        .map(|seq| {
            seq.iter()
                .filter_map(|v| v.as_str().map(ToString::to_string))
                .collect()
        })
        .unwrap_or_default();
    let excludes: HashSet<String> = map
        .get(serde_yaml_ng::Value::String("exclude".to_string()))
        .and_then(|v| v.as_sequence())
        .map(|seq| {
            seq.iter()
                .filter_map(|v| v.as_str().map(ToString::to_string))
                .collect()
        })
        .unwrap_or_default();

    let mut merged_accounts = serde_yaml_ng::Mapping::new();
    let mut merged_lists: HashMap<&str, Vec<serde_yaml_ng::Value>> = HashMap::new();
    for key in ["flows", "paychecks", "rsu_grants", "policies", "events", "goals"] {
        merged_lists.insert(key, Vec::new());
    }
    let mut merged_ss: Option<serde_yaml_ng::Value> = None;

    let read_inc_yaml = |inc: &str| -> Result<serde_yaml_ng::Value, String> {
        if let Some(base) = base_dir {
            let direct = base.join(inc);
            if direct.is_file() {
                let text = std::fs::read_to_string(&direct).map_err(|e| format!("Failed reading {}: {e}", direct.display()))?;
                return serde_yaml_ng::from_str(&text).map_err(|e| format!("Invalid YAML {}: {e}", direct.display()));
            }
            let mut cur = base.to_path_buf();
            while let Some(parent) = cur.parent() {
                let cand = cur.join(inc);
                if cand.is_file() {
                    let text = std::fs::read_to_string(&cand).map_err(|e| format!("Failed reading {}: {e}", cand.display()))?;
                    return serde_yaml_ng::from_str(&text).map_err(|e| format!("Invalid YAML {}: {e}", cand.display()));
                }
                cur = parent.to_path_buf();
            }
        }
        if let Some(embedded) = embedded_default_yaml(inc) {
            return serde_yaml_ng::from_str(embedded).map_err(|e| format!("Invalid embedded YAML {inc}: {e}"));
        }
        Err(format!("Included YAML not found: {inc}"))
    };

    for inc in &includes {
        let inc_val = read_inc_yaml(inc)?;
        if let Some(inc_map) = inc_val.as_mapping() {
            if let Some(accs) = inc_map.get(serde_yaml_ng::Value::String("accounts".to_string())).and_then(|v| v.as_mapping()) {
                for (k, v) in accs {
                    merged_accounts.insert(k.clone(), v.clone());
                }
            }
            for key in ["flows", "paychecks", "rsu_grants", "policies", "events", "goals"] {
                if let Some(seq) = inc_map.get(serde_yaml_ng::Value::String(key.to_string())).and_then(|v| v.as_sequence()) {
                    merged_lists.get_mut(key).expect("key exists").extend(seq.iter().cloned());
                }
            }
            if let Some(ss) = inc_map.get(serde_yaml_ng::Value::String("social_security".to_string())) {
                merged_ss = Some(ss.clone());
            }
        }
    }

    if let Some(accs) = map.get(serde_yaml_ng::Value::String("accounts".to_string())).and_then(|v| v.as_mapping()) {
        for (k, v) in accs {
            merged_accounts.insert(k.clone(), v.clone());
        }
    }
    for key in ["flows", "paychecks", "rsu_grants", "policies", "events", "goals"] {
        if let Some(seq) = map.get(serde_yaml_ng::Value::String(key.to_string())).and_then(|v| v.as_sequence()) {
            merged_lists.get_mut(key).expect("key exists").extend(seq.iter().cloned());
        }
    }
    if let Some(ss) = map.get(serde_yaml_ng::Value::String("social_security".to_string())) {
        merged_ss = Some(ss.clone());
    }

    let mut filtered_flows = Vec::new();
    let mut seen_names: HashMap<String, usize> = HashMap::new();
    for mut item in merged_lists.remove("flows").unwrap_or_default() {
        let base_name = item
            .as_mapping()
            .and_then(|m| m.get(serde_yaml_ng::Value::String("name".to_string())))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        if excludes.contains(&base_name) {
            continue;
        }
        let count = seen_names.entry(base_name.clone()).or_insert(0);
        *count += 1;
        if *count > 1 {
            let new_name = format!("{base_name}_{count}");
            if let Some(m) = item.as_mapping_mut() {
                m.insert(serde_yaml_ng::Value::String("name".to_string()), serde_yaml_ng::Value::String(new_name));
            }
        }
        filtered_flows.push(item);
    }

    map.insert(serde_yaml_ng::Value::String("accounts".to_string()), serde_yaml_ng::Value::Mapping(merged_accounts));
    map.insert(serde_yaml_ng::Value::String("flows".to_string()), serde_yaml_ng::Value::Sequence(filtered_flows));
    for key in ["paychecks", "rsu_grants", "policies", "events", "goals"] {
        let seq = merged_lists.remove(key).unwrap_or_default();
        map.insert(serde_yaml_ng::Value::String(key.to_string()), serde_yaml_ng::Value::Sequence(seq));
    }
    if let Some(ss) = merged_ss {
        map.insert(serde_yaml_ng::Value::String("social_security".to_string()), ss);
    }

    Ok(root_val)
}

/// Parse scenario YAML string with optional include resolution, CLI overrides, and validation.
pub fn parse_scenario_yaml(
    yaml_text: &str,
    base_dir: Option<&Path>,
    overrides: Option<&[String]>,
) -> Result<ScenarioModel, String> {
    let raw: serde_yaml_ng::Value = serde_yaml_ng::from_str(yaml_text).map_err(|e| format!("YAML parse error: {e}"))?;
    let mut merged = merge_yaml_includes(raw, base_dir)?;
    if let Some(ov) = overrides {
        apply_cli_overrides(&mut merged, ov)?;
    }
    let mut scenario: ScenarioModel =
        serde_yaml_ng::from_value(merged).map_err(|e| format!("Validation error: {e}"))?;
    scenario.normalize_and_validate()?;
    Ok(scenario)
}

/// Load and parse a scenario YAML file from disk or embedded bundled assets.
pub fn load_scenario_from_path(path: &Path, overrides: Option<&[String]>) -> Result<ScenarioModel, String> {
    let raw_str = path.to_string_lossy().replace('\\', "/");
    let resolved = if path.is_file() { path } else { Path::new(&raw_str) };
    if resolved.is_file() {
        let text = std::fs::read_to_string(resolved).map_err(|e| format!("Failed reading {}: {e}", resolved.display()))?;
        return parse_scenario_yaml(&text, resolved.parent(), overrides);
    }
    if let Some(embedded) = embedded_scenario_yaml(&raw_str) {
        return parse_scenario_yaml(embedded, None, overrides);
    }
    Err(format!("Scenario file {} not found.", path.display()))
}
