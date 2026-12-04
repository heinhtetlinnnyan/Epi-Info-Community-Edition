//! Chapter 13 file and table deletion. Resolve targets before asking for confirmation.
use epi_data::db::Db;
use std::path::{Path, PathBuf};

pub(super) fn files(base: &Path, pattern: &str, active: Option<&Path>) -> Result<Vec<PathBuf>, String> {
    let target = epi_data::resolve(base, pattern);
    let name = target.file_name().and_then(|n| n.to_str()).ok_or("Choose a file.")?;
    let mut paths = Vec::new();
    if name.contains(['*','?']) {
        if Path::new(name).extension().is_none_or(|e| e.to_string_lossy().contains(['*','?'])) {
            return Err("Give the wildcard a fixed file extension, for example *.csv.".into());
        }
        let parent = target.parent().unwrap_or(base);
        for entry in std::fs::read_dir(parent).map_err(|e| e.to_string())? {
            let entry = entry.map_err(|e| e.to_string())?;
            if super::interp::like(&entry.file_name().to_string_lossy(), name) { paths.push(entry.path()); }
        }
    } else { paths.push(target); }
    if paths.is_empty() { return Err("No matching files.".into()); }
    let in_use = active.and_then(|p| p.canonicalize().ok());
    for path in &paths {
        let real = path.canonicalize().map_err(|e| format!("{}: {e}",path.display()))?;
        if !real.is_file() || Some(&real) == in_use.as_ref() {
            return Err(format!("{} is a directory or the open data source.",path.display()));
        }
    }
    paths.sort();
    Ok(paths)
}

/// Work only on ordinary SQLite tables. Project forms and their backing tables
/// have relationships that must be handled by the Form Designer.
pub(super) fn table(path: &Path, name: &str, keep: bool) -> Result<(), String> {
    if !path.is_file() { return Err("Choose an existing SQLite database.".into()); }
    let db = Db::sqlite(path).map_err(|e| e.to_string())?;
    let tx = db.begin().map_err(|e| e.to_string())?;
    if db.has_table("metaViews").map_err(|e| e.to_string())? {
        return Err("Use Designer to change tables in a form project.".into());
    }
    let name = db.table(name).map_err(|e| e.to_string())?.ok_or("Unknown table.")?;
    let quoted = format!("\"{}\"", name.replace('"', "\"\""));
    if keep {
        if db.columns(&name).map_err(|e| e.to_string())?.iter().any(|c| c.eq_ignore_ascii_case("RECSTATUS")) {
            db.batch(&format!("ALTER TABLE {quoted} DROP COLUMN RECSTATUS")).map_err(|e| e.to_string())?;
        }
    } else {
        db.batch(&format!("DROP TABLE {quoted}")).map_err(|e| e.to_string())?;
    }
    tx.commit().map_err(|e| e.to_string())
}
