//! FREQ: a frequency table for one variable.
//!
//! Replaces `Epi.Analysis.Statistics/Frequency.cs`. As in Epi Info, rows are
//! sorted by the stored value (numbers and dates ascending, No before Yes,
//! text alphabetically ignoring case, uppercase first on a tie; "F" and "f"
//! are counted separately), missing values are left out unless
//! asked for, and each row gets 95% confidence limits for its percentage:
//! exact below a total of 300, Wilson from 300 (see `epi_stats::freq`).

use epi_data::{ColumnData, Dataset};
use epi_stats::freq::{freq_limits, LimitMethod};
use std::cmp::Ordering;

#[derive(Debug, Clone, PartialEq)]
pub struct FreqRow {
    /// The value as Epi Info prints it ("Yes", "1940-04-18", "Male"; "(.)" for missing).
    pub label: String,
    pub count: u64,
    /// Percent of the total (0–100).
    pub percent: f64,
    pub cum_percent: f64,
    /// 95% limits for the percent (0–100).
    pub lower: f64,
    pub upper: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FreqTable {
    pub variable: String,
    pub rows: Vec<FreqRow>,
    /// Sum of the counts in the table.
    pub total: u64,
    /// Records with a missing value (not in the table unless included).
    pub missing: u64,
    pub method: LimitMethod,
}

/// Sort key: the stored value, as Epi Info orders it.
#[derive(Debug, Clone, PartialEq)]
enum Key {
    Missing,
    Num(f64),
    Text(String),
}

impl Key {
    fn cmp(&self, other: &Key) -> Ordering {
        match (self, other) {
            (Key::Missing, Key::Missing) => Ordering::Equal,
            (Key::Missing, _) => Ordering::Less, // nulls sort first, as in a DataTable
            (_, Key::Missing) => Ordering::Greater,
            (Key::Num(a), Key::Num(b)) => a.total_cmp(b),
            (Key::Text(a), Key::Text(b)) => {
                a.to_lowercase().cmp(&b.to_lowercase()).then_with(|| a.cmp(b))
            }
            (Key::Num(_), Key::Text(_)) => Ordering::Less,
            (Key::Text(_), Key::Num(_)) => Ordering::Greater,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum FreqError {
    NoSuchVariable(String),
    NoData(String),
}

impl std::fmt::Display for FreqError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FreqError::NoSuchVariable(v) => write!(f, "there is no variable called \"{v}\""),
            FreqError::NoData(v) => write!(f, "\"{v}\" has no values to count"),
        }
    }
}

impl std::error::Error for FreqError {}

/// Options for FREQ.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct FreqOptions {
    /// Add a "(.)" row for missing values (Epi Info's include-missing setting).
    pub include_missing: bool,
    /// Show stored codes instead of value labels ("1" rather than "Male"), as
    /// Epi Info itself prints comment-legal and option fields.
    pub codes: bool,
}

/// FREQ for one variable. Rows are ordered by the stored value; with value
/// labels the label is shown (unless `codes`).
pub fn freq(data: &Dataset, variable: &str, opts: &FreqOptions) -> Result<FreqTable, FreqError> {
    let include_missing = opts.include_missing;
    let col = data.column(variable).ok_or_else(|| FreqError::NoSuchVariable(variable.into()))?;
    let n = col.data.len();
    let key_of = |i: usize| -> Key {
        match &col.data {
            ColumnData::Number(v) => v[i].map_or(Key::Missing, Key::Num),
            ColumnData::YesNo(v) => v[i].map_or(Key::Missing, |b| Key::Num(if b { 1.0 } else { 0.0 })),
            ColumnData::Date(v) => v[i].map_or(Key::Missing, |d| Key::Num(d.days as f64)),
            ColumnData::Text(v) => v[i].clone().map_or(Key::Missing, Key::Text),
        }
    };

    // Count distinct values.
    let mut groups: Vec<(Key, String, u64)> = Vec::new();
    let mut missing = 0u64;
    for i in 0..n {
        let key = key_of(i);
        if key == Key::Missing {
            missing += 1;
            if !include_missing {
                continue;
            }
        }
        match groups.iter_mut().find(|(k, _, _)| *k == key) {
            Some(g) => g.2 += 1,
            None => {
                let shown = if opts.codes { col.data.display(i) } else { col.label(i) };
                groups.push((key, shown.unwrap_or_else(|| "(.)".into()), 1))
            }
        }
    }
    if groups.is_empty() {
        return Err(FreqError::NoData(col.name.clone()));
    }
    groups.sort_by(|a, b| a.0.cmp(&b.0));

    let total: u64 = groups.iter().map(|g| g.2).sum();
    let mut cum = 0u64;
    let mut method = LimitMethod::Exact;
    let rows = groups
        .into_iter()
        .map(|(_, label, count)| {
            cum += count;
            let (lo, hi, m) = freq_limits(count, total);
            method = m;
            FreqRow {
                label,
                count,
                percent: 100.0 * count as f64 / total as f64,
                cum_percent: 100.0 * cum as f64 / total as f64,
                lower: 100.0 * lo,
                upper: 100.0 * hi,
            }
        })
        .collect();
    Ok(FreqTable { variable: col.name.clone(), rows, total, missing: if include_missing { 0 } else { missing }, method })
}
