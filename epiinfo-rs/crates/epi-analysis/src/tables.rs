//! TABLES: cross-tabulate an exposure (rows) by an outcome (columns), and
//! analyse the table: a 2 x 2 table gets the full single-table statistics,
//! anything larger gets Pearson chi-square and Fisher's exact test.
//!
//! Replaces the counting and ordering in `Epi.Analysis.Statistics/Tables.cs`
//! (the statistics themselves are `epi_stats`). As in Epi Info: records
//! missing either variable are left out; in a 2 x 2 table a yes/no (or 0/1)
//! variable is ordered Yes first, so cell a = exposed with the outcome;
//! otherwise values are in ascending order. Value labels are shown.

use crate::values::{key, yes_first, Key};
use epi_data::Dataset;
use epi_stats::mxn::{fisher, pearson, FisherResult, PearsonResult};
use epi_stats::{TwoByTwo, TwoByTwoResults};

#[derive(Debug, Clone, PartialEq)]
pub struct CrossTab {
    pub exposure: String,
    pub outcome: String,
    pub row_labels: Vec<String>,
    pub col_labels: Vec<String>,
    /// counts[row][col]
    pub counts: Vec<Vec<u64>>,
    /// Records left out because the exposure or outcome is missing.
    pub missing: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TableStats {
    TwoByTwo(TwoByTwoResults),
    Larger { pearson: PearsonResult, fisher: FisherResult },
}

#[derive(Debug, Clone, PartialEq)]
pub enum TablesError {
    NoSuchVariable(String),
    TooFewValues(String),
}

impl std::fmt::Display for TablesError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TablesError::NoSuchVariable(v) => write!(f, "there is no variable called \"{v}\""),
            TablesError::TooFewValues(v) => write!(f, "\"{v}\" needs at least two different values"),
        }
    }
}

impl std::error::Error for TablesError {}

/// Distinct values of a column among `rows`, in table order, with labels.
fn levels(data: &Dataset, var: &str, rows: &[usize], descending: bool) -> Vec<(Key, String)> {
    let col = data.column(var).expect("checked");
    let mut out: Vec<(Key, String)> = Vec::new();
    for &i in rows {
        let k = key(&col.data, i);
        if !out.iter().any(|(o, _)| *o == k) {
            out.push((k, col.label(i).unwrap_or_default()));
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    if descending {
        out.reverse();
    }
    out
}

/// Cross-tabulate `exposure` by `outcome` over the records in `rows` (all
/// records if `None`).
pub fn crosstab(
    data: &Dataset,
    exposure: &str,
    outcome: &str,
    rows: Option<&[usize]>,
) -> Result<CrossTab, TablesError> {
    let ecol = data.column(exposure).ok_or_else(|| TablesError::NoSuchVariable(exposure.into()))?;
    let ocol = data.column(outcome).ok_or_else(|| TablesError::NoSuchVariable(outcome.into()))?;
    let all: Vec<usize> = (0..data.rows()).collect();
    let rows = rows.unwrap_or(&all);
    let complete: Vec<usize> = rows
        .iter()
        .copied()
        .filter(|&i| !ecol.data.is_missing(i) && !ocol.data.is_missing(i))
        .collect();
    let missing = (rows.len() - complete.len()) as u64;

    // Decide the order: Yes first only when the table is 2 x 2.
    let e_asc = levels(data, exposure, &complete, false);
    let o_asc = levels(data, outcome, &complete, false);
    let two_by_two = e_asc.len() == 2 && o_asc.len() == 2;
    let e = if two_by_two && yes_first(&ecol.data) { levels(data, exposure, &complete, true) } else { e_asc };
    let o = if two_by_two && yes_first(&ocol.data) { levels(data, outcome, &complete, true) } else { o_asc };

    let mut counts = vec![vec![0u64; o.len()]; e.len()];
    for &i in &complete {
        let (ek, ok) = (key(&ecol.data, i), key(&ocol.data, i));
        let r = e.iter().position(|(k, _)| *k == ek).expect("level");
        let c = o.iter().position(|(k, _)| *k == ok).expect("level");
        counts[r][c] += 1;
    }
    Ok(CrossTab {
        exposure: ecol.name.clone(),
        outcome: ocol.name.clone(),
        row_labels: e.into_iter().map(|(_, l)| l).collect(),
        col_labels: o.into_iter().map(|(_, l)| l).collect(),
        counts,
        missing,
    })
}

impl CrossTab {
    pub fn is_two_by_two(&self) -> bool {
        self.counts.len() == 2 && self.counts[0].len() == 2
    }

    /// The statistics Epi Info shows for this table.
    pub fn stats(&self, confidence: f64) -> Result<TableStats, TablesError> {
        if self.counts.len() < 2 {
            return Err(TablesError::TooFewValues(self.exposure.clone()));
        }
        if self.counts[0].len() < 2 {
            return Err(TablesError::TooFewValues(self.outcome.clone()));
        }
        if self.is_two_by_two() {
            let c = &self.counts;
            let t = TwoByTwo::new(c[0][0] as f64, c[0][1] as f64, c[1][0] as f64, c[1][1] as f64);
            return Ok(TableStats::TwoByTwo(t.analyze(confidence)));
        }
        let f: Vec<Vec<f64>> = self.counts.iter().map(|r| r.iter().map(|&x| x as f64).collect()).collect();
        Ok(TableStats::Larger { pearson: pearson(&f), fisher: fisher(&self.counts) })
    }
}
