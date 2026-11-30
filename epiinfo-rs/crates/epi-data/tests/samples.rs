//! Checks against Epi Info's own sample projects. They are not in the repo;
//! set EPI_SAMPLES to the folder holding them (e.g. the "Projects" folder of
//! an Epi Info 7 install) to run these, otherwise they are skipped.

use epi_data::sqlite::{list_forms, read_form};
use std::path::PathBuf;

fn samples() -> Option<PathBuf> {
    std::env::var_os("EPI_SAMPLES").map(PathBuf::from)
}

#[test]
fn beef_prevention_form_schema() {
    let Some(dir) = samples() else { return };
    let db = dir.join("BeefPrevention/BeefPrevention.db");
    assert_eq!(list_forms(&db).unwrap(), ["Investigation"]);
    let d = read_form(&db, "Investigation").unwrap();
    assert_eq!(d.rows(), 0); // the sample ships the questionnaire, no records
    let names = d.names();
    println!("BeefPrevention: {} columns, first {:?}", names.len(), &names[..6]);
    assert_eq!(names[0], "UniqueKey");
    assert!(names.contains(&"PulseNetID") && names.contains(&"InterviewDate"));
    assert!(names.len() > 200);
}

/// Every sample Access project converts, and each form reads with records.
#[test]
fn all_sample_mdb_projects() {
    use epi_data::mdb::{mdbtools_available, MdbProject};
    let Some(dir) = samples() else { return };
    if !mdbtools_available() {
        return;
    }
    let mut mdbs: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .flat_map(|d| std::fs::read_dir(d.path()).into_iter().flatten().flatten())
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("mdb")))
        .collect();
    mdbs.sort();
    let mut forms_read = 0;
    for path in &mdbs {
        let p = MdbProject::open(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let forms = p.forms().unwrap();
        for form in &forms {
            let d = p.read_form(form).unwrap_or_else(|e| panic!("{} / {form}: {e}", path.display()));
            println!("{:<55} {:<28} {:>6} rows {:>4} cols", path.strip_prefix(&dir).unwrap().display(), form, d.rows(), d.columns.len());
            forms_read += 1;
        }
        if forms.is_empty() {
            println!("{:<55} (no Epi Info forms; {} tables)", path.strip_prefix(&dir).unwrap().display(), p.tables().unwrap().len());
        }
    }
    assert!(forms_read >= 10, "only {forms_read} forms");
}

/// CDC's Oswego church-supper outbreak: 75 people, 46 ill and 29 not.
#[test]
fn oswego_matches_the_case_study() {
    use epi_data::mdb::{mdbtools_available, MdbProject};
    use epi_data::ColumnData;
    let Some(dir) = samples() else { return };
    if !mdbtools_available() {
        return;
    }
    let p = MdbProject::open(&dir.join("Sample/Sample.mdb")).unwrap();
    let d = p.read_form("Oswego").unwrap();
    println!("Oswego columns: {:?}", d.names());
    assert_eq!(d.rows(), 75);
    let ill = &d.column("ILL").unwrap().data;
    let ColumnData::YesNo(v) = ill else { panic!("ILL is {:?}", ill.kind()) };
    let yes = v.iter().filter(|x| **x == Some(true)).count();
    let no = v.iter().filter(|x| **x == Some(false)).count();
    assert_eq!((yes, no), (46, 29));
}

/// Every sample workbook reads, and the .xls and .xlsx copies of the
/// case-control example give the same dataset.
#[test]
fn sample_workbooks() {
    use epi_data::excel::{read_sheet, sheet_names};
    let Some(dir) = samples() else { return };
    let mut books: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .flat_map(|d| std::fs::read_dir(d.path()).into_iter().flatten().flatten())
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("xls") || x.eq_ignore_ascii_case("xlsx")))
        .collect();
    books.sort();
    for b in &books {
        let sheets = sheet_names(b).unwrap_or_else(|e| panic!("{}: {e}", b.display()));
        let d = read_sheet(b, None).unwrap_or_else(|e| panic!("{}: {e}", b.display()));
        let kinds: Vec<String> =
            d.columns.iter().take(5).map(|c| format!("{}:{:?}", c.name, c.data.kind())).collect();
        println!("{:<52} {} sheet(s) {:>5} rows {:>3} cols  {}", b.strip_prefix(&dir).unwrap().display(), sheets.len(), d.rows(), d.columns.len(), kinds.join(" "));
    }
    let a = read_sheet(&dir.join("Sample/Case Control DatabaseExample.xls"), None).unwrap();
    let b = read_sheet(&dir.join("Sample/Case Control DatabaseExample.xlsx"), None).unwrap();
    assert_eq!(a, b);
    assert!(a.rows() > 0);
}

/// Import CDC's Sample.mdb for entry: Oswego's 75 records, edit one, add
/// one, and Analysis reads 76 with the change.
#[test]
fn import_mdb_project_for_entry() {
    let Some(dir) = std::env::var_os("EPI_SAMPLES").map(std::path::PathBuf::from) else { return };
    if !epi_data::mdb::mdbtools_available() {
        return;
    }
    use epi_data::project::{FieldValue, Project};
    let dest = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("imported-sample.db");
    let _ = std::fs::remove_file(&dest);
    let mut p = Project::import_mdb(&dir.join("Sample/Sample.mdb"), &dest).unwrap();
    assert!(p.form_names().unwrap().iter().any(|f| f == "Oswego"));
    let f = p.form("Oswego").unwrap();
    let recs = p.records(&f).unwrap();
    assert_eq!(recs.iter().filter(|r| !r.deleted).count(), 75);
    // the first record's values load (dates stored with a time included)
    let first = p.load(&f, &recs[0].global_id).unwrap();
    assert!(first.iter().any(|(n, v)| n == "AGE" && matches!(v, FieldValue::Number(_))));
    // edit and add
    p.save(&f, Some(&recs[0].global_id), &[("AGE".into(), FieldValue::Number(99.0))]).unwrap();
    p.save(&f, None, &[("AGE".into(), FieldValue::Number(5.0)), ("ILL".into(), FieldValue::Bool(true))]).unwrap();
    let d = epi_data::open(&dest, Some("Oswego")).unwrap();
    assert_eq!(d.rows(), 76);
    assert!(matches!(&d.column("AGE").unwrap().data, epi_data::ColumnData::Number(v) if v.contains(&Some(99.0)) && v.contains(&Some(5.0))));
    // importing over an existing file is refused
    assert!(Project::import_mdb(&dir.join("Sample/Sample.mdb"), &dest).is_err());
}

/// Epi Info's Codes fields (H1N1 short form): choosing a state fills its
/// ANSI code; choosing a county fills the county's.
#[test]
fn codes_fields_from_epi_info() {
    let Some(dir) = std::env::var_os("EPI_SAMPLES").map(std::path::PathBuf::from) else { return };
    let out = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("h1n1-codes.db");
    let _ = std::fs::remove_file(&out);
    let p = epi_data::project::Project::import_mdb(&dir.join("H1N1ShortForm/H1N1ShortForm.mdb"), &out).unwrap();
    let form_name = p.form_names().unwrap().into_iter().find(|f| p.form(f).map(|x| x.field("StateReportingPII").is_some()).unwrap_or(false)).unwrap();
    let f = p.form(&form_name).unwrap();
    let st = &f.field("StateReportingPII").unwrap().def;
    assert_eq!(st.kind, epi_data::project::FieldType::Codes);
    let head = &st.code_table[0];
    assert_eq!(head.len(), 3, "{head:?}");
    // the columns fill real fields of the form, by name
    for h in &head[1..] {
        assert!(f.field(h).is_some(), "{h} is not a field: {head:?}");
    }
    assert!(st.code_table.len() > 50, "{} rows", st.code_table.len());
}

/// Epi Info's Mirror fields (Community Health Assessment): StudentID shown
/// again on later pages.
#[test]
fn mirror_fields_from_epi_info() {
    let Some(dir) = std::env::var_os("EPI_SAMPLES").map(std::path::PathBuf::from) else { return };
    let out = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("cha-mirror.db");
    let _ = std::fs::remove_file(&out);
    let p = epi_data::project::Project::import_mdb(&dir.join("CommunityHealthAssessment/CommunityHealthAssessment.mdb"), &out).unwrap();
    let mut found = 0;
    for name in p.form_names().unwrap() {
        let f = p.form(&name).unwrap();
        for m in f.fields.iter().filter(|x| x.def.kind == epi_data::project::FieldType::Mirror) {
            assert_eq!(m.def.mirror_of.as_deref(), Some("StudentID"), "{}", m.def.name);
            found += 1;
        }
    }
    assert!(found >= 2);
}

/// Epi Info's Grid fields (Hansen's disease case form): their columns read
/// with headings and types.
#[test]
fn grid_fields_from_epi_info() {
    let Some(dir) = std::env::var_os("EPI_SAMPLES").map(std::path::PathBuf::from) else { return };
    let out = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("hd-grids.db");
    let _ = std::fs::remove_file(&out);
    let p = epi_data::project::Project::import_mdb(&dir.join("HansensDisease/HansensDisease.mdb"), &out).unwrap();
    let mut grids = Vec::new();
    for name in p.form_names().unwrap() {
        for f in p.form(&name).unwrap().fields.iter().filter(|x| x.def.kind == epi_data::project::FieldType::Grid) {
            grids.push((f.def.name.clone(), f.def.grid.clone()));
        }
    }
    assert!(grids.len() >= 6, "{}", grids.len());
    let (_, med) = grids.iter().find(|(n, _)| n == "Medication_Grid").expect("medication grid");
    let names: Vec<&str> = med.iter().map(|c| c.name.as_str()).collect();
    assert!(names.contains(&"Medication_Grid_Medication") && names.contains(&"Medication_Grid_DateStarted"), "{names:?}");
    assert!(med.iter().any(|c| c.kind == epi_data::project::FieldType::Date), "{med:?}");
}
