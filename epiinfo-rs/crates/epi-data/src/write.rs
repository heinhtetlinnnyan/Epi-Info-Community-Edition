//! Write a dataset out (Analysis WRITE): a CSV file ("Text") or a table in
//! a SQLite database (Epi Info 7's own format is a database too).
//!
//! Values are written as Epi Info shows them — numbers, "Yes"/"No", dates
//! as YYYY-MM-DD, date-times as YYYY-MM-DD HH:MM:SS, empty when missing —
//! so reading the file back gives the same kinds of columns. Value labels
//! are not stored. REPLACE overwrites; APPEND adds records, matching columns
//! by name (any case); without either, an existing file or table is left
//! alone with an error, as Epi Info does.

use crate::{ColumnData, DataError, Dataset};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteMode {
    /// Fail if the file or table exists.
    New,
    Replace,
    Append,
}

fn io(e: impl std::fmt::Display) -> DataError {
    DataError::Format(e.to_string())
}

/// The record's values as text (None = missing), in column order.
fn row_text(data: &Dataset, i: usize) -> Vec<Option<String>> {
    data.columns.iter().map(|c| c.data.display(i)).collect()
}

/// For APPEND: where each of the existing columns comes from in `data`.
/// Columns of `data` the target lacks are an error (nothing is dropped
/// silently); target columns `data` lacks stay empty.
fn match_columns(existing: &[String], data: &Dataset) -> Result<Vec<Option<usize>>, DataError> {
    let extra: Vec<&str> = data
        .columns
        .iter()
        .filter(|c| !existing.iter().any(|e| e.eq_ignore_ascii_case(&c.name)))
        .map(|c| c.name.as_str())
        .collect();
    if !extra.is_empty() {
        return Err(DataError::Format(format!(
            "cannot APPEND: the target has no column for {}; use REPLACE, or leave them out of the WRITE",
            extra.join(", ")
        )));
    }
    Ok(existing.iter().map(|e| data.columns.iter().position(|c| c.name.eq_ignore_ascii_case(e))).collect())
}

/// Write `data` to a CSV file; returns the number of records written.
pub fn write_csv(path: &Path, data: &Dataset, mode: WriteMode) -> Result<usize, DataError> {
    let exists = path.exists();
    if exists && mode == WriteMode::New {
        return Err(DataError::Format(format!("\"{}\" already exists; use WRITE REPLACE or WRITE APPEND", path.display())));
    }
    let n = data.rows();
    if exists && mode == WriteMode::Append {
        let header: Vec<String> = csv::Reader::from_path(path).map_err(io)?.headers().map_err(io)?.iter().map(str::to_string).collect();
        let map = match_columns(&header, data)?;
        let file = std::fs::OpenOptions::new().append(true).open(path).map_err(io)?;
        let mut w = csv::WriterBuilder::new().has_headers(false).from_writer(file);
        for i in 0..n {
            let vals = row_text(data, i);
            w.write_record(map.iter().map(|m| m.and_then(|j| vals[j].clone()).unwrap_or_default())).map_err(io)?;
        }
        w.flush().map_err(io)?;
        return Ok(n);
    }
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(io)?;
    }
    let mut w = csv::Writer::from_path(path).map_err(io)?;
    w.write_record(data.columns.iter().map(|c| c.name.as_str())).map_err(io)?;
    for i in 0..n {
        w.write_record(row_text(data, i).into_iter().map(Option::unwrap_or_default)).map_err(io)?;
    }
    w.flush().map_err(io)?;
    Ok(n)
}

fn quote(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

/// Write `data` as table `table` of a SQLite database (created if needed);
/// returns the number of records written. Numbers are stored as REAL,
/// everything else as TEXT.
pub fn write_sqlite(path: &Path, table: &str, data: &Dataset, mode: WriteMode) -> Result<usize, DataError> {
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(io)?;
    }
    let mut conn = rusqlite::Connection::open(path).map_err(io)?;
    let existing: Vec<String> = {
        let mut st = conn.prepare(&format!("PRAGMA table_info({})", quote(table))).map_err(io)?;
        let cols = st.query_map([], |r| r.get::<_, String>(1)).map_err(io)?.collect::<Result<Vec<_>, _>>().map_err(io)?;
        cols
    };
    let tx = conn.transaction().map_err(io)?;
    let names: Vec<String> = if existing.is_empty() || mode == WriteMode::Replace {
        if !existing.is_empty() {
            tx.execute(&format!("DROP TABLE {}", quote(table)), []).map_err(io)?;
        }
        let cols: Vec<String> = data
            .columns
            .iter()
            .map(|c| format!("{} {}", quote(&c.name), if matches!(c.data, ColumnData::Number(_)) { "REAL" } else { "TEXT" }))
            .collect();
        tx.execute(&format!("CREATE TABLE {} ({})", quote(table), cols.join(", ")), []).map_err(io)?;
        data.columns.iter().map(|c| c.name.clone()).collect()
    } else if mode == WriteMode::New {
        return Err(DataError::Format(format!("table \"{table}\" already exists in \"{}\"; use WRITE REPLACE or WRITE APPEND", path.display())));
    } else {
        existing
    };
    let map = match_columns(&names, data)?;
    {
        let marks = vec!["?"; names.len()].join(", ");
        let cols = names.iter().map(|n| quote(n)).collect::<Vec<_>>().join(", ");
        let mut ins = tx.prepare(&format!("INSERT INTO {} ({cols}) VALUES ({marks})", quote(table))).map_err(io)?;
        for i in 0..data.rows() {
            let vals: Vec<rusqlite::types::Value> = map
                .iter()
                .map(|m| match m {
                    None => rusqlite::types::Value::Null,
                    Some(j) => match &data.columns[*j].data {
                        ColumnData::Number(v) => v[i].map_or(rusqlite::types::Value::Null, rusqlite::types::Value::Real),
                        other => other.display(i).map_or(rusqlite::types::Value::Null, rusqlite::types::Value::Text),
                    },
                })
                .collect();
            ins.execute(rusqlite::params_from_iter(vals)).map_err(io)?;
        }
    }
    tx.commit().map_err(io)?;
    Ok(data.rows())
}
