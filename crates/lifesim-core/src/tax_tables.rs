use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// IRS federal income tax marginal rates.
pub const ORDINARY_RATES: [f64; 7] = [0.10, 0.12, 0.22, 0.24, 0.32, 0.35, 0.37];

/// Federal long-term capital gains marginal rates.
pub const LTCG_RATES: [f64; 3] = [0.0, 0.15, 0.20];

/// Filing status identifier matching IRS and state presets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum FilingStatus {
    #[default]
    Single,
    MarriedJoint,
    MarriedSeparate,
    HeadOfHousehold,
}

impl FilingStatus {
    /// Parse case-insensitive filing status label.
    pub fn from_str_opt(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "single" => Some(Self::Single),
            "married_joint" => Some(Self::MarriedJoint),
            "married_separate" => Some(Self::MarriedSeparate),
            "head_of_household" => Some(Self::HeadOfHousehold),
            _ => None,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Single => "single",
            Self::MarriedJoint => "married_joint",
            Self::MarriedSeparate => "married_separate",
            Self::HeadOfHousehold => "head_of_household",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct TaxYearTable {
    pub tax_year: i32,
    pub standard_deduction_single: i64,
    pub standard_deduction_mfj: i64,
    pub standard_deduction_mfs: i64,
    pub standard_deduction_hoh: i64,
    pub salt_cap: i64,
    pub ss_wage_base: i64,
    pub ss_bend1: i64,
    pub ss_bend2: i64,
    pub limit_401k_elective: i64,
    pub limit_401k_total: i64,
    pub hsa_limit_self: i64,
    pub hsa_limit_family: i64,
    pub ordinary_single: [i64; 7],
    pub ordinary_mfj: [i64; 7],
    pub ordinary_mfs: [i64; 7],
    pub ordinary_hoh: [i64; 7],
    pub ltcg_single: [i64; 3],
    pub ltcg_mfj: [i64; 3],
    pub ltcg_mfs: [i64; 3],
    pub ltcg_hoh: [i64; 3],
}

impl TaxYearTable {
    /// Return standard deduction dollars for filing status.
    pub fn standard_deduction(&self, status: FilingStatus) -> i64 {
        match status {
            FilingStatus::Single => self.standard_deduction_single,
            FilingStatus::MarriedJoint => self.standard_deduction_mfj,
            FilingStatus::MarriedSeparate => self.standard_deduction_mfs,
            FilingStatus::HeadOfHousehold => self.standard_deduction_hoh,
        }
    }

    /// Return SALT deduction cap dollars for filing status.
    pub fn salt_cap_for(&self, status: FilingStatus) -> i64 {
        match status {
            FilingStatus::MarriedSeparate => self.salt_cap / 2,
            _ => self.salt_cap,
        }
    }

    /// Return ordinary income floor thresholds paired with federal rates.
    pub fn ordinary_brackets(&self, status: FilingStatus) -> Vec<(f64, f64)> {
        let floors = match status {
            FilingStatus::Single => self.ordinary_single,
            FilingStatus::MarriedJoint => self.ordinary_mfj,
            FilingStatus::MarriedSeparate => self.ordinary_mfs,
            FilingStatus::HeadOfHousehold => self.ordinary_hoh,
        };
        ORDINARY_RATES.iter().zip(floors.iter()).map(|(&r, &t)| (r, t as f64)).collect()
    }

    /// Return LTCG floor thresholds paired with federal rates.
    pub fn ltcg_brackets(&self, status: FilingStatus) -> Vec<(f64, f64)> {
        let floors = match status {
            FilingStatus::Single => self.ltcg_single,
            FilingStatus::MarriedJoint => self.ltcg_mfj,
            FilingStatus::MarriedSeparate => self.ltcg_mfs,
            FilingStatus::HeadOfHousehold => self.ltcg_hoh,
        };
        LTCG_RATES.iter().zip(floors.iter()).map(|(&r, &t)| (r, t as f64)).collect()
    }
}

pub const TABLE_2025: TaxYearTable = TaxYearTable {
    tax_year: 2025,
    standard_deduction_single: 15_750,
    standard_deduction_mfj: 31_500,
    standard_deduction_mfs: 15_750,
    standard_deduction_hoh: 23_625,
    salt_cap: 40_000,
    ss_wage_base: 176_100,
    ss_bend1: 1_226,
    ss_bend2: 7_391,
    limit_401k_elective: 23_500,
    limit_401k_total: 70_000,
    hsa_limit_self: 4_300,
    hsa_limit_family: 8_550,
    ordinary_single: [0, 11_925, 48_475, 103_350, 197_300, 250_525, 626_350],
    ordinary_mfj: [0, 23_850, 96_950, 206_700, 394_600, 501_050, 751_600],
    ordinary_mfs: [0, 11_925, 48_475, 103_350, 197_300, 250_525, 375_800],
    ordinary_hoh: [0, 17_000, 64_850, 103_350, 197_300, 250_500, 626_350],
    ltcg_single: [0, 48_350, 533_400],
    ltcg_mfj: [0, 96_700, 600_050],
    ltcg_mfs: [0, 48_350, 300_000],
    ltcg_hoh: [0, 64_750, 566_700],
};

pub const TABLE_2026: TaxYearTable = TaxYearTable {
    tax_year: 2026,
    standard_deduction_single: 16_100,
    standard_deduction_mfj: 32_200,
    standard_deduction_mfs: 16_100,
    standard_deduction_hoh: 24_150,
    salt_cap: 40_400,
    ss_wage_base: 184_500,
    ss_bend1: 1_286,
    ss_bend2: 7_749,
    limit_401k_elective: 24_500,
    limit_401k_total: 72_000,
    hsa_limit_self: 4_400,
    hsa_limit_family: 8_750,
    ordinary_single: [0, 12_400, 50_400, 105_700, 201_775, 256_225, 640_600],
    ordinary_mfj: [0, 24_800, 100_800, 211_400, 403_550, 512_450, 768_700],
    ordinary_mfs: [0, 12_400, 50_400, 105_700, 201_775, 256_225, 384_350],
    ordinary_hoh: [0, 17_700, 67_450, 105_700, 201_750, 256_200, 640_600],
    ltcg_single: [0, 49_450, 545_500],
    ltcg_mfj: [0, 98_900, 613_700],
    ltcg_mfs: [0, 49_450, 306_850],
    ltcg_hoh: [0, 66_200, 579_500],
};

pub fn default_tax_year() -> i32 {
    2026
}

pub fn supported_years() -> &'static [i32] {
    &[2025, 2026]
}

/// Resolve requested or nearest supported tax year table.
pub fn get_table(tax_year: i32) -> &'static TaxYearTable {
    if tax_year <= 2025 {
        &TABLE_2025
    } else {
        &TABLE_2026
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StateTaxPreset {
    pub code: &'static str,
    pub name: &'static str,
    pub tax_year: i32,
    pub source: &'static str,
}

/// Lookup progressive state tax brackets for state code and filing status.
pub fn get_state_brackets(code: &str, status: FilingStatus) -> Option<(&'static StateTaxPreset, Vec<(f64, f64)>)> {
    let norm = code.trim().to_ascii_uppercase();
    match norm.as_str() {
        "CA" => {
            static P: StateTaxPreset = StateTaxPreset {
                code: "CA",
                name: "California",
                tax_year: 2025,
                source: "CA Franchise Tax Board (2025 progressive schedules)",
            };
            let b = match status {
                FilingStatus::Single | FilingStatus::MarriedSeparate => vec![
                    (0.01, 0.0), (0.02, 11_079.0), (0.04, 26_264.0), (0.06, 41_452.0),
                    (0.08, 57_542.0), (0.093, 72_724.0), (0.103, 371_479.0), (0.113, 445_771.0),
                    (0.123, 742_953.0),
                ],
                FilingStatus::MarriedJoint => vec![
                    (0.01, 0.0), (0.02, 22_158.0), (0.04, 52_528.0), (0.06, 82_904.0),
                    (0.08, 115_084.0), (0.093, 145_448.0), (0.103, 742_958.0), (0.113, 891_542.0),
                    (0.123, 1_485_906.0),
                ],
                FilingStatus::HeadOfHousehold => vec![
                    (0.01, 0.0), (0.02, 22_173.0), (0.04, 52_530.0), (0.06, 67_716.0),
                    (0.08, 83_805.0), (0.093, 98_990.0), (0.103, 505_208.0), (0.113, 606_251.0),
                    (0.123, 1_010_417.0),
                ],
            };
            Some((&P, b))
        }
        "TX" => {
            static P: StateTaxPreset = StateTaxPreset { code: "TX", name: "Texas", tax_year: 2026, source: "Texas Constitution (no personal income tax)" };
            Some((&P, vec![(0.0, 0.0)]))
        }
        "FL" => {
            static P: StateTaxPreset = StateTaxPreset { code: "FL", name: "Florida", tax_year: 2026, source: "Florida Department of Revenue (no personal income tax)" };
            Some((&P, vec![(0.0, 0.0)]))
        }
        "NY" => {
            static P: StateTaxPreset = StateTaxPreset { code: "NY", name: "New York", tax_year: 2026, source: "NY Dept of Taxation and Finance (IT-201 rate schedules)" };
            let b = match status {
                FilingStatus::Single | FilingStatus::MarriedSeparate => vec![
                    (0.039, 0.0), (0.044, 8_500.0), (0.0515, 11_700.0), (0.054, 13_900.0),
                    (0.055, 80_650.0), (0.0685, 215_400.0), (0.0965, 1_077_550.0),
                    (0.103, 5_000_000.0), (0.109, 25_000_000.0),
                ],
                FilingStatus::MarriedJoint => vec![
                    (0.039, 0.0), (0.044, 17_150.0), (0.0515, 23_600.0), (0.054, 27_900.0),
                    (0.055, 161_550.0), (0.0685, 323_200.0), (0.0965, 2_155_350.0),
                    (0.103, 5_000_000.0), (0.109, 25_000_000.0),
                ],
                FilingStatus::HeadOfHousehold => vec![
                    (0.039, 0.0), (0.044, 12_800.0), (0.0515, 17_650.0), (0.054, 20_900.0),
                    (0.055, 107_650.0), (0.0685, 269_300.0), (0.0965, 1_616_450.0),
                    (0.103, 5_000_000.0), (0.109, 25_000_000.0),
                ],
            };
            Some((&P, b))
        }
        "PA" => {
            static P: StateTaxPreset = StateTaxPreset { code: "PA", name: "Pennsylvania", tax_year: 2026, source: "PA Dept of Revenue (3.07% flat PIT rate)" };
            Some((&P, vec![(0.0307, 0.0)]))
        }
        "IL" => {
            static P: StateTaxPreset = StateTaxPreset { code: "IL", name: "Illinois", tax_year: 2026, source: "IL Dept of Revenue (4.95% flat individual income tax)" };
            Some((&P, vec![(0.0495, 0.0)]))
        }
        "OH" => {
            static P: StateTaxPreset = StateTaxPreset { code: "OH", name: "Ohio", tax_year: 2026, source: "OH Dept of Taxation (2025/2026 personal income tax brackets)" };
            Some((&P, vec![(0.0, 0.0), (0.0275, 26_050.0), (0.03125, 100_000.0)]))
        }
        "GA" => {
            static P: StateTaxPreset = StateTaxPreset { code: "GA", name: "Georgia", tax_year: 2025, source: "GA Dept of Revenue (HB 1015 5.19% flat rate)" };
            Some((&P, vec![(0.0519, 0.0)]))
        }
        "NC" => {
            static P: StateTaxPreset = StateTaxPreset { code: "NC", name: "North Carolina", tax_year: 2025, source: "NC Dept of Revenue (4.25% individual income tax rate)" };
            Some((&P, vec![(0.0425, 0.0)]))
        }
        "MI" => {
            static P: StateTaxPreset = StateTaxPreset { code: "MI", name: "Michigan", tax_year: 2025, source: "MI Dept of Treasury (4.25% flat individual income tax)" };
            Some((&P, vec![(0.0425, 0.0)]))
        }
        _ => None,
    }
}

/// List all supported state tax presets ordered by code.
pub fn list_state_presets() -> Vec<&'static StateTaxPreset> {
    let codes = ["CA", "FL", "GA", "IL", "MI", "NC", "NY", "OH", "PA", "TX"];
    let mut result = Vec::with_capacity(codes.len());
    for code in codes {
        if let Some((preset, _)) = get_state_brackets(code, FilingStatus::Single) {
            result.push(preset);
        }
    }
    result
}

/// Return default SALT cap for a given year.
pub fn calc_salt_cap_dollars(tax_year: i32) -> i64 {
    get_table(tax_year).salt_cap
}

/// Build tax summary metadata map for API responses.
pub fn supported_tax_metadata() -> BTreeMap<String, serde_json::Value> {
    let mut out = BTreeMap::new();
    out.insert("defaultTaxYear".to_string(), serde_json::json!(default_tax_year()));
    out.insert("supportedYears".to_string(), serde_json::json!(supported_years()));
    out
}
