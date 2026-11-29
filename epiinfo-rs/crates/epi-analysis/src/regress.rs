//! REGRESS: linear regression on a dataset.
//!
//! Replaces the data handling of `StatisticsRepository/EILinearRegression.vb`;
//! terms are coded by [`crate::model`], the fitting is `epi_stats::linear`.
//! The outcome is a number (Yes/No counts as 1/0).

use crate::model::{design, ModelError, TermSpec};
use epi_data::ColumnData;
use epi_stats::linear::LinearFit;

#[derive(Debug, Clone, PartialEq)]
pub struct RegressResult {
    pub outcome: String,
    pub fit: LinearFit,
    /// Records left out because a value is missing.
    pub missing: u64,
}

pub fn regress(data: &epi_data::Dataset, outcome: &str, terms: &[TermSpec], confidence: f64) -> Result<RegressResult, ModelError> {
    let d = design(data, outcome, terms)?;
    let out = d.outcome;
    let y: Vec<f64> = match &out.data {
        ColumnData::Number(v) => d.rows.iter().map(|&i| v[i].unwrap_or(f64::NAN)).collect(),
        ColumnData::YesNo(v) => d.rows.iter().map(|&i| if v[i] == Some(true) { 1.0 } else { 0.0 }).collect(),
        _ => return Err(ModelError::OutcomeNotNumeric(out.name.clone())),
    };
    let fit = epi_stats::linear::linear(&y, &d.x, &d.names, confidence).map_err(ModelError::Linear)?;
    Ok(RegressResult { outcome: out.name.clone(), fit, missing: d.missing })
}
