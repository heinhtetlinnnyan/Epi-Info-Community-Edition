//! Unconditional logistic regression (Analysis LOGISTIC).
//!
//! Replaces `StatisticsRepository/EILogisticRegression.vb` and its output in
//! `EILogisticOutput.vb`: for each term the odds ratio with Wald limits, the
//! coefficient, its SE, Z and p; overall convergence, iterations, final
//! −2·log-likelihood, and score and likelihood-ratio tests against the
//! intercept-only model (df = number of terms).
//!
//! Fitted by Newton–Raphson. Difference from Epi Info: the interval uses the
//! exact normal quantile (1.959964 for 95%); CDC's `ZFROMP` is an
//! approximation.

use crate::dist::{chi2_sf, normal_quantile, normal_sf};

#[derive(Debug, Clone, PartialEq)]
pub struct Term {
    pub name: String,
    pub coef: f64,
    pub se: f64,
    pub z: f64,
    pub p: f64,
    pub odds_ratio: f64,
    pub lower: f64,
    pub upper: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LogisticFit {
    /// The predictors, then the intercept ("CONSTANT"), as Epi Info lists them.
    pub terms: Vec<Term>,
    pub converged: bool,
    pub iterations: usize,
    pub log_likelihood: f64,
    pub log_likelihood_null: f64,
    /// −2·(ℓ₀ − ℓ), df = number of predictors
    pub likelihood_ratio: (f64, f64, f64),
    /// Score (Rao) test of all predictors at the null model: (statistic, df, p)
    pub score: (f64, f64, f64),
    pub n: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub enum FitError {
    NoData,
    /// The outcome has only one value.
    OutcomeConstant,
    /// Predictors are collinear (the information matrix is singular).
    Singular,
}

impl std::fmt::Display for FitError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FitError::NoData => write!(f, "no complete records to fit"),
            FitError::OutcomeConstant => write!(f, "the outcome has only one value, so there is nothing to model"),
            FitError::Singular => write!(f, "the terms are collinear (one is a combination of others); remove one"),
        }
    }
}

impl std::error::Error for FitError {}

/// Fit `y` (0/1) on the predictors `x[i]` (one row per record, without the
/// intercept). `names` names the predictor columns.
pub fn logistic(y: &[f64], x: &[Vec<f64>], names: &[String], confidence: f64) -> Result<LogisticFit, FitError> {
    let n = y.len();
    if n == 0 {
        return Err(FitError::NoData);
    }
    let k = names.len() + 1; // + intercept (last)
    let row = |i: usize| -> Vec<f64> { x[i].iter().copied().chain(std::iter::once(1.0)).collect() };
    let ybar = y.iter().sum::<f64>() / n as f64;
    if ybar <= 0.0 || ybar >= 1.0 {
        return Err(FitError::OutcomeConstant);
    }

    let loglik = |b: &[f64]| -> f64 {
        (0..n)
            .map(|i| {
                let eta: f64 = row(i).iter().zip(b).map(|(a, c)| a * c).sum();
                // log(1 + e^eta) computed stably
                let l1p = if eta > 0.0 { eta + (-eta).exp().ln_1p() } else { eta.exp().ln_1p() };
                y[i] * eta - l1p
            })
            .sum()
    };
    // gradient and information at b
    let grad_info = |b: &[f64]| -> (Vec<f64>, Vec<Vec<f64>>) {
        let mut g = vec![0.0; k];
        let mut h = vec![vec![0.0; k]; k];
        for i in 0..n {
            let r = row(i);
            let eta: f64 = r.iter().zip(b).map(|(a, c)| a * c).sum();
            let p = 1.0 / (1.0 + (-eta).exp());
            let w = p * (1.0 - p);
            for a in 0..k {
                g[a] += r[a] * (y[i] - p);
                for c in 0..=a {
                    h[a][c] += w * r[a] * r[c];
                }
            }
        }
        for a in 0..k {
            for c in a + 1..k {
                h[a][c] = h[c][a];
            }
        }
        (g, h)
    };

    // null model: intercept only
    let mut b0 = vec![0.0; k];
    b0[k - 1] = (ybar / (1.0 - ybar)).ln();
    let ll0 = loglik(&b0);

    // True collinearity shows at the start; a matrix that only becomes
    // singular while fitting means the estimates are running off
    // (separation), reported as non-convergence.
    let (g0, h0) = grad_info(&b0);
    if invert(&h0).is_none() {
        return Err(FitError::Singular);
    }
    let mut b = b0.clone();
    let mut ll = ll0;
    let (mut converged, mut iterations) = (false, 0);
    for it in 1..=50 {
        iterations = it;
        let (g, h) = grad_info(&b);
        let Some(step) = solve(&h, &g) else { break };
        // step halving keeps the likelihood from falling
        let mut t = 1.0;
        let mut nb: Vec<f64>;
        let mut nll;
        loop {
            nb = b.iter().zip(&step).map(|(a, s)| a + t * s).collect();
            nll = loglik(&nb);
            if nll >= ll - 1e-12 || t < 1e-6 {
                break;
            }
            t /= 2.0;
        }
        // converged when no coefficient moves by more than 1e-9
        let moved = step.iter().map(|s| (t * s).abs()).fold(0.0_f64, f64::max);
        b = nb;
        ll = nll;
        if moved < 1e-9 {
            converged = true;
            break;
        }
    }
    // separation: estimates run off while the likelihood creeps up to 0
    if b.iter().any(|v| v.abs() > 25.0) {
        converged = false;
    }

    let (_, h) = grad_info(&b);
    let cov = invert(&h).unwrap_or_else(|| {
        converged = false;
        vec![vec![f64::NAN; k]; k]
    });
    let z_crit = normal_quantile(0.5 + confidence / 2.0);
    let mut terms: Vec<Term> = (0..k)
        .map(|j| {
            let se = cov[j][j].abs().sqrt();
            let z = b[j] / se;
            Term {
                name: if j == k - 1 { "CONSTANT".into() } else { names[j].clone() },
                coef: b[j],
                se,
                z,
                p: 2.0 * normal_sf(z.abs()),
                odds_ratio: b[j].exp(),
                lower: (b[j] - z_crit * se).exp(),
                upper: (b[j] + z_crit * se).exp(),
            }
        })
        .collect();
    // Epi Info prints no odds ratio for the constant.
    if let Some(c) = terms.last_mut() {
        c.odds_ratio = f64::NAN;
        c.lower = f64::NAN;
        c.upper = f64::NAN;
    }

    let df = (k - 1) as f64;
    let lr = -2.0 * (ll0 - ll);
    let score = solve(&h0, &g0).map_or(f64::NAN, |s| s.iter().zip(&g0).map(|(a, c)| a * c).sum());
    Ok(LogisticFit {
        terms,
        converged,
        iterations,
        log_likelihood: ll,
        log_likelihood_null: ll0,
        likelihood_ratio: (lr, df, chi2_sf(lr, df)),
        score: (score, df, chi2_sf(score, df)),
        n,
    })
}

/// Solve A·x = b (A symmetric positive definite) by Gaussian elimination
/// with partial pivoting; `None` if singular.
pub fn solve(a: &[Vec<f64>], b: &[f64]) -> Option<Vec<f64>> {
    let k = b.len();
    let mut m: Vec<Vec<f64>> = a.iter().zip(b).map(|(r, v)| r.iter().copied().chain([*v]).collect()).collect();
    let scale = a.iter().flatten().fold(0.0_f64, |s, v| s.max(v.abs())).max(1e-300);
    for c in 0..k {
        let p = (c..k).max_by(|&i, &j| m[i][c].abs().total_cmp(&m[j][c].abs()))?;
        if m[p][c].abs() < 1e-12 * scale {
            return None;
        }
        m.swap(c, p);
        for r in 0..k {
            if r != c {
                let f = m[r][c] / m[c][c];
                for j in c..=k {
                    m[r][j] -= f * m[c][j];
                }
            }
        }
    }
    Some((0..k).map(|i| m[i][k] / m[i][i]).collect())
}

/// Inverse of a square matrix; `None` if singular.
pub fn invert(a: &[Vec<f64>]) -> Option<Vec<Vec<f64>>> {
    let k = a.len();
    let cols: Option<Vec<Vec<f64>>> = (0..k)
        .map(|j| {
            let e: Vec<f64> = (0..k).map(|i| if i == j { 1.0 } else { 0.0 }).collect();
            solve(a, &e)
        })
        .collect();
    let cols = cols?;
    Some((0..k).map(|i| (0..k).map(|j| cols[j][i]).collect()).collect())
}
