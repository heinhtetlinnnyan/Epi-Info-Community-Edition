//! Epi Info 7 projects in SQLite, for data entry: create a project, forms,
//! pages and fields; add, load, save and delete records.
//!
//! The layout is Epi Info 7's own (as in its Access projects): `metaDbInfo`,
//! `metaViews` (forms), `metaPages`, `metaFields`; each form's data in a
//! base table named after the form (`UniqueKey`, `RECSTATUS`,
//! `GlobalRecordId`, `FKEY`, save times) and one table per page,
//! `<form><PageId>`, keyed by `GlobalRecordId`. So [`crate::sqlite::read_form`]
//! — and Analysis READ — read what is entered here, and converted Epi Info
//! projects can be entered into.
//!
//! Deleting a record marks it (`RECSTATUS = 0`), as Epi Info does; it stays
//! in the file and can be restored.

use crate::{DataError, Date, DateTime};
use rusqlite::{params, Connection, OptionalExtension};
use std::path::{Path, PathBuf};

/// Epi Info's field types (metaFields.FieldTypeId) that this rebuild enters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldType {
    Text = 1,
    /// A heading or note on the form; holds no data.
    Label = 2,
    Uppercase = 3,
    Multiline = 4,
    Number = 5,
    Date = 7,
    DateTime = 9,
    Checkbox = 10,
    YesNo = 11,
    /// One of a fixed list, stored as its position (0, 1, ...).
    Option = 12,
    /// One of a list of values, stored as the value.
    LegalValues = 17,
    /// One of a list of "code- meaning" entries, stored as the entry.
    CommentLegal = 19,
    /// A photo or other picture, stored in the record (BLOB).
    Image = 14,
    /// A button opening another form's records linked to this one (FKEY).
    Related = 20,
}

impl FieldType {
    pub fn from_id(id: i64) -> Option<FieldType> {
        use FieldType::*;
        Some(match id {
            1 => Text,
            2 => Label,
            3 => Uppercase,
            4 => Multiline,
            5 => Number,
            7 => Date,
            9 => DateTime,
            10 => Checkbox,
            11 => YesNo,
            12 => Option,
            17 => LegalValues,
            19 => CommentLegal,
            14 => Image,
            20 => Related,
            _ => return None,
        })
    }

    /// Whether the field stores a value.
    pub fn has_data(self) -> bool {
        !matches!(self, FieldType::Label | FieldType::Related)
    }

    fn sql_type(self) -> &'static str {
        match self {
            FieldType::Number => "REAL",
            FieldType::Checkbox | FieldType::YesNo | FieldType::Option => "INTEGER",
            FieldType::Image => "BLOB",
            _ => "TEXT",
        }
    }

    pub fn label(self) -> &'static str {
        use FieldType::*;
        match self {
            Text => "Text",
            Label => "Label / title",
            Uppercase => "Text (uppercase)",
            Multiline => "Multiline text",
            Number => "Number",
            Date => "Date",
            DateTime => "Date and time",
            Checkbox => "Checkbox",
            YesNo => "Yes/No",
            Option => "Option (pick one)",
            LegalValues => "Legal values",
            CommentLegal => "Comment legal (code- meaning)",
            Image => "Photo / image",
            Related => "Related form (button)",
        }
    }

    pub const ALL: [FieldType; 14] = [
        FieldType::Text,
        FieldType::Label,
        FieldType::Uppercase,
        FieldType::Multiline,
        FieldType::Number,
        FieldType::Date,
        FieldType::DateTime,
        FieldType::Checkbox,
        FieldType::YesNo,
        FieldType::Option,
        FieldType::LegalValues,
        FieldType::CommentLegal,
        FieldType::Image,
        FieldType::Related,
    ];
}

/// A field as designed.
#[derive(Debug, Clone, PartialEq)]
pub struct FieldDef {
    pub name: String,
    pub prompt: String,
    pub kind: FieldType,
    pub required: bool,
    pub read_only: bool,
    /// Range for numbers and dates (as text, Epi Info's Lower/Upper).
    pub lower: Option<String>,
    pub upper: Option<String>,
    pub max_length: Option<u32>,
    /// Option / legal values / comment legal choices, in order.
    pub choices: Vec<String>,
    /// Position on the page, as fractions of its width and height (0..1).
    pub top: f64,
    pub left: f64,
    pub width: f64,
    pub height: f64,
    /// Related form fields: the form the button opens.
    pub related: Option<String>,
}

impl FieldDef {
    pub fn new(name: &str, prompt: &str, kind: FieldType) -> FieldDef {
        FieldDef {
            name: name.into(),
            prompt: prompt.into(),
            kind,
            required: false,
            read_only: false,
            lower: None,
            upper: None,
            max_length: None,
            choices: Vec::new(),
            top: 0.0,
            left: 0.0,
            width: 0.3,
            height: 0.04,
            related: None,
        }
    }
}

/// A field in a project, with where it lives.
#[derive(Debug, Clone, PartialEq)]
pub struct StoredField {
    pub field_id: i64,
    pub page_id: i64,
    pub tab_index: i64,
    pub def: FieldDef,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Page {
    pub page_id: i64,
    pub name: String,
    pub position: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Form {
    pub view_id: i64,
    pub name: String,
    /// Pages in order.
    pub pages: Vec<Page>,
    /// Fields in page order, then tab order.
    pub fields: Vec<StoredField>,
}

impl Form {
    pub fn field(&self, name: &str) -> Option<&StoredField> {
        self.fields.iter().find(|f| f.def.name.eq_ignore_ascii_case(name))
    }
    fn page_table(&self, page_id: i64) -> String {
        format!("{}{page_id}", self.name)
    }
}

/// An entered value.
#[derive(Debug, Clone, PartialEq)]
pub enum FieldValue {
    Missing,
    Text(String),
    Number(f64),
    Date(Date),
    DateTime(DateTime),
    Bool(bool),
    /// Option fields: the chosen position.
    Choice(i64),
    /// Image fields: the picture file's bytes.
    Image(Vec<u8>),
}

/// The largest picture an image field takes (bytes).
pub const MAX_IMAGE: usize = 10_000_000;

/// A record in the list of a form's records.
#[derive(Debug, Clone, PartialEq)]
pub struct RecordId {
    pub unique_key: i64,
    pub global_id: String,
    pub deleted: bool,
    /// The parent record's GlobalRecordId (records of a related form).
    pub fkey: Option<String>,
}

fn sql(e: rusqlite::Error) -> DataError {
    DataError::Format(e.to_string())
}

/// A name as an SQL string literal.
fn lit(name: &str) -> String {
    format!("'{}'", name.replace('\'', "''"))
}

fn q(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

/// A random identifier in Epi Info's GUID form.
pub fn new_guid() -> String {
    use std::hash::{BuildHasher, Hasher};
    let mut words = [0u64; 2];
    for (k, w) in words.iter_mut().enumerate() {
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos()));
        h.write_usize(k);
        *w = h.finish();
    }
    let b: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
    let hex = |r: std::ops::Range<usize>| b[r].iter().map(|x| format!("{x:02x}")).collect::<String>();
    format!("{}-{}-4{}-{}-{}", hex(0..4), hex(4..6), &hex(6..8)[1..], hex(8..10), hex(10..16))
}

fn now_text() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    DateTime { seconds: secs }.to_string()
}

fn logon() -> String {
    std::env::var("USER").or_else(|_| std::env::var("USERNAME")).unwrap_or_default()
}

/// Names Epi Info keeps for itself.
const RESERVED: [&str; 9] = ["UniqueKey", "RecStatus", "GlobalRecordId", "FKEY", "FirstSaveLogonName", "FirstSaveTime", "LastSaveLogonName", "LastSaveTime", "Rec"];

/// A field or form name Epi Info accepts: a letter, then letters, digits or _.
pub fn check_name(name: &str) -> Result<(), String> {
    let ok = name.chars().next().is_some_and(|c| c.is_alphabetic()) && name.chars().all(|c| c.is_alphanumeric() || c == '_') && name.len() <= 64;
    if !ok {
        return Err(format!("\"{name}\" is not a valid name: start with a letter, then letters, digits or _ (no spaces)"));
    }
    if RESERVED.iter().any(|r| r.eq_ignore_ascii_case(name)) {
        return Err(format!("\"{name}\" is a name Epi Info keeps for itself"));
    }
    Ok(())
}

/// What a check-code rule does to its field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RuleKind {
    /// Show the field only while the expression holds.
    ShowIf = 0,
    /// The field's value is the expression (worked out, not typed).
    Calculate = 1,
    /// The expression must hold when the record is saved, else the message.
    Check = 2,
    /// A new record starts with the expression's value.
    Default = 3,
}

impl RuleKind {
    pub fn name(self) -> &'static str {
        match self {
            RuleKind::ShowIf => "show_if",
            RuleKind::Calculate => "calculate",
            RuleKind::Check => "check",
            RuleKind::Default => "default",
        }
    }
    pub fn from_name(s: &str) -> Option<RuleKind> {
        Some(match s {
            "show_if" => RuleKind::ShowIf,
            "calculate" => RuleKind::Calculate,
            "check" => RuleKind::Check,
            "default" => RuleKind::Default,
            _ => return None,
        })
    }
}

/// A check-code rule on a field.
#[derive(Debug, Clone, PartialEq)]
pub struct Rule {
    pub field: String,
    pub kind: RuleKind,
    /// In Epi Info's expression language: `Ill = (+)`, `YEARS(DOB, Interview)`.
    pub expression: String,
    /// For checks: what to tell the person entering.
    pub message: String,
}

/// Whether `condition` mentions the field `name` (a whole word).
pub fn mentions(condition: &str, name: &str) -> bool {
    let mut word = String::new();
    for ch in condition.chars().chain(std::iter::once(' ')) {
        if ch.is_alphanumeric() || ch == '_' {
            word.push(ch);
        } else {
            if word.eq_ignore_ascii_case(name) {
                return true;
            }
            word.clear();
        }
    }
    false
}

/// `condition` with the whole word `from` replaced by `to` (outside quotes).
pub fn rename_in(condition: &str, from: &str, to: &str) -> String {
    let (mut out, mut word, mut quoted) = (String::new(), String::new(), false);
    for ch in condition.chars().chain(std::iter::once('\0')) {
        if !quoted && (ch.is_alphanumeric() || ch == '_') {
            word.push(ch);
            continue;
        }
        out.push_str(if word.eq_ignore_ascii_case(from) { to } else { &word });
        word.clear();
        if ch == '"' {
            quoted = !quoted;
        }
        if ch != '\0' {
            out.push(ch);
        }
    }
    out
}

/// The code of a comment-legal entry: "1- Male" → "1" (what Epi Info stores).
pub fn comment_code(entry: &str) -> &str {
    entry.split_once('-').map_or(entry, |(c, _)| c).trim()
}

/// Check an entered value against the field's rules: required, range,
/// length, choices. `Ok` for a valid (or allowed missing) value.
pub fn validate(def: &FieldDef, v: &FieldValue) -> Result<(), String> {
    let label = if def.prompt.is_empty() { def.name.clone() } else { def.prompt.clone() };
    if matches!(v, FieldValue::Missing) || matches!(v, FieldValue::Text(t) if t.trim().is_empty()) {
        return if def.required { Err(format!("{label} is required")) } else { Ok(()) };
    }
    match (def.kind, v) {
        (FieldType::Number, FieldValue::Number(x)) => {
            let lo = def.lower.as_deref().and_then(|s| s.trim().parse::<f64>().ok());
            let hi = def.upper.as_deref().and_then(|s| s.trim().parse::<f64>().ok());
            if lo.is_some_and(|l| *x < l) || hi.is_some_and(|h| *x > h) {
                return Err(format!(
                    "{label} must be between {} and {}",
                    def.lower.as_deref().unwrap_or("…"),
                    def.upper.as_deref().unwrap_or("…")
                ));
            }
        }
        (FieldType::Date, FieldValue::Date(d)) => {
            let lo = def.lower.as_deref().and_then(Date::parse);
            let hi = def.upper.as_deref().and_then(Date::parse);
            if lo.is_some_and(|l| *d < l) || hi.is_some_and(|h| *d > h) {
                return Err(format!("{label} must be between {} and {}", def.lower.as_deref().unwrap_or("…"), def.upper.as_deref().unwrap_or("…")));
            }
        }
        (FieldType::Text | FieldType::Uppercase | FieldType::Multiline, FieldValue::Text(t)) => {
            if def.max_length.is_some_and(|m| t.chars().count() > m as usize) {
                return Err(format!("{label} can be at most {} characters", def.max_length.unwrap_or(0)));
            }
        }
        (FieldType::CommentLegal, FieldValue::Text(t)) => {
            if !def.choices.iter().any(|c| c == t || comment_code(c) == t.trim()) {
                return Err(format!("{label}: \"{t}\" is not one of the allowed values"));
            }
        }
        (FieldType::LegalValues, FieldValue::Text(t)) => {
            if !def.choices.iter().any(|c| c == t) {
                return Err(format!("{label}: \"{t}\" is not one of the allowed values"));
            }
        }
        (FieldType::Option, FieldValue::Choice(i)) => {
            if *i < 0 || *i as usize >= def.choices.len() {
                return Err(format!("{label}: choose one of the options"));
            }
        }
        (FieldType::DateTime, FieldValue::DateTime(_)) | (FieldType::Checkbox | FieldType::YesNo, FieldValue::Bool(_)) => {}
        (FieldType::Image, FieldValue::Image(b)) => {
            if b.len() > MAX_IMAGE {
                return Err(format!("{}: the picture is {} MB; at most {} MB", def.name, b.len() / 1_000_000, MAX_IMAGE / 1_000_000));
            }
        }
        (k, other) => return Err(format!("{label}: a {} field cannot hold {other:?}", k.label())),
    }
    Ok(())
}

/// Turn typed text into a field's value (for entry boxes): numbers, dates
/// in YYYY-MM-DD (or the other forms Date::parse knows), Yes/No.
pub fn parse_entry(kind: FieldType, text: &str) -> Result<FieldValue, String> {
    let t = text.trim();
    if t.is_empty() {
        return Ok(FieldValue::Missing);
    }
    match kind {
        FieldType::Number => t.parse::<f64>().map(FieldValue::Number).map_err(|_| format!("\"{t}\" is not a number")),
        FieldType::Date => Date::parse(t).map(FieldValue::Date).ok_or_else(|| format!("\"{t}\" is not a date (e.g. 2026-11-30)")),
        FieldType::DateTime => DateTime::parse(t).map(FieldValue::DateTime).ok_or_else(|| format!("\"{t}\" is not a date and time (e.g. 2026-11-30 14:30)")),
        FieldType::Checkbox | FieldType::YesNo => match t.to_ascii_lowercase().as_str() {
            "yes" | "y" | "1" | "true" | "(+)" => Ok(FieldValue::Bool(true)),
            "no" | "n" | "0" | "false" | "(-)" => Ok(FieldValue::Bool(false)),
            _ => Err(format!("\"{t}\": answer Yes or No")),
        },
        FieldType::Uppercase => Ok(FieldValue::Text(t.to_uppercase())),
        FieldType::Option => t.parse::<i64>().map(FieldValue::Choice).map_err(|_| "choose one of the options".into()),
        FieldType::Label => Ok(FieldValue::Missing),
        _ => Ok(FieldValue::Text(text.to_string())),
    }
}

pub struct Project {
    pub path: PathBuf,
    conn: Connection,
}

impl Project {
    /// Create a new project file (it must not exist yet).
    pub fn create(path: &Path, name: &str) -> Result<Project, DataError> {
        if path.exists() {
            return Err(DataError::Format(format!("\"{}\" already exists", path.display())));
        }
        if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
            std::fs::create_dir_all(dir).map_err(|e| DataError::Format(e.to_string()))?;
        }
        let conn = Connection::open(path).map_err(sql)?;
        conn.execute_batch(
            "CREATE TABLE metaDbInfo (ProjectId TEXT NOT NULL, ProjectLocation TEXT NOT NULL, ProjectName TEXT NOT NULL, EpiVersion TEXT NOT NULL, Purpose INTEGER NOT NULL);
             CREATE TABLE metaViews (ViewId INTEGER PRIMARY KEY, Name TEXT NOT NULL UNIQUE COLLATE NOCASE, IsRelatedView INTEGER NOT NULL DEFAULT 0,
                CheckCode TEXT, CheckCodeBefore TEXT, CheckCodeAfter TEXT, RecordCheckCodeBefore TEXT, RecordCheckCodeAfter TEXT, CheckCodeVariableDefinitions TEXT,
                Width INTEGER, Height INTEGER, Orientation TEXT NOT NULL DEFAULT 'Portrait', LabelAlign TEXT NOT NULL DEFAULT 'Vertical',
                EIWSOrganizationKey TEXT, EIWSFormId TEXT, EWEOrganizationKey TEXT, EWEFormId TEXT);
             CREATE TABLE metaPages (PageId INTEGER PRIMARY KEY, Name TEXT NOT NULL, Position INTEGER NOT NULL, CheckCodeBefore TEXT, CheckCodeAfter TEXT,
                BackgroundId INTEGER NOT NULL DEFAULT 0, ViewId INTEGER NOT NULL);
             CREATE TABLE metaFields (FieldId INTEGER PRIMARY KEY, UniqueId TEXT, Name TEXT NOT NULL, PromptText TEXT,
                ControlFontFamily TEXT, ControlFontStyle TEXT, ControlFontSize REAL,
                ControlTopPositionPercentage REAL, ControlLeftPositionPercentage REAL, ControlHeightPercentage REAL, ControlWidthPercentage REAL,
                TabIndex INTEGER, HasTabStop INTEGER NOT NULL DEFAULT 1, PromptFontFamily TEXT, PromptFontStyle TEXT, PromptFontSize REAL, PromptScriptName TEXT,
                PromptTopPositionPercentage REAL, PromptLeftPositionPercentage REAL, ControlScriptName TEXT,
                ShouldRepeatLast INTEGER NOT NULL DEFAULT 0, IsRequired INTEGER NOT NULL DEFAULT 0, IsReadOnly INTEGER NOT NULL DEFAULT 0,
                ShouldRetainImageSize INTEGER NOT NULL DEFAULT 0, MaxLength INTEGER, Lower TEXT, Upper TEXT, Pattern TEXT,
                ShowTextOnRight INTEGER NOT NULL DEFAULT 0, CheckCodeBefore TEXT, CheckCodeAfter TEXT, RelateCondition TEXT,
                ShouldReturnToParent INTEGER NOT NULL DEFAULT 0, SourceTableName TEXT, CodeColumnName TEXT, TextColumnName TEXT,
                Sort INTEGER NOT NULL DEFAULT 0, IsExclusiveTable INTEGER NOT NULL DEFAULT 0, DataTableName TEXT, SourceFieldId INTEGER,
                FieldTypeId INTEGER NOT NULL, RelatedViewId INTEGER, List TEXT, BackgroundColor INTEGER, ViewId INTEGER NOT NULL, PageId INTEGER,
                IsEncrypted INTEGER NOT NULL DEFAULT 0);",
        )
        .map_err(sql)?;
        let location = path.parent().map(|p| p.display().to_string()).unwrap_or_default();
        conn.execute(
            "INSERT INTO metaDbInfo VALUES (?1, ?2, ?3, '7.2 (Epi Info Rust rebuild)', 0)",
            params![format!("{{{}}}", new_guid().to_uppercase()), location, name],
        )
        .map_err(sql)?;
        Ok(Project { path: path.to_path_buf(), conn })
    }

    /// Import an Epi Info 7 Access project (.mdb) as a new SQLite project at
    /// `dest`, with its forms, fields and records, ready for entry. (Reading
    /// .mdb needs mdbtools.)
    pub fn import_mdb(mdb: &Path, dest: &Path) -> Result<Project, DataError> {
        if dest.exists() {
            return Err(DataError::Format(format!("\"{}\" already exists", dest.display())));
        }
        let m = crate::mdb::MdbProject::open(mdb)?;
        if let Some(dir) = dest.parent().filter(|d| !d.as_os_str().is_empty()) {
            std::fs::create_dir_all(dir).map_err(|e| DataError::Format(e.to_string()))?;
        }
        std::fs::copy(m.sqlite_file(), dest).map_err(|e| DataError::Format(e.to_string()))?;
        let p = Project::open(dest).inspect_err(|_| {
            let _ = std::fs::remove_file(dest);
        })?;
        p.upgrade()?;
        Ok(p)
    }

    /// Bring an older project up to what entry needs: every form's base
    /// table gets the save-time columns.
    fn upgrade(&self) -> Result<(), DataError> {
        for f in self.form_names()? {
            let has = |c: &str| -> Result<bool, DataError> {
                self.conn
                    .prepare(&format!("SELECT 1 FROM pragma_table_info({}) WHERE name = ?1 COLLATE NOCASE", lit(&f)))
                    .and_then(|mut st| st.exists([c]))
                    .map_err(sql)
            };
            if !has("GlobalRecordId")? {
                continue; // a form nobody has entered into: no data table yet
            }
            for c in ["FKEY", "FirstSaveLogonName", "FirstSaveTime", "LastSaveLogonName", "LastSaveTime"] {
                if !has(c)? {
                    self.conn.execute_batch(&format!("ALTER TABLE {} ADD COLUMN {} TEXT;", q(&f), q(c))).map_err(sql)?;
                }
            }
        }
        Ok(())
    }

    /// Open an existing project.
    pub fn open(path: &Path) -> Result<Project, DataError> {
        if !path.exists() {
            return Err(DataError::Format(format!("there is no file at \"{}\"", path.display())));
        }
        let conn = Connection::open(path).map_err(sql)?;
        let has: bool = conn
            .query_row("SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'metaViews'", [], |_| Ok(()))
            .optional()
            .map_err(sql)?
            .is_some();
        if !has {
            return Err(DataError::Format(format!("\"{}\" is not an Epi Info project (no forms)", path.display())));
        }
        let p = Project { path: path.to_path_buf(), conn };
        p.upgrade()?;
        Ok(p)
    }

    pub fn form_names(&self) -> Result<Vec<String>, DataError> {
        let mut st = self.conn.prepare("SELECT Name FROM metaViews ORDER BY ViewId").map_err(sql)?;
        let v = st.query_map([], |r| r.get(0)).map_err(sql)?.collect::<Result<Vec<String>, _>>().map_err(sql)?;
        Ok(v)
    }

    /// Add a form with one page ("Page 1"); its data tables are made.
    pub fn add_form(&mut self, name: &str) -> Result<Form, DataError> {
        check_name(name).map_err(DataError::Format)?;
        if self.form_names()?.iter().any(|f| f.eq_ignore_ascii_case(name)) {
            return Err(DataError::Format(format!("there is already a form called \"{name}\"")));
        }
        let tx = self.conn.transaction().map_err(sql)?;
        tx.execute("INSERT INTO metaViews (Name, Width, Height) VALUES (?1, 780, 1016)", [name]).map_err(sql)?;
        tx.execute_batch(&format!(
            "CREATE TABLE {} (UniqueKey INTEGER PRIMARY KEY AUTOINCREMENT, RECSTATUS INTEGER NOT NULL DEFAULT 1, GlobalRecordId TEXT NOT NULL UNIQUE,
              FKEY TEXT, FirstSaveLogonName TEXT, FirstSaveTime TEXT, LastSaveLogonName TEXT, LastSaveTime TEXT);",
            q(name)
        ))
        .map_err(sql)?;
        tx.commit().map_err(sql)?;
        self.add_page(name, "Page 1")?;
        self.form(name)
    }

    /// Add a page at the end of a form.
    pub fn add_page(&mut self, form: &str, page_name: &str) -> Result<Page, DataError> {
        let view: i64 = self.view_id(form)?;
        let tx = self.conn.transaction().map_err(sql)?;
        let position: i64 = tx.query_row("SELECT COUNT(*) FROM metaPages WHERE ViewId = ?1", [view], |r| r.get(0)).map_err(sql)?;
        tx.execute("INSERT INTO metaPages (Name, Position, ViewId) VALUES (?1, ?2, ?3)", params![page_name, position, view]).map_err(sql)?;
        let page_id = tx.last_insert_rowid();
        let fname: String = tx.query_row("SELECT Name FROM metaViews WHERE ViewId = ?1", [view], |r| r.get(0)).map_err(sql)?;
        let table = format!("{fname}{page_id}");
        tx.execute_batch(&format!("CREATE TABLE {} (GlobalRecordId TEXT PRIMARY KEY);", q(&table))).map_err(sql)?;
        // existing records get an (empty) row on the new page
        tx.execute(&format!("INSERT INTO {} (GlobalRecordId) SELECT GlobalRecordId FROM {}", q(&table), q(&fname)), []).map_err(sql)?;
        tx.commit().map_err(sql)?;
        Ok(Page { page_id, name: page_name.into(), position })
    }

    fn view_id(&self, form: &str) -> Result<i64, DataError> {
        self.conn
            .query_row("SELECT ViewId FROM metaViews WHERE Name = ?1 COLLATE NOCASE", [form], |r| r.get(0))
            .map_err(|_| DataError::Format(format!("no form called \"{form}\" in this project")))
    }

    /// Add a field to a page (at the end of the tab order).
    pub fn add_field(&mut self, form: &str, page_id: i64, def: &FieldDef) -> Result<StoredField, DataError> {
        check_name(&def.name).map_err(DataError::Format)?;
        let f = self.form(form)?;
        if f.field(&def.name).is_some() {
            return Err(DataError::Format(format!("there is already a field called \"{}\" in {}", def.name, f.name)));
        }
        if !f.pages.iter().any(|p| p.page_id == page_id) {
            return Err(DataError::Format(format!("form {} has no page {page_id}", f.name)));
        }
        if matches!(def.kind, FieldType::Option | FieldType::LegalValues | FieldType::CommentLegal) && def.choices.is_empty() {
            return Err(DataError::Format(format!("{} needs its list of choices", def.name)));
        }
        let related_id = self.related_view(&f, def)?;
        let tab: i64 = f.fields.iter().filter(|x| x.page_id == page_id).map(|x| x.tab_index + 1).max().unwrap_or(1);
        let tx = self.conn.transaction().map_err(sql)?;
        // lists: option fields keep theirs in List; legal values and comment
        // legal in a code table, as Epi Info does
        let (list, source, column) = Self::store_choices(&tx, &f.name, def)?;
        tx.execute(
            "INSERT INTO metaFields (UniqueId, Name, PromptText, ControlFontFamily, ControlFontStyle, ControlFontSize,
                ControlTopPositionPercentage, ControlLeftPositionPercentage, ControlHeightPercentage, ControlWidthPercentage,
                TabIndex, PromptFontFamily, PromptFontStyle, PromptFontSize, PromptTopPositionPercentage, PromptLeftPositionPercentage,
                IsRequired, IsReadOnly, MaxLength, Lower, Upper, SourceTableName, CodeColumnName, TextColumnName,
                DataTableName, FieldTypeId, List, ViewId, PageId)
             VALUES (?1, ?2, ?3, 'Lato', 'Regular', 10, ?4, ?5, ?6, ?7, ?8, 'Lato', 'Regular', 10, ?4, ?9,
                ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?16, ?17, ?18, ?19, ?20, ?21)",
            params![
                format!("{{{}}}", new_guid().to_uppercase()),
                def.name,
                def.prompt,
                def.top,
                def.left,
                def.height,
                def.width,
                tab,
                (def.left - 0.25).max(0.0),
                def.required,
                def.read_only,
                def.max_length,
                def.lower,
                def.upper,
                source,
                column,
                f.name,
                def.kind as i64,
                list,
                f.view_id,
                page_id
            ],
        )
        .map_err(sql)?;
        let field_id = tx.last_insert_rowid();
        if let Some(r) = related_id {
            tx.execute("UPDATE metaFields SET RelatedViewId = ?1 WHERE FieldId = ?2", params![r, field_id]).map_err(sql)?;
            tx.execute("UPDATE metaViews SET IsRelatedView = 1 WHERE ViewId = ?1", [r]).map_err(sql)?;
        }
        if def.kind.has_data() {
            tx.execute_batch(&format!("ALTER TABLE {} ADD COLUMN {} {};", q(&f.page_table(page_id)), q(&def.name), def.kind.sql_type())).map_err(sql)?;
        }
        tx.commit().map_err(sql)?;
        Ok(StoredField { field_id, page_id, tab_index: tab, def: def.clone() })
    }

    /// A form's pages and fields.
    pub fn form(&self, name: &str) -> Result<Form, DataError> {
        let view_id = self.view_id(name)?;
        let fname: String = self.conn.query_row("SELECT Name FROM metaViews WHERE ViewId = ?1", [view_id], |r| r.get(0)).map_err(sql)?;
        let mut st = self.conn.prepare("SELECT PageId, Name, Position FROM metaPages WHERE ViewId = ?1 ORDER BY Position").map_err(sql)?;
        let pages = st
            .query_map([view_id], |r| Ok(Page { page_id: r.get(0)?, name: r.get(1)?, position: r.get(2)? }))
            .map_err(sql)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(sql)?;
        let mut st = self
            .conn
            .prepare(
                "SELECT f.FieldId, f.PageId, IFNULL(f.TabIndex, 0), f.Name, IFNULL(f.PromptText, ''), f.FieldTypeId, f.IsRequired, f.IsReadOnly,
                        f.Lower, f.Upper, f.MaxLength, f.List, f.SourceTableName, f.TextColumnName,
                        IFNULL(f.ControlTopPositionPercentage, 0), IFNULL(f.ControlLeftPositionPercentage, 0),
                        IFNULL(f.ControlWidthPercentage, 0.3), IFNULL(f.ControlHeightPercentage, 0.04),
                        (SELECT v.Name FROM metaViews v WHERE v.ViewId = f.RelatedViewId)
                 FROM metaFields f JOIN metaPages p ON p.PageId = f.PageId
                 WHERE f.ViewId = ?1 ORDER BY p.Position, f.TabIndex, f.FieldId",
            )
            .map_err(sql)?;
        type Raw = (i64, i64, i64, String, String, i64, bool, bool, Option<String>, Option<String>, Option<u32>, Option<String>, Option<String>, Option<String>, f64, f64, f64, f64, Option<String>);
        let raws: Vec<Raw> = st
            .query_map([view_id], |r| {
                Ok((
                    r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get::<_, i64>(6)? != 0, r.get::<_, i64>(7)? != 0,
                    r.get(8)?, r.get(9)?, r.get(10)?, r.get(11)?, r.get(12)?, r.get(13)?, r.get(14)?, r.get(15)?, r.get(16)?, r.get(17)?, r.get(18)?,
                ))
            })
            .map_err(sql)?
            .collect::<Result<_, _>>()
            .map_err(sql)?;
        let mut fields = Vec::new();
        for (field_id, page_id, tab_index, fname_, prompt, ty, required, read_only, lower, upper, max_length, list, src, col, top, left, width, height, related) in raws {
            let Some(kind) = FieldType::from_id(ty) else { continue };
            let choices = match kind {
                FieldType::Option => list.as_deref().map(|l| l.split("||").next().unwrap_or("").split(',').map(|s| s.trim().to_string()).collect()).unwrap_or_default(),
                FieldType::LegalValues | FieldType::CommentLegal => match (src, col) {
                    (Some(t), Some(c)) => {
                        let mut s2 = self.conn.prepare(&format!("SELECT {} FROM {}", q(&c), q(&t))).map_err(sql)?;
                        let v = s2.query_map([], |r| r.get::<_, Option<String>>(0)).map_err(sql)?.filter_map(|x| x.ok().flatten()).collect();
                        v
                    }
                    _ => Vec::new(),
                },
                _ => Vec::new(),
            };
            fields.push(StoredField {
                field_id,
                page_id,
                tab_index,
                def: FieldDef { name: fname_, prompt, kind, required, read_only, lower, upper, max_length, choices, top, left, width, height, related },
            });
        }
        Ok(Form { view_id, name: fname, pages, fields })
    }

    /// The form's records in entry order (deleted ones too, marked).
    pub fn records(&self, form: &Form) -> Result<Vec<RecordId>, DataError> {
        let mut st = self
            .conn
            .prepare(&format!("SELECT UniqueKey, GlobalRecordId, IFNULL(RECSTATUS, 1), FKEY FROM {} ORDER BY UniqueKey", q(&form.name)))
            .map_err(sql)?;
        let v = st
            .query_map([], |r| Ok(RecordId { unique_key: r.get(0)?, global_id: r.get(1)?, deleted: r.get::<_, i64>(2)? == 0, fkey: r.get(3)? }))
            .map_err(sql)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(sql)?;
        Ok(v)
    }

    /// Save a record: a new one (`global_id` None) or changes to an
    /// existing one. Only the given fields change. Returns its GlobalRecordId.
    pub fn save(&mut self, form: &Form, global_id: Option<&str>, values: &[(String, FieldValue)]) -> Result<String, DataError> {
        for (name, v) in values {
            let f = form.field(name).ok_or_else(|| DataError::Format(format!("no field called \"{name}\" in {}", form.name)))?;
            validate(&f.def, v).map_err(DataError::Format)?;
        }
        let tx = self.conn.transaction().map_err(sql)?;
        let gid = match global_id {
            Some(g) => {
                tx.execute(&format!("UPDATE {} SET LastSaveLogonName = ?1, LastSaveTime = ?2 WHERE GlobalRecordId = ?3", q(&form.name)), params![logon(), now_text(), g])
                    .map_err(sql)?;
                g.to_string()
            }
            None => {
                let g = new_guid();
                let (who, when) = (logon(), now_text());
                tx.execute(
                    &format!(
                        "INSERT INTO {0} (UniqueKey, RECSTATUS, GlobalRecordId, FirstSaveLogonName, FirstSaveTime, LastSaveLogonName, LastSaveTime)
                         VALUES ((SELECT IFNULL(MAX(UniqueKey), 0) + 1 FROM {0}), 1, ?1, ?2, ?3, ?2, ?3)",
                        q(&form.name)
                    ),
                    params![g, who, when],
                )
                .map_err(sql)?;
                for p in &form.pages {
                    tx.execute(&format!("INSERT INTO {} (GlobalRecordId) VALUES (?1)", q(&form.page_table(p.page_id))), [&g]).map_err(sql)?;
                }
                g
            }
        };
        for (name, v) in values {
            let f = form.field(name).expect("checked above");
            if !f.def.kind.has_data() {
                continue;
            }
            let val: rusqlite::types::Value = match v {
                FieldValue::Missing => rusqlite::types::Value::Null,
                FieldValue::Text(t) if t.trim().is_empty() => rusqlite::types::Value::Null,
                FieldValue::Text(t) if f.def.kind == FieldType::CommentLegal => rusqlite::types::Value::Text(comment_code(t).to_string()),
                FieldValue::Text(t) => rusqlite::types::Value::Text(t.clone()),
                FieldValue::Number(x) => rusqlite::types::Value::Real(*x),
                FieldValue::Date(d) => rusqlite::types::Value::Text(d.to_string()),
                FieldValue::DateTime(d) => rusqlite::types::Value::Text(d.to_string()),
                FieldValue::Bool(b) => rusqlite::types::Value::Integer(*b as i64),
                FieldValue::Choice(i) => rusqlite::types::Value::Integer(*i),
                FieldValue::Image(b) => rusqlite::types::Value::Blob(b.clone()),
            };
            let n = tx
                .execute(&format!("UPDATE {} SET {} = ?1 WHERE GlobalRecordId = ?2", q(&form.page_table(f.page_id)), q(&f.def.name)), params![val, gid])
                .map_err(sql)?;
            if n == 0 {
                return Err(DataError::Format(format!("no record {gid} in {}", form.name)));
            }
        }
        tx.commit().map_err(sql)?;
        Ok(gid)
    }

    /// A record's values, field by field (fields with data only).
    pub fn load(&self, form: &Form, global_id: &str) -> Result<Vec<(String, FieldValue)>, DataError> {
        let mut out = Vec::new();
        for f in form.fields.iter().filter(|f| f.def.kind.has_data()) {
            let v: Option<rusqlite::types::Value> = self
                .conn
                .query_row(
                    &format!("SELECT {} FROM {} WHERE GlobalRecordId = ?1", q(&f.def.name), q(&form.page_table(f.page_id))),
                    [global_id],
                    |r| r.get(0),
                )
                .optional()
                .map_err(sql)?;
            use rusqlite::types::Value as V;
            let val = match (f.def.kind, v) {
                (_, None | Some(V::Null)) => FieldValue::Missing,
                (FieldType::Number, Some(V::Real(x))) => FieldValue::Number(x),
                (FieldType::Number, Some(V::Integer(i))) => FieldValue::Number(i as f64),
                (FieldType::Checkbox | FieldType::YesNo, Some(V::Integer(i))) => FieldValue::Bool(i != 0),
                (FieldType::Option, Some(V::Integer(i))) => FieldValue::Choice(i),
                (FieldType::Date, Some(V::Text(t))) => match Date::parse(&t).or_else(|| DateTime::parse(&t).map(|d| d.date())) {
                    Some(d) => FieldValue::Date(d),
                    None => FieldValue::Text(t),
                },
                (FieldType::DateTime, Some(V::Text(t))) => DateTime::parse(&t).map_or(FieldValue::Text(t), FieldValue::DateTime),
                (_, Some(V::Text(t))) => FieldValue::Text(t),
                (_, Some(V::Real(x))) => FieldValue::Number(x),
                (_, Some(V::Integer(i))) => FieldValue::Number(i as f64),
                (FieldType::Image, Some(V::Blob(b))) => FieldValue::Image(b),
                (_, Some(V::Blob(_))) => FieldValue::Missing,
            };
            out.push((f.def.name.clone(), val));
        }
        Ok(out)
    }

    /// Mark a record deleted (or restore it). It stays in the file.
    pub fn set_deleted(&mut self, form: &Form, global_id: &str, deleted: bool) -> Result<(), DataError> {
        let n = self
            .conn
            .execute(&format!("UPDATE {} SET RECSTATUS = ?1 WHERE GlobalRecordId = ?2", q(&form.name)), params![if deleted { 0 } else { 1 }, global_id])
            .map_err(sql)?;
        if n == 0 {
            return Err(DataError::Format(format!("no record {global_id} in {}", form.name)));
        }
        Ok(())
    }

    /// Whether the form has any record (deleted ones count).
    pub fn has_records(&self, form: &Form) -> Result<bool, DataError> {
        let n: i64 = self.conn.query_row(&format!("SELECT COUNT(*) FROM {}", q(&form.name)), [], |r| r.get(0)).map_err(sql)?;
        Ok(n > 0)
    }

    /// Lists of a field as stored: (List, SourceTableName, column), making
    /// the code table for legal values / comment legal.
    fn store_choices(tx: &rusqlite::Transaction, form: &str, def: &FieldDef) -> Result<(Option<String>, Option<String>, Option<String>), DataError> {
        Ok(match def.kind {
            FieldType::Option => (Some(def.choices.join(",")), None, None),
            FieldType::LegalValues | FieldType::CommentLegal => {
                let table = format!("code{form}{}", def.name).to_lowercase();
                tx.execute_batch(&format!("DROP TABLE IF EXISTS {0}; CREATE TABLE {0} ({1} TEXT);", q(&table), q(&def.name))).map_err(sql)?;
                for c in &def.choices {
                    tx.execute(&format!("INSERT INTO {} VALUES (?1)", q(&table)), [c]).map_err(sql)?;
                }
                (None, Some(table), Some(def.name.clone()))
            }
            _ => (None, None, None),
        })
    }

    /// Change a field's design. Its prompt, rules and choices can change at
    /// any time; its name and type only while the form has no records (so
    /// entered data never changes meaning or disappears).
    pub fn update_field(&mut self, form: &Form, field_id: i64, def: &FieldDef) -> Result<(), DataError> {
        let old = form.fields.iter().find(|f| f.field_id == field_id).ok_or_else(|| DataError::Format(format!("no field {field_id} in {}", form.name)))?.clone();
        let renamed = !def.name.eq_ignore_ascii_case(&old.def.name) || def.name != old.def.name;
        if renamed {
            check_name(&def.name).map_err(DataError::Format)?;
            if form.fields.iter().any(|f| f.field_id != field_id && f.def.name.eq_ignore_ascii_case(&def.name)) {
                return Err(DataError::Format(format!("there is already a field called \"{}\" in {}", def.name, form.name)));
            }
        }
        let retyped = def.kind != old.def.kind;
        if (renamed || retyped) && self.has_records(form)? {
            return Err(DataError::Format(format!(
                "{} already has records, so {}'s name and type stay as they are (the data would change meaning); add a new field instead",
                form.name, old.def.name
            )));
        }
        if matches!(def.kind, FieldType::Option | FieldType::LegalValues | FieldType::CommentLegal) && def.choices.is_empty() {
            return Err(DataError::Format(format!("{} needs its list of choices", def.name)));
        }
        let table = form.page_table(old.page_id);
        let related_id = self.related_view(form, def)?;
        let tx = self.conn.transaction().map_err(sql)?;
        if retyped {
            if old.def.kind.has_data() {
                tx.execute_batch(&format!("ALTER TABLE {} DROP COLUMN {};", q(&table), q(&old.def.name))).map_err(sql)?;
            }
            if def.kind.has_data() {
                tx.execute_batch(&format!("ALTER TABLE {} ADD COLUMN {} {};", q(&table), q(&def.name), def.kind.sql_type())).map_err(sql)?;
            }
        } else if renamed && def.kind.has_data() {
            tx.execute_batch(&format!("ALTER TABLE {} RENAME COLUMN {} TO {};", q(&table), q(&old.def.name), q(&def.name))).map_err(sql)?;
        }
        if renamed || retyped {
            // an old code table goes with the old name
            let old_code = format!("code{}{}", form.name, old.def.name).to_lowercase();
            tx.execute_batch(&format!("DROP TABLE IF EXISTS {};", q(&old_code))).map_err(sql)?;
        }
        let (list, source, column) = Self::store_choices(&tx, &form.name, def)?;
        if def.kind == FieldType::Related {
            let r = related_id;
            tx.execute("UPDATE metaFields SET RelatedViewId = ?1 WHERE FieldId = ?2", params![r, field_id]).map_err(sql)?;
            if let Some(r) = r {
                tx.execute("UPDATE metaViews SET IsRelatedView = 1 WHERE ViewId = ?1", [r]).map_err(sql)?;
            }
        }
        tx.execute(
            "UPDATE metaFields SET Name = ?1, PromptText = ?2, FieldTypeId = ?3, IsRequired = ?4, IsReadOnly = ?5, MaxLength = ?6,
                Lower = ?7, Upper = ?8, List = ?9, SourceTableName = ?10, CodeColumnName = ?11, TextColumnName = ?11 WHERE FieldId = ?12",
            params![def.name, def.prompt, def.kind as i64, def.required, def.read_only, def.max_length, def.lower, def.upper, list, source, column, field_id],
        )
        .map_err(sql)?;
        tx.commit().map_err(sql)?;
        if renamed {
            for r in self.rules(form)? {
                let f2 = if r.field.eq_ignore_ascii_case(&old.def.name) { def.name.clone() } else { r.field.clone() };
                let e2 = rename_in(&r.expression, &old.def.name, &def.name);
                if f2 != r.field || e2 != r.expression {
                    self.conn
                        .execute("DELETE FROM metaRules WHERE ViewId = ?1 AND FieldName = ?2 AND Kind = ?3", params![form.view_id, r.field, r.kind.name()])
                        .map_err(sql)?;
                    self.conn
                        .execute("INSERT OR REPLACE INTO metaRules VALUES (?1, ?2, ?3, ?4, ?5)", params![form.view_id, f2, r.kind.name(), e2, r.message])
                        .map_err(sql)?;
                }
            }
            let fresh = self.form(&form.name)?;
            self.write_check_code(&fresh)?;
        }
        Ok(())
    }

    /// Remove a field. Refused if any record has a value in it.
    pub fn delete_field(&mut self, form: &Form, field_id: i64) -> Result<(), DataError> {
        let f = form.fields.iter().find(|f| f.field_id == field_id).ok_or_else(|| DataError::Format(format!("no field {field_id} in {}", form.name)))?.clone();
        let table = form.page_table(f.page_id);
        if f.def.kind.has_data() {
            let used: i64 = self
                .conn
                .query_row(&format!("SELECT COUNT(*) FROM {} WHERE {} IS NOT NULL", q(&table), q(&f.def.name)), [], |r| r.get(0))
                .map_err(sql)?;
            if used > 0 {
                return Err(DataError::Format(format!("{} has data in {used} record(s), so it stays; you can hide it later with check code", f.def.name)));
            }
        }
        let tx = self.conn.transaction().map_err(sql)?;
        if f.def.kind.has_data() {
            tx.execute_batch(&format!("ALTER TABLE {} DROP COLUMN {};", q(&table), q(&f.def.name))).map_err(sql)?;
        }
        let code = format!("code{}{}", form.name, f.def.name).to_lowercase();
        tx.execute_batch(&format!("DROP TABLE IF EXISTS {};", q(&code))).map_err(sql)?;
        tx.execute("DELETE FROM metaFields WHERE FieldId = ?1", [field_id]).map_err(sql)?;
        tx.commit().map_err(sql)?;
        self.ensure_rules()?;
        self.conn.execute("DELETE FROM metaRules WHERE ViewId = ?1 AND FieldName = ?2", params![form.view_id, f.def.name]).map_err(sql)?;
        let fresh = self.form(&form.name)?;
        self.write_check_code(&fresh)?;
        Ok(())
    }

    /// Move a field one place up or down within its page.
    pub fn move_field(&mut self, form: &Form, field_id: i64, up: bool) -> Result<(), DataError> {
        let f = form.fields.iter().find(|f| f.field_id == field_id).ok_or_else(|| DataError::Format(format!("no field {field_id}")))?;
        let mut on_page: Vec<i64> = form.fields.iter().filter(|x| x.page_id == f.page_id).map(|x| x.field_id).collect();
        let i = on_page.iter().position(|&x| x == field_id).expect("on its page");
        let j = if up { i.checked_sub(1) } else { (i + 1 < on_page.len()).then_some(i + 1) };
        let Some(j) = j else { return Ok(()) };
        on_page.swap(i, j);
        let tx = self.conn.transaction().map_err(sql)?;
        for (k, id) in on_page.iter().enumerate() {
            tx.execute("UPDATE metaFields SET TabIndex = ?1 WHERE FieldId = ?2", params![k as i64 + 1, id]).map_err(sql)?;
        }
        tx.commit().map_err(sql)?;
        Ok(())
    }

    pub fn rename_page(&mut self, page_id: i64, name: &str) -> Result<(), DataError> {
        if name.trim().is_empty() {
            return Err(DataError::Format("a page needs a name".into()));
        }
        self.conn.execute("UPDATE metaPages SET Name = ?1 WHERE PageId = ?2", params![name.trim(), page_id]).map_err(sql)?;
        Ok(())
    }

    /// Remove an empty page (not the form's only one).
    pub fn delete_page(&mut self, form: &Form, page_id: i64) -> Result<(), DataError> {
        if form.pages.len() <= 1 {
            return Err(DataError::Format("a form keeps at least one page".into()));
        }
        if form.fields.iter().any(|f| f.page_id == page_id) {
            return Err(DataError::Format("move or delete the page's fields first".into()));
        }
        let tx = self.conn.transaction().map_err(sql)?;
        tx.execute_batch(&format!("DROP TABLE IF EXISTS {};", q(&form.page_table(page_id)))).map_err(sql)?;
        tx.execute("DELETE FROM metaPages WHERE PageId = ?1", [page_id]).map_err(sql)?;
        let rest: Vec<i64> = form.pages.iter().filter(|p| p.page_id != page_id).map(|p| p.page_id).collect();
        for (k, id) in rest.iter().enumerate() {
            tx.execute("UPDATE metaPages SET Position = ?1 WHERE PageId = ?2", params![k as i64, id]).map_err(sql)?;
        }
        tx.commit().map_err(sql)?;
        Ok(())
    }


    /// Remove a record for good (all its pages). Cannot be undone.
    pub fn purge_record(&mut self, form: &Form, global_id: &str) -> Result<(), DataError> {
        let tx = self.conn.transaction().map_err(sql)?;
        for p in &form.pages {
            tx.execute(&format!("DELETE FROM {} WHERE GlobalRecordId = ?1", q(&form.page_table(p.page_id))), [global_id]).map_err(sql)?;
        }
        let n = tx.execute(&format!("DELETE FROM {} WHERE GlobalRecordId = ?1", q(&form.name)), [global_id]).map_err(sql)?;
        if n == 0 {
            return Err(DataError::Format(format!("no record {global_id} in {}", form.name)));
        }
        tx.commit().map_err(sql)?;
        Ok(())
    }

    /// Remove every record marked deleted, for good. Returns how many.
    pub fn purge_deleted(&mut self, form: &Form) -> Result<usize, DataError> {
        let gone: Vec<String> = self.records(form)?.into_iter().filter(|r| r.deleted).map(|r| r.global_id).collect();
        for g in &gone {
            self.purge_record(form, g)?;
        }
        Ok(gone.len())
    }

    /// How many records have a value in a field.
    pub fn values_in(&self, form: &Form, field_id: i64) -> Result<usize, DataError> {
        let f = form.fields.iter().find(|f| f.field_id == field_id).ok_or_else(|| DataError::Format(format!("no field {field_id}")))?;
        if !f.def.kind.has_data() {
            return Ok(0);
        }
        let n: i64 = self
            .conn
            .query_row(&format!("SELECT COUNT(*) FROM {} WHERE {} IS NOT NULL", q(&form.page_table(f.page_id)), q(&f.def.name)), [], |r| r.get(0))
            .map_err(sql)?;
        Ok(n as usize)
    }

    /// Remove a field together with whatever was entered in it. Cannot be
    /// undone (ask first).
    pub fn delete_field_and_data(&mut self, form: &Form, field_id: i64) -> Result<(), DataError> {
        let f = form.fields.iter().find(|f| f.field_id == field_id).ok_or_else(|| DataError::Format(format!("no field {field_id}")))?.clone();
        if f.def.kind.has_data() {
            self.conn
                .execute(&format!("UPDATE {} SET {} = NULL", q(&form.page_table(f.page_id)), q(&f.def.name)), [])
                .map_err(sql)?;
        }
        self.delete_field(form, field_id)
    }

    /// Remove a form: its fields, pages, records and data tables. Cannot be
    /// undone (ask first).
    pub fn delete_form(&mut self, form: &Form) -> Result<(), DataError> {
        let tx = self.conn.transaction().map_err(sql)?;
        for f in &form.fields {
            let code = format!("code{}{}", form.name, f.def.name).to_lowercase();
            tx.execute_batch(&format!("DROP TABLE IF EXISTS {};", q(&code))).map_err(sql)?;
        }
        for p in &form.pages {
            tx.execute_batch(&format!("DROP TABLE IF EXISTS {};", q(&form.page_table(p.page_id)))).map_err(sql)?;
        }
        tx.execute_batch(&format!("DROP TABLE IF EXISTS {};", q(&form.name))).map_err(sql)?;
        tx.execute("DELETE FROM metaFields WHERE ViewId = ?1", [form.view_id]).map_err(sql)?;
        tx.execute("DELETE FROM metaPages WHERE ViewId = ?1", [form.view_id]).map_err(sql)?;
        tx.execute("DELETE FROM metaViews WHERE ViewId = ?1", [form.view_id]).map_err(sql)?;
        tx.execute_batch(
            "CREATE TABLE IF NOT EXISTS metaRules (ViewId INTEGER NOT NULL, FieldName TEXT NOT NULL COLLATE NOCASE, Kind TEXT NOT NULL,
               Expression TEXT NOT NULL, Message TEXT, PRIMARY KEY (ViewId, FieldName, Kind));",
        )
        .map_err(sql)?;
        tx.execute("DELETE FROM metaRules WHERE ViewId = ?1", [form.view_id]).map_err(sql)?;
        tx.commit().map_err(sql)?;
        Ok(())
    }


    fn ensure_rules(&self) -> Result<(), DataError> {
        self.conn
            .execute_batch(
                "CREATE TABLE IF NOT EXISTS metaRules (ViewId INTEGER NOT NULL, FieldName TEXT NOT NULL COLLATE NOCASE, Kind TEXT NOT NULL,
                   Expression TEXT NOT NULL, Message TEXT, PRIMARY KEY (ViewId, FieldName, Kind));",
            )
            .map_err(sql)
    }

    /// The form's check-code rules, in field order.
    pub fn rules(&self, form: &Form) -> Result<Vec<Rule>, DataError> {
        self.ensure_rules()?;
        let mut st = self.conn.prepare("SELECT FieldName, Kind, Expression, IFNULL(Message, '') FROM metaRules WHERE ViewId = ?1").map_err(sql)?;
        let mut v: Vec<Rule> = st
            .query_map([form.view_id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?)))
            .map_err(sql)?
            .filter_map(Result::ok)
            .filter_map(|(field, kind, expression, message)| RuleKind::from_name(&kind).map(|kind| Rule { field, kind, expression, message }))
            .collect();
        v.sort_by_key(|r| (form.fields.iter().position(|x| x.def.name.eq_ignore_ascii_case(&r.field)).unwrap_or(usize::MAX), r.kind as u8));
        Ok(v)
    }

    /// Set (or, with None, remove) one rule of a field, and rewrite the
    /// form's Epi Info check code to match.
    pub fn set_rule(&mut self, form: &Form, field: &str, kind: RuleKind, rule: Option<(&str, &str)>) -> Result<(), DataError> {
        self.ensure_rules()?;
        if form.field(field).is_none() {
            return Err(DataError::Format(format!("no field called \"{field}\" in {}", form.name)));
        }
        match rule.filter(|(e, _)| !e.trim().is_empty()) {
            Some((e, m)) => self
                .conn
                .execute(
                    "INSERT OR REPLACE INTO metaRules (ViewId, FieldName, Kind, Expression, Message) VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![form.view_id, field, kind.name(), e.trim(), m.trim()],
                )
                .map_err(sql)?,
            None => self
                .conn
                .execute("DELETE FROM metaRules WHERE ViewId = ?1 AND FieldName = ?2 AND Kind = ?3", params![form.view_id, field, kind.name()])
                .map_err(sql)?,
        };
        self.write_check_code(form)
    }

    /// The form's "show only if" rules: (field, condition), in field order.
    pub fn show_if_rules(&self, form: &Form) -> Result<Vec<(String, String)>, DataError> {
        Ok(self.rules(form)?.into_iter().filter(|r| r.kind == RuleKind::ShowIf).map(|r| (r.field, r.expression)).collect())
    }

    /// Set (or remove) a field's "show only if" condition.
    pub fn set_show_if(&mut self, form: &Form, field: &str, condition: Option<&str>) -> Result<(), DataError> {
        self.set_rule(form, field, RuleKind::ShowIf, condition.map(|c| (c, "")))
    }

    /// Epi Info check code for the rules: defaults before a new record;
    /// after each field others depend on, show/hide and calculate them;
    /// checks after their own field.
    fn write_check_code(&self, form: &Form) -> Result<(), DataError> {
        let rules = self.rules(form)?;
        let mut code = String::new();
        let defaults: Vec<&Rule> = rules.iter().filter(|r| r.kind == RuleKind::Default).collect();
        if !defaults.is_empty() {
            code.push_str("Record\n    Before\n");
            for r in defaults {
                code.push_str(&format!("        ASSIGN {} = {}\n", r.field, r.expression));
            }
            code.push_str("    End-Before\nEnd-Record\n");
        }
        for trigger in &form.fields {
            let name = &trigger.def.name;
            let mut body = String::new();
            for r in rules.iter().filter(|r| matches!(r.kind, RuleKind::ShowIf | RuleKind::Calculate) && mentions(&r.expression, name)) {
                match r.kind {
                    RuleKind::ShowIf => body.push_str(&format!(
                        "        IF {} THEN\n            UNHIDE {}\n        ELSE\n            HIDE {}\n        END-IF\n",
                        r.expression, r.field, r.field
                    )),
                    _ => body.push_str(&format!("        ASSIGN {} = {}\n", r.field, r.expression)),
                }
            }
            for r in rules.iter().filter(|r| r.kind == RuleKind::Check && r.field.eq_ignore_ascii_case(name)) {
                body.push_str(&format!(
                    "        IF NOT ({}) THEN\n            DIALOG \"{}\"\n            GOTO {}\n        END-IF\n",
                    r.expression,
                    r.message.replace('"', "'"),
                    r.field
                ));
            }
            if !body.is_empty() {
                code.push_str(&format!("Field {name}\n    After\n{body}    End-After\nEnd-Field\n"));
            }
        }
        self.conn.execute("UPDATE metaViews SET CheckCode = ?1 WHERE ViewId = ?2", params![code, form.view_id]).map_err(sql)?;
        Ok(())
    }


    /// The ViewId a related-form field opens (checked: another form of
    /// this project).
    fn related_view(&self, form: &Form, def: &FieldDef) -> Result<Option<i64>, DataError> {
        if def.kind != FieldType::Related {
            return Ok(None);
        }
        let target = def.related.as_deref().filter(|t| !t.trim().is_empty()).ok_or_else(|| DataError::Format(format!("{}: choose the form it opens", def.name)))?;
        if target.eq_ignore_ascii_case(&form.name) {
            return Err(DataError::Format(format!("{}: a form cannot open itself", def.name)));
        }
        self.view_id(target).map(Some)
    }

    /// Link a record of a related form to its parent record (FKEY).
    pub fn set_parent(&mut self, form: &Form, global_id: &str, parent: &str) -> Result<(), DataError> {
        self.conn
            .execute(&format!("UPDATE {} SET FKEY = ?1 WHERE GlobalRecordId = ?2", q(&form.name)), params![parent, global_id])
            .map_err(sql)?;
        Ok(())
    }

    /// How many (not deleted) records of `child` belong to `parent`.
    pub fn children(&self, child: &str, parent: &str) -> Result<usize, DataError> {
        let f = self.form(child)?;
        Ok(self.records(&f)?.iter().filter(|r| !r.deleted && r.fkey.as_deref() == Some(parent)).count())
    }

}
