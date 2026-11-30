//! Read SQLite databases: any table, or an Epi Info 7 form.
//!
//! An Epi Info 7 form ("view") is stored as a base data table T (UniqueKey,
//! RECSTATUS, GlobalRecordId, save stamps) plus one table per page, `T<PageId>`,
//! all keyed by GlobalRecordId. T is the fields' `DataTableName` in
//! `metaFields` (often the form's name, but not always: Cholera's
//! "Questionnaire" form lives in `Questionnaire_DataEntry`). `metaFields` gives each field's
//! type, page and tab order; `metaPages` gives the page order. Records with
//! RECSTATUS = 0 are deleted and are left out, as in Epi Info's READ.

use crate::csv_reader::infer;
use crate::{Column, ColumnData, DataError, Dataset, Date, DateTime, Kind, ValueLabels};
use rusqlite::types::Value;
use rusqlite::{Connection, OpenFlags};
use std::collections::HashMap;
use std::path::Path;

fn sql(e: rusqlite::Error) -> DataError {
    DataError::Sql(e.to_string())
}

fn open(path: &Path) -> Result<Connection, DataError> {
    Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX)
        .map_err(sql)
}

/// Quote an identifier for SQLite.
fn ident(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

/// The tables in the database, in name order.
pub fn list_tables(path: &Path) -> Result<Vec<String>, DataError> {
    let conn = open(path)?;
    let mut st = conn
        .prepare("SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name")
        .map_err(sql)?;
    let names = st.query_map([], |r| r.get::<_, String>(0)).map_err(sql)?.collect::<Result<_, _>>().map_err(sql)?;
    Ok(names)
}

/// The Epi Info forms in the database (from `metaViews`), or none if it is
/// not an Epi Info project.
pub fn list_forms(path: &Path) -> Result<Vec<String>, DataError> {
    let conn = open(path)?;
    if !has_table(&conn, "metaViews")? {
        return Ok(Vec::new());
    }
    let mut st = conn.prepare("SELECT Name FROM metaViews ORDER BY ViewId").map_err(sql)?;
    let names = st.query_map([], |r| r.get::<_, String>(0)).map_err(sql)?.collect::<Result<_, _>>().map_err(sql)?;
    Ok(names)
}

fn has_table(conn: &Connection, name: &str) -> Result<bool, DataError> {
    conn.query_row(
        "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = ?1 COLLATE NOCASE",
        [name],
        |r| r.get::<_, i64>(0),
    )
    .map(|n| n > 0)
    .map_err(sql)
}

fn as_text(v: Value) -> Option<String> {
    match v {
        Value::Null => None,
        Value::Integer(i) => Some(i.to_string()),
        Value::Real(x) => Some(x.to_string()),
        Value::Text(s) if s.trim().is_empty() => None,
        Value::Text(s) => Some(s),
        Value::Blob(_) => None,
    }
}

/// Read a whole table; each column's kind is detected from its values, as
/// for CSV files.
pub fn read_table(path: &Path, table: &str) -> Result<Dataset, DataError> {
    let conn = open(path)?;
    let mut st = conn.prepare(&format!("SELECT * FROM {}", ident(table))).map_err(sql)?;
    let names: Vec<String> = st.column_names().iter().map(|s| s.to_string()).collect();
    let mut raw: Vec<Vec<Option<String>>> = vec![Vec::new(); names.len()];
    let mut rows = st.query([]).map_err(sql)?;
    while let Some(row) = rows.next().map_err(sql)? {
        for (i, col) in raw.iter_mut().enumerate() {
            col.push(as_text(row.get::<_, Value>(i).map_err(sql)?));
        }
    }
    Ok(Dataset {
        columns: names
            .into_iter()
            .zip(raw)
            .map(|(name, values)| Column::new(name, infer(values)))
            .collect(),
    })
}

/// What kind of column an Epi Info field type becomes, or `None` for fields
/// that hold no data (labels, buttons, groups, grids, mirrors, relates...).
fn field_kind(field_type_id: i64) -> Option<Kind> {
    match field_type_id {
        5 => Some(Kind::Number),
        7 => Some(Kind::Date),
        9 => Some(Kind::DateTime),
        10 | 11 => Some(Kind::YesNo),
        1 | 3 | 4 | 6 | 8 | 12 | 17 | 18 | 19 | 25 => Some(Kind::Text),
        _ => None,
    }
}

struct Field {
    name: String,
    kind: Kind,
    table: String,
    labels: Option<ValueLabels>,
}

/// Read an Epi Info 7 form: one row per non-deleted record, one column per
/// data field in form order (pages by position, fields by tab order), plus
/// `UniqueKey` first.
pub fn read_form(path: &Path, form: &str) -> Result<Dataset, DataError> {
    read_form_scoped(path, form, Scope::Undeleted)
}

/// Which records READ takes from an Epi Info project (Analysis SET PROCESS).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Scope {
    /// Records not marked deleted (the default).
    #[default]
    Undeleted,
    /// Only records marked deleted (RECSTATUS = 0).
    Deleted,
    /// All records.
    Both,
}

/// [`read_form`], choosing deleted, undeleted or all records.
pub fn read_form_scoped(path: &Path, form: &str, scope: Scope) -> Result<Dataset, DataError> {
    let conn = open(path)?;
    let view_id: i64 = conn
        .query_row("SELECT ViewId FROM metaViews WHERE Name = ?1 COLLATE NOCASE", [form], |r| r.get(0))
        .map_err(|_| DataError::Format(format!("no form called \"{form}\" in this project")))?;

    // Older or hand-made projects may lack some metaFields columns: use NULL.
    let optional = |c: &str| -> Result<String, DataError> {
        let has = conn
            .prepare("SELECT 1 FROM pragma_table_info('metaFields') WHERE name = ?1 COLLATE NOCASE")
            .and_then(|mut s| s.exists([c]))
            .map_err(sql)?;
        Ok(if has { format!("f.{c}") } else { "NULL".into() })
    };
    let (dtn, src, txt, list) =
        (optional("DataTableName")?, optional("SourceTableName")?, optional("TextColumnName")?, optional("List")?);
    let mut st = conn
        .prepare(&format!(
            "SELECT f.Name, f.FieldTypeId, f.PageId, {dtn}, {src}, {txt}, {list} FROM metaFields f
             LEFT JOIN metaPages p ON p.PageId = f.PageId
             WHERE f.ViewId = ?1 AND f.PageId IS NOT NULL
             ORDER BY p.Position, f.TabIndex, f.FieldId"
        ))
        .map_err(sql)?;
    type Row = (String, i64, i64, Option<String>, Option<String>, Option<String>, Option<String>);
    let rows: Vec<Row> = st
        .query_map([view_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)))
        .map_err(sql)?
        .filter_map(Result::ok)
        .collect();
    // The data table: the fields' DataTableName (the form's name if unset).
    let base = rows
        .iter()
        .find_map(|r| r.3.clone().filter(|t| !t.is_empty()))
        .unwrap_or_else(|| form.to_string());
    let mut fields: Vec<Field> = Vec::new();
    for (name, ty, page, _, src, txt, list) in rows {
        let Some(kind) = field_kind(ty) else { continue };
        let labels = match ty {
            19 => comment_legal_labels(&conn, src.as_deref(), txt.as_deref())?,
            12 => list.as_deref().map(option_labels),
            _ => None,
        };
        fields.push(Field { name, kind, table: format!("{base}{page}"), labels });
    }

    // Forms in a parent-child link show their keys (so RELATE can join
    // them): a parent its GlobalRecordId, a child its FKEY.
    let is_parent: bool = conn
        .query_row("SELECT COUNT(*) FROM metaFields WHERE ViewId = ?1 AND FieldTypeId = 20", [view_id], |r| r.get::<_, i64>(0))
        .unwrap_or(0)
        > 0;
    let is_child: bool = conn
        .query_row("SELECT COUNT(*) FROM metaFields WHERE FieldTypeId = 20 AND RelatedViewId = ?1", [view_id], |r| r.get::<_, i64>(0))
        .unwrap_or(0)
        > 0;
    // Active records, in entry order. A form nobody has entered data into
    // yet has no data table: its columns come back with no rows.
    let records: Vec<(i64, String, Option<String>)> = if has_table(&conn, &base)? {
        let fkey = if is_child { "FKEY" } else { "NULL" };
        let mut st = conn
            .prepare(&format!(
                "SELECT UniqueKey, GlobalRecordId, {fkey} FROM {} WHERE {} ORDER BY UniqueKey",
                ident(&base),
                match scope {
                    Scope::Undeleted => "RECSTATUS <> 0 OR RECSTATUS IS NULL",
                    Scope::Deleted => "RECSTATUS = 0",
                    Scope::Both => "1",
                }
            ))
            .map_err(sql)?;
        let r = st
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .map_err(sql)?
            .collect::<Result<_, _>>()
            .map_err(sql)?;
        r
    } else {
        Vec::new()
    };
    let row_of: HashMap<&str, usize> = records.iter().enumerate().map(|(i, (_, g, _))| (g.as_str(), i)).collect();
    let n = records.len();

    // Read each page table once, then place values by GlobalRecordId.
    let mut by_table: HashMap<&str, Vec<&Field>> = HashMap::new();
    for f in &fields {
        by_table.entry(f.table.as_str()).or_default().push(f);
    }
    let mut values: HashMap<String, Vec<Value>> = HashMap::new();
    for (table, fs) in by_table {
        if !has_table(&conn, table)? {
            continue;
        }
        let cols: Vec<String> = fs.iter().map(|f| ident(&f.name)).collect();
        let mut st = conn
            .prepare(&format!("SELECT GlobalRecordId, {} FROM {}", cols.join(", "), ident(table)))
            .map_err(sql)?;
        let mut out: Vec<Vec<Value>> = vec![vec![Value::Null; n]; fs.len()];
        let mut rows = st.query([]).map_err(sql)?;
        while let Some(row) = rows.next().map_err(sql)? {
            let gid: String = row.get(0).map_err(sql)?;
            if let Some(&i) = row_of.get(gid.as_str()) {
                for (k, col) in out.iter_mut().enumerate() {
                    col[i] = row.get(k + 1).map_err(sql)?;
                }
            }
        }
        for (f, col) in fs.iter().zip(out) {
            values.insert(f.name.to_ascii_lowercase(), col);
        }
    }

    let mut columns = vec![Column::new(
        "UniqueKey",
        ColumnData::Number(records.iter().map(|(k, _, _)| Some(*k as f64)).collect()),
    )];
    if is_parent {
        columns.push(Column::new("GlobalRecordId", ColumnData::Text(records.iter().map(|(_, g, _)| Some(g.clone())).collect())));
    }
    if is_child {
        columns.push(Column::new("FKEY", ColumnData::Text(records.iter().map(|(_, _, f)| f.clone()).collect())));
    }
    for f in &fields {
        let vals = match values.remove(&f.name.to_ascii_lowercase()) {
            Some(v) => v,
            None if n == 0 => Vec::new(), // no data yet: keep the column, empty
            None => continue,             // field without a data column
        };
        columns.push(Column { name: f.name.clone(), data: convert(f.kind, vals), labels: f.labels.clone() });
    }
    Ok(Dataset { columns })
}

/// Labels of a comment-legal field: its code table holds entries such as
/// "1- Male"; records store the code before the hyphen ("1").
fn comment_legal_labels(
    conn: &Connection,
    table: Option<&str>,
    column: Option<&str>,
) -> Result<Option<ValueLabels>, DataError> {
    let (Some(table), Some(column)) = (table, column) else { return Ok(None) };
    if !has_table(conn, table)? {
        return Ok(None);
    }
    let mut st = conn.prepare(&format!("SELECT {} FROM {}", ident(column), ident(table))).map_err(sql)?;
    let entries: Vec<String> =
        st.query_map([], |r| r.get::<_, Option<String>>(0)).map_err(sql)?.filter_map(|r| r.ok().flatten()).collect();
    let pairs: Vec<(String, String)> = entries
        .iter()
        .filter_map(|e| {
            let (code, label) = e.split_once('-')?;
            let (code, label) = (code.trim(), label.trim());
            (!code.is_empty() && !label.is_empty()).then(|| (code.to_string(), label.to_string()))
        })
        .collect();
    Ok((!pairs.is_empty()).then_some(ValueLabels(pairs)))
}

/// Labels of an option field: `List` holds "Always,Sometimes,Never||<layout>";
/// records store the chosen option's position, from 0.
fn option_labels(list: &str) -> ValueLabels {
    let names = list.split("||").next().unwrap_or("");
    ValueLabels(names.split(',').enumerate().map(|(i, n)| (i.to_string(), n.trim().to_string())).collect())
}

/// Convert stored values to the field's kind. Yes/No fields hold 1 (Yes) and
/// 0 (No); checkboxes hold 1 or, from Access, -1 for checked.
fn convert(kind: Kind, vals: Vec<Value>) -> ColumnData {
    let num = |v: &Value| match v {
        Value::Integer(i) => Some(*i as f64),
        Value::Real(x) => Some(*x),
        Value::Text(s) => s.trim().parse().ok(),
        _ => None,
    };
    match kind {
        Kind::Number => ColumnData::Number(vals.iter().map(num).collect()),
        Kind::YesNo => ColumnData::YesNo(vals.iter().map(|v| num(v).map(|x| x != 0.0)).collect()),
        Kind::Date => ColumnData::Date(
            vals.into_iter()
                .map(|v| match v {
                    Value::Text(s) => Date::parse(&s),
                    _ => None,
                })
                .collect(),
        ),
        Kind::DateTime => ColumnData::DateTime(
            vals.into_iter()
                .map(|v| match v {
                    Value::Text(s) => DateTime::parse(&s),
                    _ => None,
                })
                .collect(),
        ),
        Kind::Text => ColumnData::Text(vals.into_iter().map(as_text).collect()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn option_list_labels() {
        let l = option_labels("Always,Sometimes,Never,Dont know||.02362:.01538,.02362:.12821");
        assert_eq!(l.get("0"), Some("Always"));
        assert_eq!(l.get("3"), Some("Dont know"));
        assert_eq!(l.get("3.0"), Some("Dont know")); // stored as a number
        assert_eq!(l.get("4"), None);
    }
}
