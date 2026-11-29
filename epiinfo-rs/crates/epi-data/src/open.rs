//! Open any supported file as a dataset, choosing the reader from the file
//! extension: .csv, .xlsx/.xls/.xlsb/.ods, .db/.sqlite/.sqlite3, .mdb.
//!
//! `what` names the form, table or sheet. When it is `None`: a project with
//! exactly one Epi Info form opens that form; a spreadsheet opens its first
//! sheet; otherwise the error lists what there is to choose from.

use crate::mdb::MdbProject;
use crate::{csv_reader, excel, sqlite, DataError, Dataset};
use std::path::Path;

pub fn open(path: &Path, what: Option<&str>) -> Result<Dataset, DataError> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "csv" | "txt" => csv_reader::read_csv_path(path),
        "xlsx" | "xls" | "xlsb" | "xlsm" | "ods" => excel::read_sheet(path, what),
        "db" | "sqlite" | "sqlite3" => {
            let forms = sqlite::list_forms(path)?;
            let tables = sqlite::list_tables(path)?;
            pick(what, &forms, &tables, |f| sqlite::read_form(path, f), |t| sqlite::read_table(path, t))
        }
        "mdb" => {
            let p = MdbProject::open(path)?;
            let forms = p.forms()?;
            let tables = p.tables()?;
            pick(what, &forms, &tables, |f| p.read_form(f), |t| p.read_table(t))
        }
        _ => Err(DataError::Format(format!(
            "don't know how to read \"{}\" (use .csv, .xlsx, .xls, .ods, .db or .mdb)",
            path.display()
        ))),
    }
}

/// Forms first (by name, any case), then raw tables.
fn pick(
    what: Option<&str>,
    forms: &[String],
    tables: &[String],
    read_form: impl Fn(&str) -> Result<Dataset, DataError>,
    read_table: impl Fn(&str) -> Result<Dataset, DataError>,
) -> Result<Dataset, DataError> {
    match what {
        Some(w) => {
            if let Some(f) = forms.iter().find(|f| f.eq_ignore_ascii_case(w)) {
                read_form(f)
            } else if let Some(t) = tables.iter().find(|t| t.eq_ignore_ascii_case(w)) {
                read_table(t)
            } else {
                Err(DataError::Format(format!("no form or table called \"{w}\"; forms: {}", forms.join(", "))))
            }
        }
        None if forms.len() == 1 => read_form(&forms[0]),
        None if forms.is_empty() && tables.len() == 1 => read_table(&tables[0]),
        None if !forms.is_empty() => Err(DataError::Format(format!(
            "this project has several forms; choose one: {}",
            forms.join(", ")
        ))),
        None => Err(DataError::Format(format!("choose a table: {}", tables.join(", ")))),
    }
}
