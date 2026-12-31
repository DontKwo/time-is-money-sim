export interface ScenarioListItem {
  name: string;
  title: string;
  days: number;
}

export interface StatePresetMeta {
  code: string;
  name: string;
  taxYear: number;
  source: string;
}

export interface AccountModel {
  kind: string;
  balance: number;
  annual_growth_rate?: number;
  expected_return?: number | null;
  volatility?: number;
  dividend_yield?: number;
  apr?: number;
  term_months?: number | null;
  principal?: number | null;
  asset_value?: number;
  [key: string]: unknown;
}

export interface ScheduleModel {
  monthly?: number | string | Array<number | string> | null;
  biweekly?: string | null;
  weekly?: string | string[] | null;
  yearly?: { month: number; day: number | string } | null;
  once?: string | null;
  [key: string]: unknown;
}

export interface FlowModel {
  name: string;
  type: "income" | "expense" | "transfer" | string;
  enabled: boolean;
  from?: string | null;
  to?: string | null;
  category?: string | null;
  schedule: ScheduleModel;
  amount: { fixed?: number | null; [key: string]: unknown };
  [key: string]: unknown;
}

export interface PaycheckModel {
  name: string;
  enabled: boolean;
  annual_salary?: number | null;
  schedule: ScheduleModel;
  retirement_401k?: {
    enabled?: boolean;
    traditional_pct?: number;
    roth_pct?: number;
    employer_match?: { enabled?: boolean; match_rate?: number; up_to_pct?: number };
    [key: string]: unknown;
  } | null;
  [key: string]: unknown;
}

export interface EventModel {
  name: string;
  enabled: boolean;
  date?: string | null;
  one_time_flow?: { name?: string | null; type?: string; amount?: { fixed?: number | null }; [key: string]: unknown } | null;
  [key: string]: unknown;
}

export interface PolicyModel {
  name: string;
  kind: string;
  enabled: boolean;
  priority?: number;
  from_account?: string | null;
  to_account?: string | null;
  [key: string]: unknown;
}

export interface TaxConfigModel {
  enabled: boolean;
  filing_status: "single" | "married_joint" | "married_separate" | "head_of_household";
  tax_year: number;
  state?: string | null;
  state_flat_rate?: number;
  april_true_up?: boolean;
  index_tax_brackets?: boolean;
  [key: string]: unknown;
}

export interface SocialSecurityModel {
  enabled: boolean;
  start_date: string;
  monthly_benefit: number;
  annual_cola?: number;
  to_account?: string;
  [key: string]: unknown;
}

export interface ScenarioModel {
  start: string;
  days: number;
  seed: number;
  birth_date?: string | null;
  rmd_enabled?: boolean;
  rmd_target_account?: string;
  accounts: Record<string, AccountModel>;
  paychecks: PaycheckModel[];
  flows: FlowModel[];
  events: EventModel[];
  policies: PolicyModel[];
  goals: Array<{ name: string; kind: string; target_amount: number; [key: string]: unknown }>;
  taxes?: TaxConfigModel | null;
  social_security?: SocialSecurityModel | null;
  [key: string]: unknown;
}

export interface PresetDetail {
  config: ScenarioModel;
  yamlText: string;
}

export interface PresetsCatalog {
  scenarios: ScenarioListItem[];
  details: Record<string, PresetDetail>;
  statePresets: StatePresetMeta[];
  defaultTaxYear: number;
  supportedTaxYears: number[];
}

export interface AccountSeriesMeta {
  key: string;
  label: string;
  kind: string;
}

export interface DailyRecord {
  date: string;
  total_net_worth: number;
  liquid_net_worth: number;
  vested_net_worth: number;
  total_assets: number;
  total_debt: number;
  [accountKey: string]: number | string;
}

export interface LedgerRecord {
  date: string;
  flow: string;
  amount: number;
  account: string;
  balance: number;
  category: string;
  tx_kind: string;
}

export interface GoalResult {
  name: string;
  kind: string;
  target_amount: number;
  achieved: boolean;
  achieved_date: string | null;
  days_to_achieve: number | null;
  progress_pct: number;
}

export interface SimResponse {
  scenario: ScenarioModel;
  accountMeta: AccountSeriesMeta[];
  metrics: {
    net_worth?: {
      starting: number;
      ending: number;
      min: number;
      max: number;
      change: number;
      cagr: number;
      ending_liquid: number;
    };
    liquidity?: {
      lowest_checking: number;
      lowest_checking_date: string;
      days_overdrawn: number;
    };
    cashflow?: {
      total_income: number;
      total_spending: number;
      net_savings: number;
      savings_rate: number;
    };
  };
  goalResults: GoalResult[];
  dailyRecords: DailyRecord[];
  records: LedgerRecord[];
  charts: {
    balancesSvg: string;
    netWorthSvg: string;
    cashflowSvg: string;
    compoundingSvg: string;
  };
  ledgerCsv: string;
  dailyCsv: string;
}

export interface MonteCarloResponse {
  result: {
    num_runs: number;
    days: number;
    dates: string[];
    net_worth_percentiles: Record<string, number[]>;
    prob_ever_overdrawn: number;
    prob_negative_ending_net_worth: number;
    min_checking_p5: number;
    goal_stats: Array<{ name: string; prob_achieved: number; median_achieved_date: string | null }>;
  };
  svg: string;
}

export interface BacktestResponse {
  result: {
    stock_weight: number;
    horizon_years: number;
    total_cohorts: number;
    successful_cohorts: number;
    success_rate: number;
    data_source: string;
    p10_ending_nw: number;
    median_ending_nw: number;
    p90_ending_nw: number;
    worst_year: number;
    worst_ending_nw: number;
    best_year: number;
    best_ending_nw: number;
  };
}

export interface CrisisResponse {
  summary: {
    crisis_type: string;
    days_simulated: number;
    start_net_worth: number;
    end_net_worth: number;
    max_drawdown_pct: number;
    is_bankrupt: boolean;
  };
}

export interface SensitivityResponse {
  result: {
    baseline_ending_nw: number;
    table: Array<{
      lever: string;
      category: string;
      low_ending_nw: number;
      high_ending_nw: number;
      spread: number;
    }>;
  };
  svg: string;
}

export interface CompareResponse {
  result: {
    baseline_name: string;
    table: Array<{
      scenario: string;
      ending_net_worth: number;
      delta_vs_baseline: number;
      lowest_checking: number;
      fi_date: string;
    }>;
  };
  svg: string;
}

export interface DisplayPrefs {
  symbol: string;
  locale: string;
}

export interface SavedScenarioEntry {
  id: string;
  name: string;
  updatedAt: string;
  scenario: ScenarioModel;
}
