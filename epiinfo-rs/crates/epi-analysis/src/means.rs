//! MEANS: descriptive statistics of a numeric variable, optionally by the
//! values of a second variable, with tests comparing the groups.
//!
//! Replaces the data handling of `Epi.Analysis.Statistics/Means.cs`; the
//! statistics are `epi_stats::means`. Records missing either variable are
//! left out; groups are in the order Epi Info uses (stored value ascending),
//! with value labels.

use crate::values::{key, Key};
use epi_data::{ColumnData, Dataset};
use epi_stats::means::{compare, describe, Descriptives, GroupTests};

#[derive(Debug, Clone, PartialEq)]
pub struct MeansResult {
    pub variable: String,
    /// The grouping variable, if any.
    pub by: Option<String>,
    /// (group label, statistics); one unlabelled entry without `by`.
    pub groups: Vec<(String, Descriptives)>,
    /// Tests across the groups (two or more groups).
    pub tests: Option<GroupTests>,
    /// Records left out because a value is missing.
    pub missing: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum MeansError {
    NoSuchVariable(String),
    NotNumeric(String),
    NoData(String),
}

impl std::fmt::Display for MeansError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MeansError::NoSuchVariable(v) => write!(f, "there is no variable called \"{v}\""),
            MeansError::NotNumeric(v) => write!(f, "\"{v}\" is not numeric, so it has no mean"),
            MeansError::NoData(v) => write!(f, "\"{v}\" has no values"),
        }
    }
}

impl std::error::Error for MeansError {}

pub fn means(data: &Dataset, variable: &str, by: Option<&str>) -> Result<MeansResult, MeansError> {
    let col = data.column(variable).ok_or_else(|| MeansError::NoSuchVariable(variable.into()))?;
    let ColumnData::Number(values) = &col.data else {
        return Err(MeansError::NotNumeric(col.name.clone()));
    };
    let by_col = match by {
        Some(b) => Some(data.column(b).ok_or_else(|| MeansError::NoSuchVariable(b.into()))?),
        None => None,
    };
    let rows: Vec<usize> = (0..data.rows())
        .filter(|&i| values[i].is_some() && by_col.is_none_or(|c| !c.data.is_missing(i)))
        .collect();
    let missing = (data.rows() - rows.len()) as u64;
    if rows.is_empty() {
        return Err(MeansError::NoData(col.name.clone()));
    }

    let mut groups: Vec<(Key, String, Vec<f64>)> = Vec::new();
    for &i in &rows {
        let (k, label) = match by_col {
            Some(c) => (key(&c.data, i), c.label(i).unwrap_or_default()),
            None => (Key::Missing, String::new()),
        };
        let x = values[i].expect("filtered");
        match groups.iter_mut().find(|g| g.0 == k) {
            Some(g) => g.2.push(x),
            None => groups.push((k, label, vec![x])),
        }
    }
    groups.sort_by(|a, b| a.0.cmp(&b.0));
    let tests = if groups.len() >= 2 {
        compare(&groups.iter().map(|g| g.2.clone()).collect::<Vec<_>>())
    } else {
        None
    };
    Ok(MeansResult {
        variable: col.name.clone(),
        by: by_col.map(|c| c.name.clone()),
        groups: groups.into_iter().map(|(_, l, v)| (l, describe(&v).expect("non-empty"))).collect(),
        tests,
        missing,
    })
}
