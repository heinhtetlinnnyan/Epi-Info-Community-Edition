//! Read a CSV file (with a header row) into a [`Dataset`].
//!
//! Each column's kind is detected from its non-missing values, in this order:
//! yes/no (only Yes/No/True/False/Y/N, any case), number, date-time (dates
//! with a time of day), date, otherwise text. 1/0 columns stay numbers. Missing: an empty cell, `NA`, `.` or `(.)`.

use crate::{Column, ColumnData, DataError, Dataset, Date, DateTime};
use std::io::Read;
use std::path::Path;

pub fn read_csv_path(path: &Path) -> Result<Dataset, DataError> {
    read_csv(std::fs::File::open(path)?)
}

pub fn read_csv(reader: impl Read) -> Result<Dataset, DataError> {
    let mut rdr = csv::ReaderBuilder::new().flexible(false).trim(csv::Trim::All).from_reader(reader);
    let headers: Vec<String> = rdr
        .headers()
        .map_err(|e| DataError::Csv(e.to_string()))?
        .iter()
        .map(str::to_string)
        .collect();
    if headers.is_empty() {
        return Err(DataError::Format("the file has no header row".into()));
    }
    let mut raw: Vec<Vec<Option<String>>> = vec![Vec::new(); headers.len()];
    for rec in rdr.records() {
        let rec = rec.map_err(|e| DataError::Csv(e.to_string()))?;
        for (col, cell) in raw.iter_mut().zip(rec.iter()) {
            col.push(if is_missing(cell) { None } else { Some(cell.to_string()) });
        }
    }
    let columns = headers
        .into_iter()
        .enumerate()
        .map(|(i, name)| Column::new(unique_name(&name, i), infer(std::mem::take(&mut raw[i]))))
        .collect();
    Ok(Dataset { columns })
}

fn unique_name(name: &str, i: usize) -> String {
    if name.is_empty() { format!("Column{}", i + 1) } else { name.to_string() }
}

fn is_missing(s: &str) -> bool {
    matches!(s, "" | "NA" | "." | "(.)")
}

fn yes_no(s: &str) -> Option<bool> {
    match s.to_ascii_lowercase().as_str() {
        "yes" | "true" | "y" => Some(true),
        "no" | "false" | "n" => Some(false),
        _ => None,
    }
}

/// Pick the column's kind from its values.
pub fn infer(values: Vec<Option<String>>) -> ColumnData {
    let present = || values.iter().flatten();
    if present().next().is_none() {
        return ColumnData::Text(values);
    }
    if present().all(|v| yes_no(v).is_some()) {
        return ColumnData::YesNo(values.iter().map(|v| v.as_deref().and_then(yes_no)).collect());
    }
    // codes with a leading zero (phone numbers, IDs like 007) stay text
    let leading_zero = |v: &String| {
        let t = v.trim().trim_start_matches(['-', '+']);
        t.len() > 1 && t.starts_with('0') && t.as_bytes()[1].is_ascii_digit()
    };
    if present().all(|v| v.parse::<f64>().is_ok_and(f64::is_finite)) && !present().any(leading_zero) {
        return ColumnData::Number(values.iter().map(|v| v.as_deref().and_then(|s| s.parse().ok())).collect());
    }
    // Dates with a time of day anywhere make a date-time column.
    if present().all(|v| DateTime::parse(v).is_some()) && present().any(|v| DateTime::has_time(v)) {
        return ColumnData::DateTime(values.iter().map(|v| v.as_deref().and_then(DateTime::parse)).collect());
    }
    if present().all(|v| Date::parse(v).is_some()) {
        return ColumnData::Date(values.iter().map(|v| v.as_deref().and_then(Date::parse)).collect());
    }
    ColumnData::Text(values)
}
