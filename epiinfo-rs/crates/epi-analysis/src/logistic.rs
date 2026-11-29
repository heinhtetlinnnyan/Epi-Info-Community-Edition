//! LOGISTIC: unconditional logistic regression on a dataset.
//!
//! Replaces the data handling of `StatisticsRepository/EILogisticRegression.vb`
//! and `EIDummyVariables.vb`; the fitting is `epi_stats::logistic`.
//!
//! How terms become columns, as in Epi Info:
//! * Yes/No → 1 for Yes, named "VAR (Yes/No)".
//! * Two values → 1 for the higher, "VAR (high/low)" ("VAR (Yes/No)" when the
//!   values are 0 and 1).
//! * Text with more values, or a number written in parentheses `(VAR)` →
//!   one dummy per value except the lowest (the reference), "VAR (value/ref)".
//! * Other numbers (and dates, as day numbers) are continuous.
//! * `A*B` is an interaction: the products of A's and B's columns.
//!
//! The outcome is Yes/No (Yes = 1) or a number holding only 0 and 1. A
//! record missing the outcome or any term is left out. (Epi Info lets a
//! missing value of a `(VAR)` term slip into the reference group; here it
//! is left out like the others.)

use crate::values::{key, Key};
use epi_data::{ColumnData, Dataset};
use epi_stats::logistic::{FitError, LogisticFit};

/// One term of the model: a variable, or an interaction `A*B*...`.
#[derive(Debug, Clone, PartialEq)]
pub struct TermSpec {
    /// (variable, written in parentheses = treat as categorical)
    pub vars: Vec<(String, bool)>,
}

impl TermSpec {
    /// "AGE", "(AGEGROUP)", "VANILLA*SEX".
    pub fn parse(text: &str) -> TermSpec {
        let vars = text
            .split('*')
            .map(|p| {
                let p = p.trim();
                let discrete = p.starts_with('(') && p.ends_with(')');
                let name = p.trim_matches(|c| c == '(' || c == ')').trim().trim_matches(|c| c == '[' || c == ']');
                (name.to_string(), discrete)
            })
            .collect();
        TermSpec { vars }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LogisticResult {
    pub outcome: String,
    pub fit: LogisticFit,
    /// Records left out because a value is missing.
    pub missing: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum LogisticError {
    NoSuchVariable(String),
    /// The outcome is not Yes/No or 0/1.
    OutcomeNotBinary(String),
    /// A term has a single value.
    OneValue(String),
    NoTerms,
    Fit(FitError),
}

impl std::fmt::Display for LogisticError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LogisticError::NoSuchVariable(v) => write!(f, "there is no variable called \"{v}\""),
            LogisticError::OutcomeNotBinary(v) => {
                write!(f, "the outcome \"{v}\" must be Yes/No or a number holding only 0 and 1; recode it first")
            }
            LogisticError::OneValue(v) => write!(f, "\"{v}\" has only one value among the records used, so it cannot be a term"),
            LogisticError::NoTerms => write!(f, "name at least one term after the ="),
            LogisticError::Fit(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for LogisticError {}

/// A model column built from one variable: name and value per used row.
struct Coded {
    name: String,
    values: Vec<f64>,
}

pub fn logistic(data: &Dataset, outcome: &str, terms: &[TermSpec], confidence: f64) -> Result<LogisticResult, LogisticError> {
    if terms.is_empty() {
        return Err(LogisticError::NoTerms);
    }
    let col = |n: &str| data.column(n).ok_or_else(|| LogisticError::NoSuchVariable(n.into()));
    let out = col(outcome)?;
    let mut used = vec![out];
    for t in terms {
        for (v, _) in &t.vars {
            let c = col(v)?;
            if !used.iter().any(|u| u.name == c.name) {
                used.push(c);
            }
        }
    }
    let rows: Vec<usize> = (0..data.rows()).filter(|&i| used.iter().all(|c| !c.data.is_missing(i))).collect();
    let missing = (data.rows() - rows.len()) as u64;

    let y: Vec<f64> = match &out.data {
        ColumnData::YesNo(v) => rows.iter().map(|&i| if v[i] == Some(true) { 1.0 } else { 0.0 }).collect(),
        ColumnData::Number(v) => {
            let y: Vec<f64> = rows.iter().map(|&i| v[i].unwrap_or(f64::NAN)).collect();
            if y.iter().any(|&a| a != 0.0 && a != 1.0) {
                return Err(LogisticError::OutcomeNotBinary(out.name.clone()));
            }
            y
        }
        _ => return Err(LogisticError::OutcomeNotBinary(out.name.clone())),
    };

    let mut names = Vec::new();
    let mut columns: Vec<Vec<f64>> = Vec::new();
    for t in terms {
        // cartesian product of each variable's columns
        let mut acc: Vec<Coded> = vec![Coded { name: String::new(), values: vec![1.0; rows.len()] }];
        for (v, discrete) in &t.vars {
            let c = data.column(v).expect("checked above");
            let coded = code(c, &rows, *discrete)?;
            acc = acc
                .iter()
                .flat_map(|a| {
                    coded.iter().map(move |b| Coded {
                        name: if a.name.is_empty() { b.name.clone() } else { format!("{} * {}", a.name, b.name) },
                        values: a.values.iter().zip(&b.values).map(|(p, q)| p * q).collect(),
                    })
                })
                .collect();
        }
        for c in acc {
            names.push(c.name);
            columns.push(c.values);
        }
    }
    let x: Vec<Vec<f64>> = (0..rows.len()).map(|r| columns.iter().map(|c| c[r]).collect()).collect();
    let fit = epi_stats::logistic::logistic(&y, &x, &names, confidence).map_err(LogisticError::Fit)?;
    Ok(LogisticResult { outcome: out.name.clone(), fit, missing })
}

/// The model columns for one variable over the used rows.
fn code(c: &epi_data::Column, rows: &[usize], discrete: bool) -> Result<Vec<Coded>, LogisticError> {
    if let ColumnData::YesNo(v) = &c.data {
        let values = rows.iter().map(|&i| if v[i] == Some(true) { 1.0 } else { 0.0 }).collect();
        return Ok(vec![Coded { name: format!("{} (Yes/No)", c.name), values }]);
    }
    // distinct values, in Epi Info's order
    let mut levels: Vec<(Key, usize)> = Vec::new();
    for &i in rows {
        let k = key(&c.data, i);
        if !levels.iter().any(|(l, _)| *l == k) {
            levels.push((k, i));
        }
    }
    levels.sort_by(|a, b| a.0.cmp(&b.0));
    if levels.len() < 2 {
        return Err(LogisticError::OneValue(c.name.clone()));
    }
    let is_text = matches!(c.data, ColumnData::Text(_));
    if !is_text && !discrete && levels.len() > 2 {
        let values = rows.iter().map(|&i| if let Key::Num(v) = key(&c.data, i) { v } else { f64::NAN }).collect();
        return Ok(vec![Coded { name: c.name.clone(), values }]);
    }
    let shown = |row: usize| c.label(row).unwrap_or_default();
    let base = &levels[0];
    if levels.len() == 2 {
        let hi = &levels[1];
        let zero_one = matches!((&base.0, &hi.0), (Key::Num(a), Key::Num(b)) if *a == 0.0 && *b == 1.0) && c.labels.is_none();
        let name = if zero_one {
            format!("{} (Yes/No)", c.name)
        } else {
            format!("{} ({}/{})", c.name, shown(hi.1), shown(base.1))
        };
        let values = rows.iter().map(|&i| if key(&c.data, i) == hi.0 { 1.0 } else { 0.0 }).collect();
        return Ok(vec![Coded { name, values }]);
    }
    Ok(levels[1..]
        .iter()
        .map(|(k, r)| Coded {
            name: format!("{} ({}/{})", c.name, shown(*r), shown(base.1)),
            values: rows.iter().map(|&i| if key(&c.data, i) == *k { 1.0 } else { 0.0 }).collect(),
        })
        .collect())
}
