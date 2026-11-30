//! COXPH: Cox proportional-hazards regression on a dataset.
//!
//! Replaces the data handling of `StatisticsRepository/EICoxProportionalHazards.vb`:
//! `COXPH time = terms * status (failure value) [STRATAVAR=...]`. Terms are
//! coded as in LOGISTIC ([`crate::model`]); the status works as in
//! KMSURVIVAL. Records missing the time, status, a term or a stratum
//! variable are left out.
//!
//! Difference from Epi Info: STRATAVAR fits a stratified model (Epi Info
//! reads the option but its stratification was never finished).

use crate::kmsurvival::is_failure;
use crate::model::{design_with, row_weights, ModelError, TermSpec};
use crate::values::{key, Key};
use epi_data::ColumnData;
use epi_stats::survival::CoxFit;

#[derive(Debug, Clone, PartialEq)]
pub struct CoxResult {
    pub time: String,
    pub status: String,
    pub strata: Vec<String>,
    pub fit: CoxFit,
    pub failures: usize,
    pub missing: u64,
}

pub fn coxph(
    data: &epi_data::Dataset,
    time: &str,
    terms: &[TermSpec],
    status: &str,
    failure: &str,
    strata: &[String],
    confidence: f64,
) -> Result<CoxResult, ModelError> {
    coxph_weighted(data, time, terms, status, failure, strata, None, confidence)
}

/// COXPH ... WEIGHTVAR=: frequency (case) weights.
#[allow(clippy::too_many_arguments)]
pub fn coxph_weighted(
    data: &epi_data::Dataset,
    time: &str,
    terms: &[TermSpec],
    status: &str,
    failure: &str,
    strata: &[String],
    weight: Option<&str>,
    confidence: f64,
) -> Result<CoxResult, ModelError> {
    let mut extra: Vec<&str> = vec![status];
    extra.extend(strata.iter().map(String::as_str));
    extra.extend(weight);
    let d = design_with(data, time, terms, &extra)?;
    let w = row_weights(data, &d, weight)?;
    let tc = d.outcome;
    let ColumnData::Number(tv) = &tc.data else {
        return Err(ModelError::OutcomeNotNumeric(tc.name.clone()));
    };
    let t: Vec<f64> = d.rows.iter().map(|&i| tv[i].unwrap_or(f64::NAN)).collect();
    let sc = data.column(status).expect("checked by design");
    let ev: Vec<bool> = d.rows.iter().map(|&i| is_failure(sc, i, failure)).collect();
    let failures = ev.iter().filter(|&&e| e).count();
    if failures == 0 {
        return Err(ModelError::NoFailures(sc.name.clone(), failure.to_string()));
    }
    let cols: Vec<&epi_data::Column> = strata.iter().map(|s| data.column(s).expect("checked by design")).collect();
    let idx: Option<Vec<usize>> = (!cols.is_empty()).then(|| {
        let mut seen: Vec<Vec<Key>> = Vec::new();
        d.rows
            .iter()
            .map(|&i| {
                let k: Vec<Key> = cols.iter().map(|c| key(&c.data, i)).collect();
                seen.iter().position(|s| *s == k).unwrap_or_else(|| {
                    seen.push(k);
                    seen.len() - 1
                })
            })
            .collect()
    });
    let fit = epi_stats::survival::cox_weighted(&t, &ev, &d.x, w.as_deref(), &d.names, idx.as_deref(), confidence).map_err(ModelError::Fit)?;
    Ok(CoxResult {
        time: tc.name.clone(),
        status: sc.name.clone(),
        strata: cols.iter().map(|c| c.name.clone()).collect(),
        fit,
        failures,
        missing: d.missing,
    })
}
