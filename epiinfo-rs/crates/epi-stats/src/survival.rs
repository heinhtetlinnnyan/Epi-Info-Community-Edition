//! Kaplan–Meier survival and tests comparing groups (Analysis KMSURVIVAL).
//!
//! Replaces `StatisticsRepository/EIKaplanMeierSurvival.vb` and `logrank2`
//! in `EICoxGraph.vb`: the product-limit survival table for each group, and
//! the log-rank and Wilcoxon (Gehan–Breslow, weights = number at risk) tests.
//!
//! Additions to Epi Info: Greenwood standard errors with limits on the log
//! scale (R's `survfit` default) and the median survival time.

use crate::dist::{chi2_sf, normal_quantile};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KmRow {
    pub time: f64,
    pub at_risk: f64,
    pub failures: f64,
    pub censored: f64,
    pub survival: f64,
    /// Greenwood standard error of the survival probability.
    pub se: f64,
    pub lower: f64,
    pub upper: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct KmCurve {
    /// One row per distinct time (failures or censorings).
    pub rows: Vec<KmRow>,
    pub n: f64,
    pub failures: f64,
    /// The first time survival falls to 0.5 or below (midway to the next
    /// failure time when it equals 0.5 exactly, as R does); `None` if it never does.
    pub median: Option<f64>,
}

/// Product-limit estimate for one group. `event[i]` is true for a failure,
/// false for a censored record.
pub fn kaplan_meier(time: &[f64], event: &[bool], confidence: f64) -> KmCurve {
    let mut idx: Vec<usize> = (0..time.len()).collect();
    idx.sort_by(|&a, &b| time[a].total_cmp(&time[b]));
    let z = normal_quantile(0.5 + confidence / 2.0);
    let (mut s, mut green) = (1.0_f64, 0.0_f64);
    let mut at_risk = time.len() as f64;
    let mut rows = Vec::new();
    let mut i = 0;
    while i < idx.len() {
        let t = time[idx[i]];
        let (mut d, mut c) = (0.0, 0.0);
        while i < idx.len() && time[idx[i]] == t {
            if event[idx[i]] { d += 1.0 } else { c += 1.0 }
            i += 1;
        }
        if d > 0.0 {
            s *= (at_risk - d) / at_risk;
            green += if at_risk > d { d / (at_risk * (at_risk - d)) } else { f64::INFINITY };
        }
        let (se, lower, upper) = if s > 0.0 && green.is_finite() {
            let h = green.sqrt();
            (s * h, s * (-z * h).exp(), (s * (z * h).exp()).min(1.0))
        } else {
            (f64::NAN, f64::NAN, f64::NAN) // survival 0: Greenwood is infinite
        };
        rows.push(KmRow { time: t, at_risk, failures: d, censored: c, survival: s, se, lower, upper });
        at_risk -= d + c;
    }
    let failures = rows.iter().map(|r| r.failures).sum();
    let events: Vec<&KmRow> = rows.iter().filter(|r| r.failures > 0.0).collect();
    let median = events.iter().position(|r| r.survival <= 0.5 + 1e-12).map(|k| {
        if (events[k].survival - 0.5).abs() < 1e-12 {
            // flat at exactly 0.5: midway to the next failure time
            events.get(k + 1).map_or(events[k].time, |nx| (events[k].time + nx.time) / 2.0)
        } else {
            events[k].time
        }
    });
    KmCurve { rows, n: time.len() as f64, failures, median }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GroupTest {
    pub statistic: f64,
    pub df: f64,
    pub p: f64,
}

/// Log-rank and Wilcoxon (Gehan–Breslow) tests of equal survival across
/// groups `group[i]` in `0..groups`; `None` with fewer than two groups.
pub fn compare(time: &[f64], event: &[bool], group: &[usize], groups: usize) -> Option<(GroupTest, GroupTest)> {
    // groups with no records take no part (as in R's survdiff)
    let mut present: Vec<usize> = group.to_vec();
    present.sort_unstable();
    present.dedup();
    if present.len() < groups {
        let remap: Vec<usize> = group.iter().map(|k| present.binary_search(k).expect("present")).collect();
        return compare(time, event, &remap, present.len());
    }
    if groups < 2 {
        return None;
    }
    let g = groups - 1; // the last group is dropped (its O − E is implied)
    let mut idx: Vec<usize> = (0..time.len()).collect();
    idx.sort_by(|&a, &b| time[a].total_cmp(&time[b]));
    let mut risk = vec![0.0; groups];
    for &k in group {
        risk[k] += 1.0;
    }
    let mut u = [vec![0.0; g], vec![0.0; g]]; // O − E: log-rank, Wilcoxon
    let mut v = [vec![vec![0.0; g]; g], vec![vec![0.0; g]; g]];
    let mut i = 0;
    while i < idx.len() {
        let t = time[idx[i]];
        let mut d = vec![0.0; groups];
        let mut left = vec![0.0; groups];
        while i < idx.len() && time[idx[i]] == t {
            let k = group[idx[i]];
            if event[idx[i]] {
                d[k] += 1.0;
            }
            left[k] += 1.0;
            i += 1;
        }
        let n: f64 = risk.iter().sum();
        let dt: f64 = d.iter().sum();
        if dt > 0.0 {
            let var_f = if n > 1.0 { dt * (n - dt) / (n * n * (n - 1.0)) } else { 0.0 };
            for (w, weight) in [(0, 1.0), (1, n)] {
                for a in 0..g {
                    u[w][a] += weight * (d[a] - risk[a] * dt / n);
                    for b in 0..g {
                        let delta = if a == b { n } else { 0.0 };
                        v[w][a][b] += weight * weight * risk[a] * (delta - risk[b]) * var_f;
                    }
                }
            }
        }
        for k in 0..groups {
            risk[k] -= left[k];
        }
    }
    let stat = |w: usize| {
        let x = crate::logistic::solve(&v[w], &u[w]).map_or(f64::NAN, |s| s.iter().zip(&u[w]).map(|(a, b)| a * b).sum());
        GroupTest { statistic: x, df: g as f64, p: chi2_sf(x, g as f64) }
    };
    Some((stat(0), stat(1)))
}
