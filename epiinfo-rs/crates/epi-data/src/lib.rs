//! Datasets for the Epi Info rebuild.
//!
//! A [`Dataset`] is a list of named, typed columns of equal length. The four
//! kinds of variable match what Epi Info's Analysis works with: numbers,
//! text, yes/no and dates. Every value may be missing (Epi Info shows these
//! as "(.)").

pub mod csv_reader;
pub mod date;
pub mod excel;
pub mod mdb;
pub mod open;
pub use open::open;
pub mod sqlite;

pub use date::Date;

/// The values of one variable.
#[derive(Debug, Clone, PartialEq)]
pub enum ColumnData {
    Number(Vec<Option<f64>>),
    Text(Vec<Option<String>>),
    YesNo(Vec<Option<bool>>),
    Date(Vec<Option<Date>>),
}

/// The kind of a variable, without its values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Number,
    Text,
    YesNo,
    Date,
}

impl ColumnData {
    pub fn len(&self) -> usize {
        match self {
            ColumnData::Number(v) => v.len(),
            ColumnData::Text(v) => v.len(),
            ColumnData::YesNo(v) => v.len(),
            ColumnData::Date(v) => v.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn kind(&self) -> Kind {
        match self {
            ColumnData::Number(_) => Kind::Number,
            ColumnData::Text(_) => Kind::Text,
            ColumnData::YesNo(_) => Kind::YesNo,
            ColumnData::Date(_) => Kind::Date,
        }
    }

    pub fn is_missing(&self, row: usize) -> bool {
        match self {
            ColumnData::Number(v) => v[row].is_none(),
            ColumnData::Text(v) => v[row].is_none(),
            ColumnData::YesNo(v) => v[row].is_none(),
            ColumnData::Date(v) => v[row].is_none(),
        }
    }

    /// The value as Epi Info would print it: "Yes"/"No", ISO dates, numbers
    /// without trailing zeros; `None` when missing.
    pub fn display(&self, row: usize) -> Option<String> {
        match self {
            ColumnData::Number(v) => v[row].map(fmt_number),
            ColumnData::Text(v) => v[row].clone(),
            ColumnData::YesNo(v) => v[row].map(|b| if b { "Yes" } else { "No" }.to_string()),
            ColumnData::Date(v) => v[row].map(|d| d.to_string()),
        }
    }
}

fn fmt_number(x: f64) -> String {
    if x.fract() == 0.0 && x.abs() < 1e15 {
        format!("{}", x as i64)
    } else {
        format!("{x}")
    }
}

/// Value labels: stored code → text to show, e.g. "1" → "Male" (Epi Info
/// comment-legal fields) or "0" → "Always" (option fields).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ValueLabels(pub Vec<(String, String)>);

impl ValueLabels {
    /// The label for a stored code; codes match as text or as numbers
    /// ("1" matches "1.0").
    pub fn get(&self, code: &str) -> Option<&str> {
        let code = code.trim();
        let num = code.parse::<f64>().ok();
        self.0
            .iter()
            .find(|(c, _)| c == code || (num.is_some() && c.parse::<f64>().ok() == num))
            .map(|(_, l)| l.as_str())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Column {
    pub name: String,
    pub data: ColumnData,
    /// Labels for coded values, when the source defines them.
    pub labels: Option<ValueLabels>,
}

impl Column {
    pub fn new(name: impl Into<String>, data: ColumnData) -> Column {
        Column { name: name.into(), data, labels: None }
    }

    /// The value to show: its label if it has one, else as stored; `None`
    /// when missing.
    pub fn label(&self, row: usize) -> Option<String> {
        let shown = self.data.display(row)?;
        match &self.labels {
            Some(l) => Some(l.get(&shown).map_or(shown, str::to_string)),
            None => Some(shown),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Dataset {
    pub columns: Vec<Column>,
}

impl Dataset {
    pub fn rows(&self) -> usize {
        self.columns.first().map_or(0, |c| c.data.len())
    }

    /// Find a column by name, ignoring case (as Epi Info does).
    pub fn column(&self, name: &str) -> Option<&Column> {
        self.columns.iter().find(|c| c.name.eq_ignore_ascii_case(name))
    }

    pub fn names(&self) -> Vec<&str> {
        self.columns.iter().map(|c| c.name.as_str()).collect()
    }
}

/// Errors from reading data.
#[derive(Debug)]
pub enum DataError {
    Io(std::io::Error),
    Csv(String),
    Sql(String),
    Format(String),
}

impl std::fmt::Display for DataError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DataError::Io(e) => write!(f, "{e}"),
            DataError::Csv(e) => write!(f, "CSV: {e}"),
            DataError::Sql(e) => write!(f, "database: {e}"),
            DataError::Format(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for DataError {}

impl From<std::io::Error> for DataError {
    fn from(e: std::io::Error) -> Self {
        DataError::Io(e)
    }
}
