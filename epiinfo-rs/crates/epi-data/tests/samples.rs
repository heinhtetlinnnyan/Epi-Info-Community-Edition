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
