//! FREQ on Epi Info's sample projects (skipped unless EPI_SAMPLES points at
//! them and mdbtools is installed; see epi-data's tests/samples.rs).

use epi_analysis::freq;
use epi_stats::freq::LimitMethod;
use std::path::PathBuf;

fn project(rel: &str, form: &str) -> Option<epi_data::Dataset> {
    let dir = PathBuf::from(std::env::var_os("EPI_SAMPLES")?);
    if !epi_data::mdb::mdbtools_available() {
        return None;
    }
    Some(epi_data::open(&dir.join(rel), Some(form)).unwrap())
}

/// CDC's Oswego case study: FREQ ILL gives No 29 (38.67%), Yes 46 (61.33%),
/// exact limits as Epi Info prints them; 54 ate vanilla ice cream.
#[test]
fn oswego_freq() {
    let Some(d) = project("Sample/Sample.mdb", "Oswego") else { return };
    let t = freq(&d, "ILL", false).unwrap();
    assert_eq!(t.method, LimitMethod::Exact);
    let rows: Vec<(&str, u64)> = t.rows.iter().map(|r| (r.label.as_str(), r.count)).collect();
    assert_eq!(rows, [("No", 29), ("Yes", 46)]);
    let yes = &t.rows[1];
    assert!((yes.percent - 61.333333).abs() < 1e-4);
    assert!((yes.lower - 49.379584).abs() < 1e-4 && (yes.upper - 72.363187).abs() < 1e-4);
    let v = freq(&d, "VANILLA", false).unwrap();
    assert_eq!(v.rows.iter().find(|r| r.label == "Yes").unwrap().count, 54);
}

/// Lyme has 1,159 records, so FREQ switches to Wilson limits.
#[test]
fn lyme_uses_wilson() {
    let Some(d) = project("Lyme/Lyme.mdb", "CaseReport") else { return };
    let t = freq(&d, "Sex", false).unwrap();
    assert_eq!(t.total, 1159);
    assert_eq!(t.method, LimitMethod::Wilson);
}
