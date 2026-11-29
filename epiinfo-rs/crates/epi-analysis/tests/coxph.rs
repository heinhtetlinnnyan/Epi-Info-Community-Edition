//! COXPH on CDC's Addicts sample (methadone clinics): Status 1 = left
//! treatment, Survival_Time_Days. Checked against R coxph(ties = "breslow").

use epi_analysis::{coxph, TermSpec};
use std::path::PathBuf;

fn close(got: f64, want: f64, what: &str) {
    assert!((got - want).abs() < 1e-8 * want.abs().max(1.0), "{what}: got {got}, R {want}");
}

fn addicts() -> Option<epi_data::Dataset> {
    let dir = PathBuf::from(std::env::var_os("EPI_SAMPLES")?);
    if !epi_data::mdb::mdbtools_available() {
        return None;
    }
    Some(epi_data::open(&dir.join("Sample/Sample.mdb"), Some("Addicts")).unwrap())
}

#[test]
fn addicts_models() {
    let Some(d) = addicts() else { return };
    let terms: Vec<TermSpec> = ["(Clinic)", "Prison_Record", "Methadone_dose__mg_day_"].map(TermSpec::parse).into();
    let r = coxph(&d, "Survival_Time_Days", &terms, "Status", "1", &[], 0.95).unwrap();
    assert_eq!((r.fit.n, r.failures), (238, 150));
    let want = [
        ("Clinic (2/1)", -0.9878581079082, 0.21145232748380),
        ("Prison_Record (Yes/No)", 0.3261332358585, 0.16794445007009),
        ("Methadone_dose__mg_day_", -0.0350450856796, 0.00640912494351),
    ];
    for (t, (name, b, se)) in r.fit.terms.iter().zip(want) {
        assert_eq!(t.name, name);
        close(t.coef, b, name);
        close(t.se, se, name);
    }
    close(-2.0 * r.fit.log_likelihood, 1347.2014976450, "-2LL");
    close(r.fit.score.0, 54.9130503101, "score");

    // stratified by clinic (separate baseline hazards)
    let terms: Vec<TermSpec> = ["Prison_Record", "Methadone_dose__mg_day_"].map(TermSpec::parse).into();
    let r = coxph(&d, "Survival_Time_Days", &terms, "Status", "1", &["Clinic".into()], 0.95).unwrap();
    close(r.fit.terms[0].coef, 0.3874425207248, "prison");
    close(r.fit.terms[0].se, 0.16983822682496, "prison se");
    close(r.fit.terms[1].coef, -0.0343994979482, "dose");
    close(-2.0 * r.fit.log_likelihood, 1194.2702502780, "-2LL stratified");
    assert!(epi_analysis::report::coxph(&r, 0.95).contains("stratified by Clinic"));
}

/// Without the samples: the leukaemia fixture, treatment as the only term
/// (Gehan's data less one record; R coxph Breslow).
#[test]
fn leukaemia_fixture() {
    let d = epi_data::open(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/km_data.csv"), None).unwrap();
    let r = coxph(&d, "SURVTIME", &[TermSpec::parse("TREATMENT")], "CENSORED", "0", &[], 0.95).unwrap();
    assert_eq!(r.fit.terms[0].name, "TREATMENT (Placebo/6-MP)");
    close(r.fit.terms[0].coef, 1.62179654572, "treatment");
    close(r.fit.terms[0].se, 0.427774432642, "treatment se");
    assert!(coxph(&d, "SURVTIME", &[TermSpec::parse("TREATMENT")], "CENSORED", "9", &[], 0.95).unwrap_err().to_string().contains("no failures"));
}
