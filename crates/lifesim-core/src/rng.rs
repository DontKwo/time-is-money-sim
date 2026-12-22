use rand::RngExt;
use rand::SeedableRng;
use rand_distr::{Distribution, LogNormal, Normal, Poisson};
use rand_pcg::Pcg64;
use sha2::{Digest, Sha256};

/// Seeded PCG64 pseudo-random generator wrapper for scenario components.
#[derive(Debug, Clone)]
pub struct SimRng {
    inner: Pcg64,
}

impl SimRng {
    /// Construct a deterministic RNG from a 64-bit seed.
    pub fn from_seed(seed: u64) -> Self {
        Self {
            inner: Pcg64::seed_from_u64(seed),
        }
    }

    /// Derive an isolated component RNG via SHA-256 of seed, namespace, and name.
    pub fn derive(base_seed: u64, namespace: &str, name: &str) -> Self {
        let token = format!("{base_seed}:{namespace}:{name}");
        let digest = Sha256::digest(token.as_bytes());
        let seed_u32 = u32::from_be_bytes([digest[0], digest[1], digest[2], digest[3]]);
        Self::from_seed(u64::from(seed_u32))
    }

    /// Sample a standard uniform float in [0.0, 1.0).
    pub fn random_f64(&mut self) -> f64 {
        self.inner.random::<f64>()
    }

    /// Sample uniformly over [low, high).
    pub fn uniform(&mut self, low: f64, high: f64) -> f64 {
        if high <= low {
            return low;
        }
        let u = self.random_f64();
        low + (high - low) * u
    }

    /// Sample a normal variate with mean and standard deviation.
    pub fn normal(&mut self, mean: f64, std_dev: f64) -> f64 {
        if std_dev <= 0.0 {
            return mean;
        }
        match Normal::new(mean, std_dev) {
            Ok(dist) => dist.sample(&mut self.inner),
            Err(_) => mean,
        }
    }

    /// Sample a lognormal variate given underlying normal mean and std_dev.
    pub fn lognormal(&mut self, mu_log: f64, sigma_log: f64) -> f64 {
        if sigma_log <= 0.0 {
            return mu_log.exp();
        }
        match LogNormal::new(mu_log, sigma_log) {
            Ok(dist) => dist.sample(&mut self.inner),
            Err(_) => mu_log.exp(),
        }
    }

    /// Sample from a triangular distribution defined by low, mode, and high.
    pub fn triangular(&mut self, low: f64, mode: f64, high: f64) -> f64 {
        let span = high - low;
        if span <= 0.0 {
            return low;
        }
        let clamped_mode = mode.clamp(low, high);
        let split = (clamped_mode - low) / span;
        let u = self.random_f64();
        if u <= split {
            low + (u * span * (clamped_mode - low)).sqrt()
        } else {
            high - ((1.0 - u) * span * (high - clamped_mode)).sqrt()
        }
    }

    /// Sample a Poisson integer count for lambda >= 0.
    pub fn poisson(&mut self, lambda: f64) -> u64 {
        if lambda <= 0.0 {
            return 0;
        }
        match Poisson::new(lambda) {
            Ok(dist) => dist.sample(&mut self.inner) as u64,
            Err(_) => 0,
        }
    }

    /// Pick one value from a weighted choice slice using normalized probabilities.
    pub fn weighted_choice(&mut self, pairs: &[(f64, f64)]) -> f64 {
        let total: f64 = pairs.iter().map(|(_, w)| (*w).max(0.0)).sum();
        if total <= 0.0 || pairs.is_empty() {
            return 0.0;
        }
        let mut cursor = self.random_f64() * total;
        for &(value, weight) in pairs {
            cursor -= weight.max(0.0);
            if cursor <= 0.0 {
                return value;
            }
        }
        pairs.last().map(|&(v, _)| v).unwrap_or(0.0)
    }
}
