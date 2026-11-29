//! REGRESS on data: dummy coding, missing values, interactions and the
//! one-predictor correlations, checked against R lm().

use epi_analysis::{regress, TermSpec};
use std::path::PathBuf;

fn close(got: f64, want: f64, what: &str) {
    assert!((got - want).abs() < 1e-8 * want.abs().max(1.0), "{what}: got {got}, R {want}");
}

fn check(fit: &epi_stats::linear::LinearFit, want: &[(&str, f64, f64)]) {
    let got: Vec<&str> = fit.terms.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(got, want.iter().map(|w| w.0).collect::<Vec<_>>());
    for (t, (name, b, se)) in fit.terms.iter().zip(want) {
        close(t.coef, *b, &format!("{name} coef"));
        close(t.se, *se, &format!("{name} se"));
    }
}

#[test]
fn fixture_model() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/logistic_data.csv");
    let d = epi_data::open(&path, None).unwrap();
    let terms: Vec<TermSpec> = ["GROUP", "SMOKER", "Y"].map(TermSpec::parse).into();
    let r = regress(&d, "DOSE", &terms, 0.95).unwrap();
    assert_eq!((r.fit.n, r.missing), (79, 1));
    check(
        &r.fit,
        &[
            ("GROUP (rural/city)", 0.972235079135, 0.742426077101),
            ("GROUP (town/city)", -0.114609193260, 0.703409893973),
            ("SMOKER (Yes/No)", -1.719797608815, 0.592886819717),
            ("Y (Yes/No)", 2.096751943064, 0.641721048258),
            ("CONSTANT", 4.279272185188, 0.731133863949),
        ],
    );
    close(r.fit.terms[0].lower, -0.507081171444, "LCL");
    close(r.fit.r_squared, 0.179749508811, "r2");
    assert!(r.fit.pearson.is_none());
    assert!(regress(&d, "GROUP", &terms[2..], 0.95).unwrap_err().to_string().contains("number"));
}

#[test]
fn oswego_models() {
    let Some(dir) = std::env::var_os("EPI_SAMPLES").map(PathBuf::from) else { return };
    if !epi_data::mdb::mdbtools_available() {
        return;
    }
    let d = epi_data::open(&dir.join("Sample/Sample.mdb"), Some("Oswego")).unwrap();
    let terms: Vec<TermSpec> = ["SEX", "ILL", "VANILLA*SEX"].map(TermSpec::parse).into();
    let r = regress(&d, "AGE", &terms, 0.95).unwrap();
    check(
        &r.fit,
        &[
            ("SEX (Male/Female)", -1.05353715383, 9.18482036229),
            ("ILL (Yes/No)", 5.85481217439, 5.70236367743),
            ("VANILLA (Yes/No) * SEX (Male/Female)", 2.78578283521, 9.73176386070),
            ("CONSTANT", 32.80353715383, 5.07635329322),
        ],
    );
    close(r.fit.r_squared, 0.022710788530, "r2");
    // one predictor: correlations too
    let r = regress(&d, "AGE", &[TermSpec::parse("ILL")], 0.95).unwrap();
    check(&r.fit, &[("ILL (Yes/No)", 6.32983508246, 5.06732605579), ("CONSTANT", 32.93103448276, 3.96850684660)]);
    close(r.fit.pearson.unwrap().r, 0.020927581725_f64.sqrt(), "pearson");
    close(r.fit.spearman.unwrap().r, 0.125264845677, "spearman");
    print!("{}", epi_analysis::report::regress(&r, 0.95));
}
