//! LOGISTIC: unconditional logistic regression on a dataset.
//!
//! Replaces the data handling of `StatisticsRepository/EILogisticRegression.vb`;
//! terms are coded by [`crate::model`], the fitting is `epi_stats::logistic`.
//! The outcome is Yes/No (Yes = 1) or a number holding only 0 and 1.

use crate::model::{design, ModelError, TermSpec};
use epi_data::ColumnData;
use epi_stats::logistic::LogisticFit;

#[derive(Debug, Clone, PartialEq)]
pub struct LogisticResult {
    pub outcome: String,
    pub fit: LogisticFit,
    /// Records left out because a value is missing.
    pub missing: u64,
}

pub fn logistic(data: &epi_data::Dataset, outcome: &str, terms: &[TermSpec], confidence: f64) -> Result<LogisticResult, ModelError> {
    let d = design(data, outcome, terms)?;
    let out = d.outcome;
    let y: Vec<f64> = match &out.data {
        ColumnData::YesNo(v) => d.rows.iter().map(|&i| if v[i] == Some(true) { 1.0 } else { 0.0 }).collect(),
        ColumnData::Number(v) => {
            let y: Vec<f64> = d.rows.iter().map(|&i| v[i].unwrap_or(f64::NAN)).collect();
            if y.iter().any(|&a| a != 0.0 && a != 1.0) {
                return Err(ModelError::OutcomeNotBinary(out.name.clone()));
            }
            y
        }
        _ => return Err(ModelError::OutcomeNotBinary(out.name.clone())),
    };
    let fit = epi_stats::logistic::logistic(&y, &d.x, &d.names, confidence).map_err(ModelError::Fit)?;
    Ok(LogisticResult { outcome: out.name.clone(), fit, missing: d.missing })
}
