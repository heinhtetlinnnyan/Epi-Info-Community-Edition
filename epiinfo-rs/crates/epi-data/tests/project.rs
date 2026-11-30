//! Data entry storage: a project made here is an Epi Info 7 project — its
//! records read back through `epi_data::open` (Analysis READ), with value
//! labels; records save, change, delete (marked) and restore.

use epi_data::project::{validate, FieldDef, FieldType, FieldValue, Project};
use epi_data::{ColumnData, Date};
use std::path::PathBuf;

fn tmp(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("project-tests");
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join(name);
    let _ = std::fs::remove_file(&p);
    p
}

fn field(name: &str, kind: FieldType) -> FieldDef {
    FieldDef::new(name, name, kind)
}

/// An outbreak form on two pages with one field of each kind.
fn outbreak(path: &PathBuf) -> (Project, epi_data::project::Form) {
    let mut p = Project::create(path, "Outbreak").unwrap();
    let f = p.add_form("Cases").unwrap();
    let page1 = f.pages[0].page_id;
    p.add_field("Cases", page1, &field("Title", FieldType::Label)).unwrap();
    p.add_field("Cases", page1, &field("Name", FieldType::Text)).unwrap();
    let mut age = field("Age", FieldType::Number);
    (age.lower, age.upper, age.required) = (Some("0".into()), Some("120".into()), true);
    p.add_field("Cases", page1, &age).unwrap();
    let mut sex = field("Sex", FieldType::CommentLegal);
    sex.choices = vec!["1- Male".into(), "2- Female".into()];
    p.add_field("Cases", page1, &sex).unwrap();
    let page2 = p.add_page("Cases", "Exposure").unwrap().page_id;
    p.add_field("Cases", page2, &field("Ill", FieldType::YesNo)).unwrap();
    p.add_field("Cases", page2, &field("Onset", FieldType::Date)).unwrap();
    let mut food = field("Food", FieldType::Option);
    food.choices = vec!["Rice".into(), "Fish".into(), "Salad".into()];
    p.add_field("Cases", page2, &food).unwrap();
    let mut site = field("Site", FieldType::LegalValues);
    site.choices = vec!["Market".into(), "School".into()];
    p.add_field("Cases", page2, &site).unwrap();
    let f = p.form("Cases").unwrap();
    (p, f)
}

fn v(name: &str, val: FieldValue) -> (String, FieldValue) {
    (name.to_string(), val)
}

#[test]
fn enter_records_and_read_them_in_analysis() {
    let path = tmp("outbreak.db");
    let (mut p, f) = outbreak(&path);
    assert_eq!(f.pages.len(), 2);
    assert_eq!(f.fields.iter().map(|x| x.def.name.as_str()).collect::<Vec<_>>(), ["Title", "Name", "Age", "Sex", "Ill", "Onset", "Food", "Site"]);
    let a = p
        .save(&f, None, &[
            v("Name", FieldValue::Text("Ma Hla".into())),
            v("Age", FieldValue::Number(34.0)),
            v("Sex", FieldValue::Text("2- Female".into())),
            v("Ill", FieldValue::Bool(true)),
            v("Onset", FieldValue::Date(Date::from_ymd(2026, 11, 28).unwrap())),
            v("Food", FieldValue::Choice(1)),
            v("Site", FieldValue::Text("Market".into())),
        ])
        .unwrap();
    let b = p.save(&f, None, &[v("Name", FieldValue::Text("Ko Aung".into())), v("Age", FieldValue::Number(7.0)), v("Ill", FieldValue::Bool(false))]).unwrap();
    // change a field of the first record; others stay
    p.save(&f, Some(&a), &[v("Age", FieldValue::Number(35.0))]).unwrap();
    let back = p.load(&f, &a).unwrap();
    assert!(back.contains(&v("Age", FieldValue::Number(35.0))));
    assert!(back.contains(&v("Sex", FieldValue::Text("2".into())))); // the code is stored
    assert!(back.contains(&v("Food", FieldValue::Choice(1))));

    // Analysis reads the project: labels for Sex and Food, yes/no, dates
    let d = epi_data::open(&path, Some("Cases")).unwrap();
    assert_eq!(d.rows(), 2);
    let col = |n: &str| d.column(n).unwrap();
    assert_eq!(col("Sex").label(0).as_deref(), Some("Female"));
    assert_eq!(col("Food").label(0).as_deref(), Some("Fish"));
    assert!(matches!(&col("Ill").data, ColumnData::YesNo(x) if x == &vec![Some(true), Some(false)]));
    assert!(matches!(&col("Onset").data, ColumnData::Date(x) if x[0] == Date::from_ymd(2026, 11, 28)));
    assert!(d.column("Title").is_none()); // labels hold no data

    // delete: gone from Analysis, kept in the file, restorable
    p.set_deleted(&f, &b, true).unwrap();
    assert_eq!(epi_data::open(&path, Some("Cases")).unwrap().rows(), 1);
    assert_eq!(p.records(&f).unwrap().iter().filter(|r| r.deleted).count(), 1);
    p.set_deleted(&f, &b, false).unwrap();
    assert_eq!(epi_data::open(&path, Some("Cases")).unwrap().rows(), 2);

    // reopen the file
    let p2 = Project::open(&path).unwrap();
    assert_eq!(p2.form_names().unwrap(), ["Cases"]);
    assert_eq!(p2.records(&p2.form("Cases").unwrap()).unwrap().len(), 2);
}

#[test]
fn rules_are_checked() {
    let path = tmp("rules.db");
    let (mut p, f) = outbreak(&path);
    let age = &f.field("Age").unwrap().def;
    assert!(validate(age, &FieldValue::Missing).unwrap_err().contains("required"));
    assert!(validate(age, &FieldValue::Number(130.0)).unwrap_err().contains("between 0 and 120"));
    assert!(validate(age, &FieldValue::Number(40.0)).is_ok());
    let site = &f.field("Site").unwrap().def;
    assert!(validate(site, &FieldValue::Text("Mosque".into())).is_err());
    let food = &f.field("Food").unwrap().def;
    assert!(validate(food, &FieldValue::Choice(3)).is_err());
    // a save with a bad value changes nothing
    assert!(p.save(&f, None, &[v("Age", FieldValue::Number(-1.0))]).is_err());
    assert!(p.records(&f).unwrap().is_empty());
    // names
    assert!(p.add_field("Cases", f.pages[0].page_id, &field("Age", FieldType::Text)).unwrap_err().to_string().contains("already"));
    assert!(p.add_field("Cases", f.pages[0].page_id, &field("first name", FieldType::Text)).unwrap_err().to_string().contains("not a valid name"));
    assert!(p.add_field("Cases", f.pages[0].page_id, &field("UniqueKey", FieldType::Text)).is_err());
    assert!(p.add_form("Cases").is_err());
    assert!(Project::create(&path, "Again").is_err());
}

#[test]
fn page_added_after_records_exist() {
    let path = tmp("later.db");
    let (mut p, f) = outbreak(&path);
    let g = p.save(&f, None, &[v("Name", FieldValue::Text("A".into())), v("Age", FieldValue::Number(1.0))]).unwrap();
    let page3 = p.add_page("Cases", "Follow-up").unwrap().page_id;
    p.add_field("Cases", page3, &field("Recovered", FieldType::YesNo)).unwrap();
    let f = p.form("Cases").unwrap();
    p.save(&f, Some(&g), &[v("Recovered", FieldValue::Bool(true))]).unwrap();
    let d = epi_data::open(&path, Some("Cases")).unwrap();
    assert!(matches!(&d.column("Recovered").unwrap().data, ColumnData::YesNo(x) if x == &vec![Some(true)]));
}
