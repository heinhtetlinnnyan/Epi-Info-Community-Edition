//! Read Microsoft Access (.mdb) files, the format of Epi Info 7 projects.
//!
//! There is no maintained pure-Rust Access reader, so this uses mdbtools
//! (`mdb-schema`, `mdb-tables`, `mdb-export`; Ubuntu package `mdbtools`): the
//! file is converted once into a temporary SQLite database, and the SQLite
//! readers (including the Epi Info form reader) do the rest. The temporary
//! file is removed when the [`MdbProject`] is dropped.

use crate::sqlite;
use crate::{DataError, Dataset};
use rusqlite::Connection;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

/// An Access file converted to SQLite for reading.
pub struct MdbProject {
    sqlite_path: PathBuf,
}

/// Whether mdbtools is installed.
pub fn mdbtools_available() -> bool {
    Command::new("mdb-ver").arg("--version").output().is_ok_and(|o| o.status.success())
}

fn run(cmd: &str, args: &[&std::ffi::OsStr]) -> Result<String, DataError> {
    let out = Command::new(cmd).args(args).output().map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            DataError::Format(format!(
                "{cmd} not found: reading Access (.mdb) files needs mdbtools (sudo apt install mdbtools)"
            ))
        } else {
            DataError::Io(e)
        }
    })?;
    if !out.status.success() {
        return Err(DataError::Format(format!("{cmd} failed: {}", String::from_utf8_lossy(&out.stderr).trim())));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

impl MdbProject {
    /// The SQLite copy of the Access file (all tables, same layout).
    pub fn sqlite_file(&self) -> &Path {
        &self.sqlite_path
    }

    /// Convert `path` (an .mdb file) into a temporary SQLite database.
    pub fn open(path: &Path) -> Result<MdbProject, DataError> {
        if !path.is_file() {
            return Err(DataError::Format(format!("{} is not a file", path.display())));
        }
        static N: AtomicU64 = AtomicU64::new(0);
        let sqlite_path = std::env::temp_dir().join(format!(
            "epi-mdb-{}-{}.db",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        let project = MdbProject { sqlite_path };
        let _ = std::fs::remove_file(&project.sqlite_path);
        let conn = Connection::open(&project.sqlite_path).map_err(|e| DataError::Sql(e.to_string()))?;
        let p = path.as_os_str();

        // Schema: plain tables only (no indexes or constraints, which only slow
        // the load and can trip on Access quirks).
        let schema = run(
            "mdb-schema",
            &[
                "--no-drop-table".as_ref(),
                "--no-not-null".as_ref(),
                "--no-default-values".as_ref(),
                "--no-not_empty".as_ref(),
                "--no-comments".as_ref(),
                "--no-indexes".as_ref(),
                "--no-relations".as_ref(),
                p,
                "sqlite".as_ref(),
            ],
        )?;
        conn.execute_batch(&schema).map_err(|e| DataError::Sql(format!("schema: {e}")))?;

        let tables = run("mdb-tables", &["-1".as_ref(), p])?;
        for table in tables.lines().map(str::trim).filter(|t| !t.is_empty()) {
            // One table at a time, so memory stays at about one table's size.
            let inserts = run(
                "mdb-export",
                &[
                    "-I".as_ref(),
                    "sqlite".as_ref(),
                    "-D".as_ref(),
                    "%Y-%m-%d %H:%M:%S".as_ref(),
                    "-T".as_ref(),
                    "%Y-%m-%d %H:%M:%S".as_ref(),
                    "-b".as_ref(),
                    "strip".as_ref(),
                    p,
                    table.as_ref(),
                ],
            )?;
            conn.execute_batch(&format!("BEGIN;\n{inserts}\nCOMMIT;"))
                .map_err(|e| DataError::Sql(format!("table {table}: {e}")))?;
        }
        Ok(project)
    }

    pub fn tables(&self) -> Result<Vec<String>, DataError> {
        sqlite::list_tables(&self.sqlite_path)
    }

    pub fn forms(&self) -> Result<Vec<String>, DataError> {
        sqlite::list_forms(&self.sqlite_path)
    }

    pub fn read_form(&self, form: &str) -> Result<Dataset, DataError> {
        sqlite::read_form(&self.sqlite_path, form)
    }

    pub fn read_form_scoped(&self, form: &str, scope: sqlite::Scope) -> Result<Dataset, DataError> {
        sqlite::read_form_scoped(&self.sqlite_path, form, scope)
    }

    pub fn read_table(&self, table: &str) -> Result<Dataset, DataError> {
        sqlite::read_table(&self.sqlite_path, table)
    }
}

impl Drop for MdbProject {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.sqlite_path);
    }
}
