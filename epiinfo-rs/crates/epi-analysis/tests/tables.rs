use epi_analysis::{crosstab, TableStats};
use epi_data::csv_reader::read_csv;

const DATA: &str = "Ate,Ill,Group\nYes,Yes,A\nYes,Yes,B\nYes,No,C\nNo,Yes,A\nNo,No,B\nNo,No,C\nNo,No,A\nYes,,B\n";

#[test]
fn two_by_two_puts_yes_first() {
    let d = read_csv(DATA.as_bytes()).unwrap();
    let t = crosstab(&d, "Ate", "Ill", None).unwrap();
    assert_eq!(t.row_labels, ["Yes", "No"]);
    assert_eq!(t.col_labels, ["Yes", "No"]);
    // a = ate & ill = 2, b = 1, c = 1, d = 3; one record missing Ill.
    assert_eq!(t.counts, [[2, 1], [1, 3]]);
    assert_eq!(t.missing, 1);
    let TableStats::TwoByTwo(r) = t.stats(0.95).unwrap() else { panic!() };
    assert!((r.odds_ratio.value.unwrap() - 6.0).abs() < 1e-12);
}

#[test]
fn larger_tables_are_ascending_with_chi_square() {
    let d = read_csv(DATA.as_bytes()).unwrap();
    let t = crosstab(&d, "Group", "Ill", None).unwrap();
    assert_eq!(t.row_labels, ["A", "B", "C"]);
    assert_eq!(t.col_labels, ["No", "Yes"]); // not 2 x 2: ascending
    assert_eq!(t.counts, [[1, 2], [1, 1], [2, 0]]);
    let TableStats::Larger { pearson, fisher } = t.stats(0.95).unwrap() else { panic!() };
    assert_eq!(pearson.df, 2.0);
    assert!(fisher.p > 0.0 && fisher.p <= 1.0);
}
