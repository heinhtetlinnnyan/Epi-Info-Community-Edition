//! `epi` — Epi Info statistics from the command line.
//!
//!   epi tables 46 29 17 33            single 2x2 table (StatCalc "Tables 2x2")
//!   epi tables 46 29 17 33 --conf 0.99

use epi_stats::table2x2::Estimate;
use epi_stats::TwoByTwo;
use std::process::ExitCode;

const USAGE: &str = "usage: epi tables <a> <b> <c> <d> [--conf 0.95]
       epi freq <file> [--form NAME] [--missing] [--codes] VARIABLE...

  freq: file is .csv, .xlsx/.xls/.ods, .db (SQLite / Epi Info) or .mdb;
        --form picks the form, table or sheet; --missing counts (.) too;
        --codes shows stored codes instead of value labels (as Epi Info).

                Outcome+  Outcome-
    Exposed+       a         b
    Exposed-       c         d";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("tables") => tables(&args[1..]),
        Some("freq") => freq_cmd(&args[1..]),
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}

fn tables(args: &[String]) -> ExitCode {
    let mut conf = 0.95;
    let mut cells = Vec::new();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if a == "--conf" {
            match it.next().and_then(|v| v.parse::<f64>().ok()) {
                Some(v) if v > 0.0 && v < 1.0 => conf = v,
                _ => {
                    eprintln!("--conf needs a number between 0 and 1, e.g. 0.95");
                    return ExitCode::from(2);
                }
            }
        } else {
            match a.parse::<f64>() {
                Ok(v) if v >= 0.0 && v.fract() == 0.0 => cells.push(v),
                _ => {
                    eprintln!("cell counts must be whole numbers >= 0, got {a:?}");
                    return ExitCode::from(2);
                }
            }
        }
    }
    let [a, b, c, d] = cells[..] else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    let r = TwoByTwo::new(a, b, c, d).analyze(conf);
    let pct = (conf * 100.0).round();

    println!();
    println!("                 Outcome+   Outcome-      Total");
    println!("  Exposed+   {a:>10} {b:>10} {:>10}", a + b);
    println!("  Exposed-   {c:>10} {d:>10} {:>10}", c + d);
    println!("  Total      {:>10} {:>10} {:>10}", a + c, b + d, a + b + c + d);
    println!();
    println!("  {:<32}{:>10}  {:>10}  {:>10}", "", "Estimate", "Lower", "Upper");
    println!("  {:<32}{:>34}", "", format!("{pct}% confidence interval"));
    row("Odds ratio (cross product)", &r.odds_ratio, "T");
    if let Some(e) = r.exact {
        row(
            "Odds ratio (MLE)",
            &Estimate { value: Some(e.cmle), lower: Some(e.midp_lower), upper: Some(e.midp_upper) },
            "M",
        );
        row(
            "",
            &Estimate { value: None, lower: Some(e.fisher_lower), upper: Some(e.fisher_upper) },
            "F",
        );
    }
    row("Risk ratio (RR)", &r.risk_ratio, "T");
    row("Risk difference (RD%)", &r.risk_difference, "T");
    println!("  (T = Taylor series; M = mid-p; F = Fisher exact)");
    println!();
    println!("  {:<32}{:>10}  {:>12}  {:>12}", "Statistical tests", "Chi-square", "1-tailed p", "2-tailed p");
    for (name, x) in [
        ("Chi-square, uncorrected", r.chi_uncorrected),
        ("Chi-square, Mantel-Haenszel", r.chi_mantel_haenszel),
        ("Chi-square, corrected (Yates)", r.chi_yates),
    ] {
        println!("  {:<32}{:>10}  {:>12}  {:>12}", name, num(x.value), "", p(x.p));
    }
    if let Some(e) = r.exact {
        println!("  {:<32}{:>10}  {:>12}  {:>12}", "Mid-p exact", "", p(e.midp_one_tailed()), "");
        println!(
            "  {:<32}{:>10}  {:>12}  {:>12}",
            "Fisher exact", "", p(e.fisher_p_one_tailed()), p(e.fisher_p_two_tailed)
        );
    } else {
        println!("  Exact tests: not computed (a row or column is empty)");
    }
    if r.lowest_expected < 5.0 {
        println!();
        println!(
            "  Note: an expected cell count is {:.2} (< 5); use the exact results.",
            r.lowest_expected
        );
    }
    println!();
    ExitCode::SUCCESS
}

fn row(name: &str, e: &Estimate, method: &str) {
    let f = |v: Option<f64>| v.map(num).unwrap_or_else(|| "Undefined".into());
    let value = if name.is_empty() { String::new() } else { f(e.value) };
    println!("  {:<32}{:>10}  {:>10}  {:>10}  ({method})", name, value, f(e.lower), f(e.upper));
}

fn num(v: f64) -> String {
    if v.is_infinite() {
        "Infinity".into()
    } else if v.is_nan() {
        "Undefined".into()
    } else {
        format!("{v:.4}")
    }
}

fn p(v: f64) -> String {
    if v < 1e-10 {
        format!("{v:.2e}")
    } else {
        format!("{v:.10}")
    }
}

fn freq_cmd(args: &[String]) -> ExitCode {
    let mut it = args.iter();
    let Some(path) = it.next() else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    let (mut form, mut vars) = (None, Vec::new());
    let mut opts = epi_analysis::FreqOptions::default();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--form" => form = it.next().cloned(),
            "--missing" => opts.include_missing = true,
            "--codes" => opts.codes = true,
            v => vars.push(v.to_string()),
        }
    }
    if vars.is_empty() {
        eprintln!("name at least one variable, e.g. epi freq data.csv ILL");
        return ExitCode::from(2);
    }
    let data = match epi_data::open(std::path::Path::new(path), form.as_deref()) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(1);
        }
    };
    println!("\n  {} records, {} variables", data.rows(), data.columns.len());
    for v in &vars {
        match epi_analysis::freq(&data, v, &opts) {
            Ok(t) => print_freq(&t),
            Err(e) => eprintln!("\n  {e}"),
        }
    }
    println!();
    ExitCode::SUCCESS
}

fn print_freq(t: &epi_analysis::FreqTable) {
    let w = t.rows.iter().map(|r| r.label.chars().count()).max().unwrap_or(0).max(t.variable.len()).max(5);
    println!("\n  {:<w$}  {:>9}  {:>8}  {:>12}", t.variable, "Frequency", "Percent", "Cum. Percent");
    for r in &t.rows {
        println!("  {:<w$}  {:>9}  {:>7.2}%  {:>11.2}%", r.label, r.count, r.percent, r.cum_percent);
    }
    println!("  {:<w$}  {:>9}  {:>7.2}%  {:>11.2}%", "Total", t.total, 100.0, 100.0);
    let method = match t.method {
        epi_stats::freq::LimitMethod::Exact => "Exact",
        epi_stats::freq::LimitMethod::Wilson => "Wilson",
    };
    println!("\n  {method} 95% Conf Limits");
    for r in &t.rows {
        println!("  {:<w$}  {:>7.2}%  {:>7.2}%", r.label, r.lower, r.upper);
    }
    if t.missing > 0 {
        println!("  ({} missing, not counted)", t.missing);
    }
}
