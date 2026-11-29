//! Matched-pair case-control analysis (1:1 matching).
//!
//! Replaces `Epi.Statistics/pmccTable.cs` (`statTable`), used by StatCalc
//! "Matched pair case-control" and by the Analysis MATCH command. Only the
//! discordant pairs carry information:
//! X = pairs where the case is exposed and the control is not, Y = the reverse.
//!
//! Deliberate differences from Epi Info (see README):
//! - Exact two-tailed p is the standard one (all outcomes no more likely than
//!   the observed; R's `binom.test`). CDC's `twoFish` leaves out the mirror
//!   outcome and so understates it (30 vs 10: CDC 0.00145, correct 0.00222).
//! - McNemar p-values use the exact chi-square tail.
//! - No 0.5 is added when X or Y is 0: the odds ratio is then 0 or infinite,
//!   the Taylor interval is undefined, and the exact limits are still given.
//! - Exact limits are solved to full precision (CDC steps F by 0.0001).

use crate::binomial::binomial;
use crate::dist::chi2_sf;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MatchedPairs {
    /// Case exposed, control unexposed.
    pub x: u64,
    /// Case unexposed, control exposed.
    pub y: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MatchedResult {
    /// X / Y (0 or infinity when a cell is 0).
    pub odds_ratio: f64,
    /// Taylor-series 95% limits; `None` when X or Y is 0.
    pub taylor: Option<(f64, f64)>,
    /// Exact 95% limits (Clopper–Pearson on X/(X+Y), as odds).
    pub exact: (f64, f64),
    pub mcnemar: f64,
    pub mcnemar_p: f64,
    /// With continuity correction (|X − Y| − 1)², 0 when X = Y.
    pub mcnemar_corrected: f64,
    pub mcnemar_corrected_p: f64,
    /// Smaller one-sided exact (binomial) p.
    pub exact_p_one_tailed: f64,
    pub exact_p_two_tailed: f64,
}

impl MatchedPairs {
    pub fn discordant(&self) -> u64 {
        self.x + self.y
    }

    /// `None` when there are no discordant pairs (nothing to analyse).
    pub fn analyze(&self) -> Option<MatchedResult> {
        let n = self.discordant();
        if n == 0 {
            return None;
        }
        let (x, y) = (self.x as f64, self.y as f64);
        let odds_ratio = if self.y == 0 { f64::INFINITY } else { x / y };
        let taylor = (self.x > 0 && self.y > 0).then(|| {
            let se = (1.0 / x + 1.0 / y).sqrt();
            ((odds_ratio.ln() - 1.96 * se).exp(), (odds_ratio.ln() + 1.96 * se).exp())
        });

        let b = binomial(n, self.x, 0.5);
        let odds = |p: f64| if p >= 1.0 { f64::INFINITY } else { p / (1.0 - p) };
        let exact = (odds(b.ci_lower), odds(b.ci_upper));
        let one = b.less_equal.min(b.greater_equal);
        // Bin(n, 1/2) is symmetric, so "no more likely than observed" is both tails.
        let two = (2.0 * one).min(1.0);

        let d = x - y;
        let mcnemar = d * d / (x + y);
        let cc = (d.abs() - 1.0).max(0.0);
        let mcnemar_corrected = cc * cc / (x + y);
        Some(MatchedResult {
            odds_ratio,
            taylor,
            exact,
            mcnemar,
            mcnemar_p: chi2_sf(mcnemar, 1.0),
            mcnemar_corrected,
            mcnemar_corrected_p: chi2_sf(mcnemar_corrected, 1.0),
            exact_p_one_tailed: one,
            exact_p_two_tailed: two,
        })
    }
}
