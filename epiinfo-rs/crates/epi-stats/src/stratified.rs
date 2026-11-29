//! Stratified 2x2 tables (2 x 2 x N): crude and adjusted measures.
//!
//! Replaces the summary in `EpiDashboard/StatCalc/TwoByTwo.xaml.cs` and the
//! functions it calls in `StatisticsRepository/Strat2X2.vb`:
//! `ComputeOddsRatio` / `ZSElnOR` (Mantel–Haenszel odds ratio with
//! Robins–Greenland–Breslow limits), `ComputedRR` / `ZSElnRR` (Mantel–Haenszel
//! risk ratio, Greenland–Robins limits), `ComputeUnChisq` / `ComputeCorrChisq`
//! (Mantel–Haenszel summary chi-square) and `ucestimaten` / `exactorln` /
//! `exactorun` (exact conditional MLE and limits, see [`crate::exact`]).
//!
//! Each stratum is laid out as in [`crate::table2x2`]:
//! a = exposed cases, b = exposed non-cases, c = unexposed cases, d = unexposed non-cases.

use crate::dist::{chi2_sf, z_for_confidence};
use crate::exact::{self, ExactResults};
use crate::table2x2::{ChiSquare, Estimate, TwoByTwo, TwoByTwoResults};

#[derive(Debug, Clone, PartialEq)]
pub struct StratifiedResults {
    /// Each stratum analysed on its own.
    pub strata: Vec<TwoByTwoResults>,
    /// The strata added together, ignoring the stratification.
    pub crude: TwoByTwoResults,
    /// Mantel–Haenszel odds ratio, Robins–Greenland–Breslow limits.
    pub mh_odds_ratio: Estimate,
    /// Mantel–Haenszel risk ratio, Greenland–Robins limits.
    pub mh_risk_ratio: Estimate,
    /// Mantel–Haenszel summary chi-square, uncorrected and corrected.
    pub mh_chi: ChiSquare,
    pub mh_chi_corrected: ChiSquare,
    /// Exact conditional MLE of the common odds ratio with exact limits.
    pub exact: Option<ExactResults>,
}

/// Analyse strata at the given confidence level (Epi Info uses 0.95; as for
/// single tables, 95% uses z = 1.96 exactly).
pub fn analyze(strata: &[TwoByTwo], confidence: f64) -> StratifiedResults {
    let z = z_for_confidence(confidence);
    let (mut r_num, mut s_den) = (0.0, 0.0); // Σ ad/n, Σ bc/n
    let (mut p_r, mut ps_qr, mut q_s) = (0.0, 0.0, 0.0); // RGB variance parts
    let (mut rr_num, mut rr_den, mut rr_var) = (0.0, 0.0, 0.0);
    let (mut u, mut v) = (0.0, 0.0); // Σ (ad − bc)/n, Σ var
    for t in strata {
        let (a, b, c, d) = (t.a, t.b, t.c, t.d);
        let n = a + b + c + d;
        if n == 0.0 {
            continue;
        }
        let (n1, n0, m1, m0) = (a + b, c + d, a + c, b + d);
        let (r, s) = (a * d / n, b * c / n);
        let (p, q) = ((a + d) / n, (b + c) / n);
        r_num += r;
        s_den += s;
        p_r += p * r;
        ps_qr += p * s + q * r;
        q_s += q * s;
        rr_num += a * n0 / n;
        rr_den += c * n1 / n;
        rr_var += (m1 * n1 * n0 - a * c * n) / (n * n);
        u += (a * d - b * c) / n;
        if n > 1.0 {
            v += n1 * n0 * m1 * m0 / ((n - 1.0) * n * n);
        }
    }

    let limits = |est: f64, se: f64| -> Estimate {
        if !(est.is_finite() && est > 0.0 && se.is_finite()) {
            return Estimate { value: Some(est).filter(|e| !e.is_nan()), lower: None, upper: None };
        }
        Estimate { value: Some(est), lower: Some(est * (-z * se).exp()), upper: Some(est * (z * se).exp()) }
    };
    let mh_or = r_num / s_den;
    let se_or =
        (p_r / (2.0 * r_num * r_num) + ps_qr / (2.0 * r_num * s_den) + q_s / (2.0 * s_den * s_den)).sqrt();
    let mh_rr = rr_num / rr_den;
    let se_rr = (rr_var / (rr_num * rr_den)).sqrt();

    let chi = u * u / v;
    // Continuity correction only when |u| >= 0.5, as R's mantelhaen.test.
    // CDC always uses (|u| − 0.5)², which for |u| < 0.5 makes the "corrected"
    // statistic larger than the uncorrected one.
    let chi_c = if u.abs() >= 0.5 { (u.abs() - 0.5).powi(2) / v } else { chi };

    let tables: Vec<(f64, f64, f64, f64)> = strata.iter().map(|t| (t.a, t.b, t.c, t.d)).collect();
    let sum = strata.iter().fold(TwoByTwo::new(0.0, 0.0, 0.0, 0.0), |acc, t| {
        TwoByTwo::new(acc.a + t.a, acc.b + t.b, acc.c + t.c, acc.d + t.d)
    });

    StratifiedResults {
        strata: strata.iter().map(|t| t.analyze(confidence)).collect(),
        crude: sum.analyze(confidence),
        mh_odds_ratio: limits(mh_or, se_or),
        mh_risk_ratio: limits(mh_rr, se_rr),
        mh_chi: ChiSquare { value: chi, p: chi2_sf(chi, 1.0) },
        mh_chi_corrected: ChiSquare { value: chi_c, p: chi2_sf(chi_c, 1.0) },
        exact: exact::stratified(&tables, confidence),
    }
}
