//! The entry logic without the window: the record being edited as text
//! boxes, turned into values and checked on save; moving between records;
//! a demo project. Tested on its own.

use epi_data::project::{comment_code, parse_entry, validate, FieldDef, FieldType, FieldValue, Form, Project, RecordId};
use epi_data::DataError;
use std::path::Path;

/// What is typed in each field of the form (same order as `form.fields`):
/// text as typed; "Yes"/"No"/"" for yes/no and checkboxes; the option's
/// position for options; the full entry for comment legal.
pub type Buffer = Vec<String>;

/// A field's stored value as the text the entry widget shows.
pub fn to_text(def: &FieldDef, v: &FieldValue) -> String {
    match v {
        FieldValue::Missing => String::new(),
        FieldValue::Text(t) if def.kind == FieldType::CommentLegal => {
            // stored as the code; shown as the whole "code- meaning"
            def.choices.iter().find(|c| comment_code(c) == t.trim()).cloned().unwrap_or_else(|| t.clone())
        }
        FieldValue::Text(t) => t.clone(),
        FieldValue::Number(x) => {
            if x.fract() == 0.0 && x.abs() < 1e15 { format!("{}", *x as i64) } else { format!("{x}") }
        }
        FieldValue::Date(d) => d.to_string(),
        FieldValue::DateTime(d) => d.to_string(),
        FieldValue::Bool(b) => if *b { "Yes" } else { "No" }.into(),
        FieldValue::Choice(i) => i.to_string(),
    }
}

/// An empty record.
pub fn blank(form: &Form) -> Buffer {
    vec![String::new(); form.fields.len()]
}

/// Load a record into a buffer.
pub fn load(project: &Project, form: &Form, global_id: &str) -> Result<Buffer, DataError> {
    let vals = project.load(form, global_id)?;
    Ok(form
        .fields
        .iter()
        .map(|f| vals.iter().find(|(n, _)| *n == f.def.name).map(|(_, v)| to_text(&f.def, v)).unwrap_or_default())
        .collect())
}

/// Turn the buffer into values, checking each field. Errors are per field
/// (index into `form.fields`, message).
pub fn values(form: &Form, buf: &Buffer) -> Result<Vec<(String, FieldValue)>, Vec<(usize, String)>> {
    let (mut out, mut errs) = (Vec::new(), Vec::new());
    for (i, f) in form.fields.iter().enumerate() {
        if !f.def.kind.has_data() {
            continue;
        }
        match parse_entry(f.def.kind, &buf[i]).and_then(|v| validate(&f.def, &v).map(|_| v)) {
            Ok(v) => out.push((f.def.name.clone(), v)),
            Err(e) => errs.push((i, e)),
        }
    }
    if errs.is_empty() { Ok(out) } else { Err(errs) }
}

/// Where the editor is: a saved record (its position in `records`) or a
/// new one not saved yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Position {
    Record(usize),
    New,
}

/// The state of entry into one form.
pub struct Entry {
    pub project: Project,
    pub form: Form,
    pub records: Vec<RecordId>,
    pub at: Position,
    pub buf: Buffer,
    /// What the buffer held when loaded (to know whether it changed).
    pub saved: Buffer,
    pub errors: Vec<(usize, String)>,
    pub page: usize,
}

impl Entry {
    pub fn open(project: Project, form_name: &str) -> Result<Entry, DataError> {
        let form = project.form(form_name)?;
        let records = project.records(&form)?;
        let mut e = Entry { buf: blank(&form), saved: blank(&form), project, form, records, at: Position::New, errors: Vec::new(), page: 0 };
        if !e.records.is_empty() {
            e.go(Position::Record(e.records.len() - 1))?;
        }
        Ok(e)
    }

    /// Re-read the form after its design changed; stays on the same record.
    pub fn reload(&mut self) -> Result<(), DataError> {
        self.form = self.project.form(&self.form.name)?;
        self.records = self.project.records(&self.form)?;
        self.errors.clear();
        self.page = self.page.min(self.form.pages.len().saturating_sub(1));
        let at = match self.at {
            Position::Record(i) if i < self.records.len() => Position::Record(i),
            Position::Record(_) if !self.records.is_empty() => Position::Record(self.records.len() - 1),
            _ => Position::New,
        };
        self.at = at;
        self.buf = match at {
            Position::Record(i) => load(&self.project, &self.form, &self.records[i].global_id)?,
            Position::New => blank(&self.form),
        };
        self.saved = if at == Position::New { blank(&self.form) } else { self.buf.clone() };
        Ok(())
    }

    pub fn changed(&self) -> bool {
        self.buf != self.saved
    }

    /// Save the record being edited (if it changed). On a problem, the
    /// field errors are kept and `false` returned.
    pub fn save(&mut self) -> Result<bool, DataError> {
        if !self.changed() {
            self.errors.clear();
            return Ok(true);
        }
        let vals = match values(&self.form, &self.buf) {
            Ok(v) => v,
            Err(errs) => {
                self.errors = errs;
                return Ok(false);
            }
        };
        let gid = match self.at {
            Position::Record(i) => Some(self.records[i].global_id.clone()),
            Position::New => None,
        };
        let gid = self.project.save(&self.form, gid.as_deref(), &vals)?;
        self.records = self.project.records(&self.form)?;
        if self.at == Position::New {
            self.at = Position::Record(self.records.iter().position(|r| r.global_id == gid).unwrap_or(self.records.len() - 1));
        }
        self.saved = self.buf.clone();
        self.errors.clear();
        Ok(true)
    }

    /// Move to another record (or a new one), saving this one first. Stays
    /// put (with errors shown) if it cannot be saved.
    pub fn go(&mut self, to: Position) -> Result<bool, DataError> {
        if !self.save()? {
            return Ok(false);
        }
        self.at = to;
        self.buf = match to {
            Position::Record(i) => load(&self.project, &self.form, &self.records[i].global_id)?,
            Position::New => blank(&self.form),
        };
        self.saved = if to == Position::New { blank(&self.form) } else { self.buf.clone() };
        self.page = 0;
        Ok(true)
    }

    pub fn next(&mut self) -> Result<bool, DataError> {
        match self.at {
            Position::Record(i) if i + 1 < self.records.len() => self.go(Position::Record(i + 1)),
            Position::Record(_) => self.go(Position::New),
            // a filled-in new record: save it and start the next one
            Position::New if self.changed() => self.go(Position::New),
            Position::New => Ok(true),
        }
    }

    pub fn previous(&mut self) -> Result<bool, DataError> {
        match self.at {
            Position::Record(i) if i > 0 => self.go(Position::Record(i - 1)),
            Position::New if !self.records.is_empty() => self.go(Position::Record(self.records.len() - 1)),
            _ => Ok(true),
        }
    }

    /// Mark the current record deleted, or restore it.
    pub fn toggle_deleted(&mut self) -> Result<(), DataError> {
        if let Position::Record(i) = self.at {
            let r = self.records[i].clone();
            self.project.set_deleted(&self.form, &r.global_id, !r.deleted)?;
            self.records = self.project.records(&self.form)?;
        }
        Ok(())
    }

    /// "Record 3 of 12", "New record".
    pub fn position_text(&self) -> String {
        match self.at {
            Position::Record(i) => format!("Record {} of {}", i + 1, self.records.len()),
            Position::New => format!("New record ({} saved)", self.records.len()),
        }
    }

    pub fn current_deleted(&self) -> bool {
        matches!(self.at, Position::Record(i) if self.records[i].deleted)
    }
}

/// A small outbreak form to try entry with (two pages, every field kind).
pub fn create_demo(path: &Path) -> Result<(), DataError> {
    let mut p = Project::create(path, "Demo")?;
    let f = p.add_form("Outbreak")?;
    let p1 = f.pages[0].page_id;
    let mut add = |page: i64, mut d: FieldDef, f: &dyn Fn(&mut FieldDef)| {
        f(&mut d);
        p.add_field("Outbreak", page, &d).map(|_| ())
    };
    add(p1, FieldDef::new("Heading1", "Case information", FieldType::Label), &|_| {})?;
    add(p1, FieldDef::new("CaseID", "Case ID", FieldType::Uppercase), &|d| {
        d.required = true;
        d.max_length = Some(12)
    })?;
    add(p1, FieldDef::new("Name", "Name", FieldType::Text), &|_| {})?;
    add(p1, FieldDef::new("Age", "Age (years)", FieldType::Number), &|d| {
        d.lower = Some("0".into());
        d.upper = Some("120".into())
    })?;
    add(p1, FieldDef::new("Sex", "Sex", FieldType::CommentLegal), &|d| d.choices = vec!["1- Male".into(), "2- Female".into()])?;
    add(p1, FieldDef::new("Village", "Village", FieldType::LegalValues), &|d| {
        d.choices = vec!["Loikaw".into(), "Demoso".into(), "Hpruso".into(), "Shadaw".into()]
    })?;
    let p2 = {
        drop(add);
        p.add_page("Outbreak", "Illness")?.page_id
    };
    let mut add = |page: i64, mut d: FieldDef, f: &dyn Fn(&mut FieldDef)| {
        f(&mut d);
        p.add_field("Outbreak", page, &d).map(|_| ())
    };
    add(p2, FieldDef::new("Ill", "Ill?", FieldType::YesNo), &|_| {})?;
    add(p2, FieldDef::new("Onset", "Date of onset", FieldType::Date), &|d| {
        d.lower = Some("2026-01-01".into());
        d.upper = Some("2026-12-31".into())
    })?;
    add(p2, FieldDef::new("Fever", "Fever", FieldType::Checkbox), &|_| {})?;
    add(p2, FieldDef::new("Outcome", "Outcome", FieldType::Option), &|d| {
        d.choices = vec!["Recovered".into(), "Still ill".into(), "Died".into()]
    })?;
    add(p2, FieldDef::new("Notes", "Notes", FieldType::Multiline), &|_| {})?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn demo(name: &str) -> Entry {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/tmp-enter-tests");
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join(name);
        let _ = std::fs::remove_file(&p);
        create_demo(&p).unwrap();
        Entry::open(Project::open(&p).unwrap(), "Outbreak").unwrap()
    }

    fn set(e: &mut Entry, field: &str, text: &str) {
        let i = e.form.fields.iter().position(|f| f.def.name == field).unwrap();
        e.buf[i] = text.into();
    }

    fn get(e: &Entry, field: &str) -> String {
        e.buf[e.form.fields.iter().position(|f| f.def.name == field).unwrap()].clone()
    }

    #[test]
    fn enter_fix_move_and_come_back() {
        let mut e = demo("flow.db");
        assert_eq!(e.at, Position::New);
        // required Case ID missing, age out of range: not saved, both marked
        set(&mut e, "Age", "150");
        set(&mut e, "Name", "Ma Hla");
        assert!(!e.next().unwrap());
        let marked: Vec<&str> = e.errors.iter().map(|(i, _)| e.form.fields[*i].def.name.as_str()).collect();
        assert_eq!(marked, ["CaseID", "Age"]);
        assert!(e.records.is_empty());
        // fix them; the rest of the record too
        set(&mut e, "CaseID", "lk-001");
        set(&mut e, "Age", "34");
        set(&mut e, "Sex", "2- Female");
        set(&mut e, "Village", "Loikaw");
        set(&mut e, "Ill", "Yes");
        set(&mut e, "Onset", "2026-11-28");
        set(&mut e, "Fever", "Yes");
        set(&mut e, "Outcome", "0");
        assert!(e.go(Position::New).unwrap()); // moving saves
        assert_eq!(e.records.len(), 1);
        assert!(!e.changed());
        // a second record, then back to the first
        set(&mut e, "CaseID", "LK-002");
        assert!(e.previous().unwrap());
        assert_eq!(e.records.len(), 2);
        assert_eq!(e.position_text(), "Record 1 of 2");
        assert_eq!(get(&e, "CaseID"), "LK-001"); // uppercase field
        assert_eq!(get(&e, "Sex"), "2- Female"); // stored as 2, shown whole
        assert_eq!(get(&e, "Onset"), "2026-11-28");
        assert_eq!(get(&e, "Outcome"), "0");
        // edit and save in place
        set(&mut e, "Age", "35");
        assert!(e.save().unwrap());
        assert_eq!(e.records.len(), 2);
        // Analysis reads it
        let d = epi_data::open(&e.project.path, Some("Outbreak")).unwrap();
        assert_eq!(d.rows(), 2);
        assert_eq!(d.column("Sex").unwrap().label(0).as_deref(), Some("Female"));
        assert_eq!(d.column("Outcome").unwrap().label(0).as_deref(), Some("Recovered"));
        // delete and restore
        e.toggle_deleted().unwrap();
        assert!(e.current_deleted());
        assert_eq!(epi_data::open(&e.project.path, Some("Outbreak")).unwrap().rows(), 1);
        e.toggle_deleted().unwrap();
        assert!(!e.current_deleted());
    }

    #[test]
    fn bad_typing_is_explained() {
        let mut e = demo("typing.db");
        set(&mut e, "CaseID", "X1");
        set(&mut e, "Age", "thirty");
        set(&mut e, "Onset", "28/13/2026");
        assert!(!e.save().unwrap());
        let msgs: Vec<&str> = e.errors.iter().map(|(_, m)| m.as_str()).collect();
        assert!(msgs.iter().any(|m| m.contains("not a number")), "{msgs:?}");
        assert!(msgs.iter().any(|m| m.contains("not a date")), "{msgs:?}");
        set(&mut e, "Age", "30");
        set(&mut e, "Onset", "2025-06-01"); // before the allowed range
        assert!(!e.save().unwrap());
        assert!(e.errors[0].1.contains("between 2026-01-01 and 2026-12-31"), "{:?}", e.errors);
    }
}
