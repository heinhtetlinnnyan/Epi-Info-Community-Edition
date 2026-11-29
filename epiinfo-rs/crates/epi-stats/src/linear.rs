//! Linear regression by least squares (Analysis REGRESS).
//!
//! Replaces `StatisticsRepository/EILinearRegression.vb`: for each term the
//! coefficient with confidence limits, its SE, the F-test (= t², 1 and
//! residual df) and p; r²; the analysis-of-variance table; and with a single
//! predictor, Pearson's and Spearman's correlation with t-tests.
//!
//! Solved by Householder QR rather than CDC's normal equations, which lose
//! precision when terms are nearly collinear. The limits use the t quantile
//! with the residual df (as R's `confint`).

use crate::dist::{f_upper, t_quantile_upper, t_two_sided};

#[derive(Debug, Clone, PartialEq)]
pub struct LinearTerm {
    pub name: String,
    pub coef: f64,
    pub lower: f64,
    pub upper: f64,
    pub se: f64,
    /// (coef / se)²
    pub f: f64,
    pub p: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Correlation {
    pub r: f64,
    pub t: f64,
    pub p: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LinearFit {
    /// The predictors, then "CONSTANT".
    pub terms: Vec<LinearTerm>,
    pub r_squared: f64,
    pub regression_df: f64,
    pub regression_ss: f64,
    pub regression_ms: f64,
    pub f: f64,
    pub f_p: f64,
    pub residual_df: f64,
    pub residual_ss: f64,
    pub residual_ms: f64,
    pub total_df: f64,
    pub total_ss: f64,
    /// With one predictor: Pearson's r (signed) and Spearman's rho.
    pub pearson: Option<Correlation>,
    pub spearman: Option<Correlation>,
    pub n: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub enum LinearError {
    /// Fewer records than coefficients + 1.
    TooFewRecords,
    /// The terms are collinear (or a term is constant).
    Singular,
}

impl std::fmt::Display for LinearError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LinearError::TooFewRecords => write!(f, "too few complete records for this many terms"),
            LinearError::Singular => write!(f, "the terms are collinear (one is constant or a combination of others); remove one"),
        }
    }
}

impl std::error::Error for LinearError {}

/// Fit `y` on the predictors `x[i]` (one row per record, without the
/// intercept). `names` names the predictor columns.
pub fn linear(y: &[f64], x: &[Vec<f64>], names: &[String], confidence: f64) -> Result<LinearFit, LinearError> {
    let n = y.len();
    let k = names.len() + 1;
    if n <= k {
        return Err(LinearError::TooFewRecords);
    }
    // design matrix by columns, intercept last
    let mut a: Vec<Vec<f64>> = (0..k).map(|j| (0..n).map(|i| if j == k - 1 { 1.0 } else { x[i][j] }).collect()).collect();
    let mut qty = y.to_vec();
    let mut r = vec![vec![0.0; k]; k];
    let scale = a.iter().map(|c| c.iter().map(|v| v * v).sum::<f64>().sqrt()).fold(0.0_f64, f64::max).max(1e-300);
    // Householder: reduce column j below the diagonal, applying to later
    // columns and to y
    for j in 0..k {
        let norm = a[j][j..].iter().map(|v| v * v).sum::<f64>().sqrt();
        if norm <= 1e-10 * scale {
            return Err(LinearError::Singular);
        }
        let alpha = if a[j][j] > 0.0 { -norm } else { norm };
        let mut v: Vec<f64> = a[j][j..].to_vec();
        v[0] -= alpha;
        let vv: f64 = v.iter().map(|t| t * t).sum();
        let reflect = |col: &mut [f64]| {
            let d: f64 = v.iter().zip(col.iter()).map(|(p, q)| p * q).sum::<f64>() * 2.0 / vv;
            for (c, vi) in col.iter_mut().zip(&v) {
                *c -= d * vi;
            }
        };
        for c in j..k {
            reflect(&mut a[c][j..]);
        }
        reflect(&mut qty[j..]);
        for c in j..k {
            r[j][c] = a[c][j];
        }
        if r[j][j].abs() <= 1e-10 * scale {
            return Err(LinearError::Singular);
        }
    }
    // coefficients: back substitution R b = (Qᵀy)[..k]
    let mut b = vec![0.0; k];
    for i in (0..k).rev() {
        let s: f64 = (i + 1..k).map(|c| r[i][c] * b[c]).sum();
        b[i] = (qty[i] - s) / r[i][i];
    }
    // R⁻¹ (upper triangular), then (XᵀX)⁻¹ = R⁻¹ R⁻ᵀ
    let mut ri = vec![vec![0.0; k]; k];
    for c in 0..k {
        for i in (0..=c).rev() {
            let s: f64 = (i + 1..=c).map(|m| r[i][m] * ri[m][c]).sum();
            ri[i][c] = (if i == c { 1.0 } else { 0.0 } - s) / r[i][i];
        }
    }
    let sse: f64 = qty[k..].iter().map(|v| v * v).sum();
    let ybar = y.iter().sum::<f64>() / n as f64;
    let ssy: f64 = y.iter().map(|v| (v - ybar).powi(2)).sum();
    let df = (n - k) as f64;
    let mse = sse / df;
    let tcrit = t_quantile_upper((1.0 - confidence) / 2.0, df);
    let terms = (0..k)
        .map(|j| {
            let var: f64 = (j..k).map(|m| ri[j][m] * ri[j][m]).sum::<f64>() * mse;
            let se = var.sqrt();
            let f = (b[j] / se).powi(2);
            LinearTerm {
                name: if j == k - 1 { "CONSTANT".into() } else { names[j].clone() },
                coef: b[j],
                lower: b[j] - tcrit * se,
                upper: b[j] + tcrit * se,
                se,
                f,
                p: f_upper(f, 1.0, df),
            }
        })
        .collect();
    let reg_df = (k - 1) as f64;
    let reg_ss = ssy - sse;
    let f = reg_ss / reg_df / mse;
    let (pearson, spearman) = if k == 2 {
        let xs: Vec<f64> = x.iter().map(|r| r[0]).collect();
        (Some(correlation(&xs, y)), Some(correlation(&ranks(&xs), &ranks(y))))
    } else {
        (None, None)
    };
    Ok(LinearFit {
        terms,
        r_squared: reg_ss / ssy,
        regression_df: reg_df,
        regression_ss: reg_ss,
        regression_ms: reg_ss / reg_df,
        f,
        f_p: f_upper(f, reg_df, df),
        residual_df: df,
        residual_ss: sse,
        residual_ms: mse,
        total_df: (n - 1) as f64,
        total_ss: ssy,
        pearson,
        spearman,
        n,
    })
}

/// Pearson's r with t = r·√((n−2)/(1−r²)), df n − 2.
fn correlation(x: &[f64], y: &[f64]) -> Correlation {
    let n = x.len() as f64;
    let (mx, my) = (x.iter().sum::<f64>() / n, y.iter().sum::<f64>() / n);
    let sxy: f64 = x.iter().zip(y).map(|(a, b)| (a - mx) * (b - my)).sum();
    let sxx: f64 = x.iter().map(|a| (a - mx).powi(2)).sum();
    let syy: f64 = y.iter().map(|b| (b - my).powi(2)).sum();
    let r = sxy / (sxx * syy).sqrt();
    let t = ((n - 2.0) * r * r / (1.0 - r * r)).sqrt();
    Correlation { r, t, p: t_two_sided(t, n - 2.0) }
}

/// Ranks 1..n, ties given their average rank.
fn ranks(v: &[f64]) -> Vec<f64> {
    let mut idx: Vec<usize> = (0..v.len()).collect();
    idx.sort_by(|&a, &b| v[a].total_cmp(&v[b]));
    let mut out = vec![0.0; v.len()];
    let mut i = 0;
    while i < idx.len() {
        let mut j = i;
        while j + 1 < idx.len() && v[idx[j + 1]] == v[idx[i]] {
            j += 1;
        }
        let avg = (i + j) as f64 / 2.0 + 1.0;
        for &m in &idx[i..=j] {
            out[m] = avg;
        }
        i = j + 1;
    }
    out
}
