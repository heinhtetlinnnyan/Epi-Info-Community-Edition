//! `epi` — Epi Info statistics from the command line.
//!
//!   epi tables 46 29 17 33            single 2x2 table (StatCalc "Tables 2x2")
//!   epi tables 46 29 17 33 --conf 0.99

use epi_stats::table2x2::Estimate;
use epi_stats::TwoByTwo;
use std::process::ExitCode;

const USAGE: &str = "usage: epi tables <a> <b> <c> <d> [--conf 0.95]
       epi tables <file> [--form NAME] [--strata VAR] EXPOSURE OUTCOME
       epi freq <file> [--form NAME] [--missing] [--codes] VARIABLE...
       epi means <file> [--form NAME] VARIABLE [BY]
       epi means <file> [--form NAME] --hours FROM TO [BY]   (hours between two date-times)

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
        Some("means") => means_cmd(&args[1..]),
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}

fn tables(args: &[String]) -> ExitCode {
    // A file name first: cross-tabulate two variables from data.
    if let Some(first) = args.first() {
        if first != "--conf" && first.parse::<f64>().is_err() {
            return tables_data(args);
        }
    }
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
    print_cells(
        "Exposure",
        "Outcome",
        &["Exposed+".into(), "Exposed-".into()],
        &["Outcome+".into(), "Outcome-".into()],
        &[vec![a as u64, b as u64], vec![c as u64, d as u64]],
    );
    print_two_by_two(&r);
    ExitCode::SUCCESS
}

/// Print a table of counts with row and column totals.
fn print_cells(row_var: &str, col_var: &str, rows: &[String], cols: &[String], counts: &[Vec<u64>]) {
    let w0 = rows.iter().map(|r| r.chars().count()).max().unwrap_or(0).max(row_var.len()).max(5) + 2;
    let wc = cols.iter().map(|c| c.chars().count()).max().unwrap_or(0).max(6) + 2;
    println!();
    println!("  {:<w0$}{}", "", col_var);
    print!("  {:<w0$}", row_var);
    for c in cols {
        print!("{c:>wc$}");
    }
    println!("{:>wc$}", "Total");
    let mut col_tot = vec![0u64; cols.len()];
    for (r, row) in rows.iter().zip(counts) {
        print!("  {:<w0$}", r);
        for (j, x) in row.iter().enumerate() {
            print!("{x:>wc$}");
            col_tot[j] += x;
        }
        println!("{:>wc$}", row.iter().sum::<u64>());
    }
    print!("  {:<w0$}", "Total");
    for x in &col_tot {
        print!("{x:>wc$}");
    }
    println!("{:>wc$}", col_tot.iter().sum::<u64>());
    println!();
}

/// The single-table statistics, as StatCalc and Analysis TABLES show them.
fn print_two_by_two(r: &epi_stats::TwoByTwoResults) {
    let pct = (r.confidence * 100.0).round();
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
}

fn tables_data(args: &[String]) -> ExitCode {
    let mut it = args.iter();
    let path = it.next().expect("checked by caller");
    let (mut form, mut strata, mut vars) = (None, None, Vec::new());
    while let Some(a) = it.next() {
        match a.as_str() {
            "--form" => form = it.next().cloned(),
            "--strata" => strata = it.next().cloned(),
            v => vars.push(v.to_string()),
        }
    }
    let [exposure, outcome] = &vars[..] else {
        eprintln!("name an exposure and an outcome, e.g. epi tables oswego.mdb VANILLA ILL");
        return ExitCode::from(2);
    };
    let data = match epi_data::open(std::path::Path::new(path), form.as_deref()) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(1);
        }
    };
    if let Some(sv) = strata {
        return tables_strata(&data, exposure, outcome, &sv);
    }
    let t = match epi_analysis::crosstab(&data, exposure, outcome, None) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(1);
        }
    };
    print_cells(&t.exposure, &t.outcome, &t.row_labels, &t.col_labels, &t.counts);
    if t.missing > 0 {
        println!("  ({} records with a missing value left out)\n", t.missing);
    }
    match t.stats(0.95) {
        Ok(epi_analysis::TableStats::TwoByTwo(r)) => print_two_by_two(&r),
        Ok(epi_analysis::TableStats::Larger { pearson, fisher }) => {
            println!("  {:<24}{:>10}  {:>4}  {:>12}", "", "Chi-square", "df", "p");
            println!("  {:<24}{:>10}  {:>4}  {:>12}", "Pearson chi-square", num(pearson.chi_square), pearson.df, p(pearson.p));
            let how = match fisher.method {
                epi_stats::mxn::FisherMethod::Exact => "Fisher exact".to_string(),
                epi_stats::mxn::FisherMethod::Simulated { tables } => format!("Fisher (simulated, {tables} tables)"),
            };
            println!("  {:<24}{:>10}  {:>4}  {:>12}", how, "", "", p(fisher.p));
            if pearson.min_expected < 5.0 {
                println!("\n  An expected value is < {}. Chi-square may not be a valid test.", if pearson.min_expected < 1.0 { 1 } else { 5 });
            }
            println!();
        }
        Err(e) => eprintln!("{e}"),
    }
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
    if v.is_nan() {
        return "Undefined".into();
    }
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

fn tables_strata(data: &epi_data::Dataset, exposure: &str, outcome: &str, strata_var: &str) -> ExitCode {
    let st = match epi_analysis::crosstab_strata(data, exposure, outcome, strata_var) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(1);
        }
    };
    for (label, t) in &st.strata {
        println!("\n  {} = {}", st.strata_var, label);
        print_cells(&t.exposure, &t.outcome, &t.row_labels, &t.col_labels, &t.counts);
        if t.is_two_by_two() {
            if let Ok(epi_analysis::TableStats::TwoByTwo(r)) = t.stats(0.95) {
                let f = |e: &Estimate| {
                    let g = |v: Option<f64>| v.map(num).unwrap_or_else(|| "Undefined".into());
                    format!("{} ({} - {})", g(e.value), g(e.lower), g(e.upper))
                };
                println!("  Odds ratio {}    Risk ratio {}", f(&r.odds_ratio), f(&r.risk_ratio));
            }
        }
    }
    if st.strata_missing > 0 {
        println!("\n  ({} records with {} missing left out)", st.strata_missing, st.strata_var);
    }
    let Some(r) = st.summary(0.95) else {
        println!("\n  (Summary statistics need every stratum to be 2 x 2.)\n");
        return ExitCode::SUCCESS;
    };
    println!("\n  SUMMARY: crude and adjusted ({} strata)", st.strata.len());
    println!("  {:<34}{:>10}  {:>10}  {:>10}", "", "Estimate", "Lower", "Upper");
    row("Crude odds ratio (cross product)", &r.crude.odds_ratio, "T");
    row("Adjusted odds ratio (MH)", &r.mh_odds_ratio, "RGB");
    if let Some(e) = r.exact {
        row("Adjusted odds ratio (MLE)", &Estimate { value: Some(e.cmle), lower: Some(e.fisher_lower), upper: Some(e.fisher_upper) }, "exact");
    }
    row("Crude risk ratio", &r.crude.risk_ratio, "T");
    row("Adjusted risk ratio (MH)", &r.mh_risk_ratio, "GR");
    println!("\n  {:<44}{:>10}  {:>3}  {:>12}", "", "Chi-square", "df", "p");
    println!("  {:<44}{:>10}  {:>3}  {:>12}", "Mantel-Haenszel summary, uncorrected", num(r.mh_chi.value), 1, p(r.mh_chi.p));
    println!("  {:<44}{:>10}  {:>3}  {:>12}", "Mantel-Haenszel summary, corrected", num(r.mh_chi_corrected.value), 1, p(r.mh_chi_corrected.p));
    let h = &r.homogeneity;
    for (name, x) in [
        ("Homogeneity of OR: Breslow-Day-Tarone", h.breslow_day),
        ("Homogeneity of OR: Woolf", h.woolf_odds_ratio),
        ("Homogeneity of RR: Woolf", h.woolf_risk_ratio),
    ] {
        println!("  {:<44}{:>10}  {:>3}  {:>12}", name, num(x.value), x.df, p(x.p));
    }
    println!();
    ExitCode::SUCCESS
}

fn means_cmd(args: &[String]) -> ExitCode {
    let mut it = args.iter();
    let Some(path) = it.next() else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    let (mut form, mut vars, mut hours) = (None, Vec::new(), None);
    while let Some(a) = it.next() {
        match a.as_str() {
            "--form" => form = it.next().cloned(),
            "--hours" => match (it.next(), it.next()) {
                (Some(f), Some(t)) => hours = Some((f.clone(), t.clone())),
                _ => {
                    eprintln!("--hours needs two date-time variables, e.g. --hours TIMESUPPER DATEONSET");
                    return ExitCode::from(2);
                }
            },
            v => vars.push(v.to_string()),
        }
    }
    if let Some((from, to)) = &hours {
        vars.insert(0, format!("HOURS({from},{to})"));
    }
    let (var, by) = match &vars[..] {
        [v] => (v, None),
        [v, b] => (v, Some(b.as_str())),
        _ => {
            eprintln!("name a numeric variable and, optionally, a grouping variable, e.g. epi means data.mdb AGE ILL");
            return ExitCode::from(2);
        }
    };
    let mut data = match epi_data::open(std::path::Path::new(path), form.as_deref()) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(1);
        }
    };
    if let Some((from, to)) = &hours {
        let col = |n: &str| data.column(n).map(|c| c.data.clone());
        let derived = match (col(from), col(to)) {
            (Some(a), Some(b)) => a.hours_until(&b),
            _ => {
                eprintln!("no variable called \"{from}\" or \"{to}\"");
                return ExitCode::from(1);
            }
        };
        let Some(h) = derived else {
            eprintln!("--hours needs date or date-time variables");
            return ExitCode::from(1);
        };
        data.set_column(epi_data::Column::new(var.clone(), h));
    }
    let m = match epi_analysis::means(&data, var, by) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(1);
        }
    };
    let w = m.groups.iter().map(|(l, _)| l.chars().count()).max().unwrap_or(0).max(m.by.as_deref().unwrap_or("").len()).max(4) + 2;
    let head = m.by.clone().unwrap_or_default();
    println!("\n  {} {}", m.variable, m.by.as_deref().map(|b| format!("by {b}")).unwrap_or_default());
    println!("\n  {:<w$}{:>8}{:>12}{:>12}{:>12}{:>12}", head, "Obs", "Total", "Mean", "Variance", "Std Dev");
    for (l, d) in &m.groups {
        println!("  {:<w$}{:>8}{:>12}{:>12.4}{:>12.4}{:>12.4}", l, d.obs, d.total, d.mean, d.variance, d.std_dev);
    }
    println!("\n  {:<w$}{:>10}{:>10}{:>10}{:>10}{:>10}{:>10}", head, "Minimum", "25%", "Median", "75%", "Maximum", "Mode");
    for (l, d) in &m.groups {
        println!("  {:<w$}{:>10}{:>10}{:>10}{:>10}{:>10}{:>10}", l, d.min, d.p25, d.median, d.p75, d.max, d.mode);
    }
    if m.missing > 0 {
        println!("  ({} records with a missing value left out)", m.missing);
    }
    let Some(t) = m.tests else {
        let d = &m.groups[0].1;
        println!("\n  T statistic (mean = 0) = {}, df = {}, p = {}\n", num(d.t_zero), d.obs - 1.0, p(d.t_zero_p));
        return ExitCode::SUCCESS;
    };
    if let Some((pooled, welch)) = t.t_tests {
        println!("\n  T-test (difference in means, first group minus second)");
        println!("  {:<15}{:>10}{:>12}{:>12}{:>10}{:>9}{:>14}", "Method", "Mean", "LCL 95%", "UCL 95%", "t", "df", "p");
        for (name, x) in [("Pooled", pooled), ("Satterthwaite", welch)] {
            println!("  {:<15}{:>10.4}{:>12.4}{:>12.4}{:>10.4}{:>9.2}{:>14}", name, x.diff, x.lower, x.upper, x.t, x.df, p(x.p));
        }
    }
    let a = t.anova;
    println!("\n  ANOVA, a parametric test for inequality of population means");
    println!("  {:<10}{:>14}{:>6}{:>14}{:>12}{:>14}", "Variation", "SS", "df", "MS", "F", "p");
    println!("  {:<10}{:>14.4}{:>6}{:>14.4}{:>12.4}{:>14}", "Between", a.ss_between, a.df_between, a.ms_between, a.f, p(a.p));
    println!("  {:<10}{:>14.4}{:>6}{:>14.4}", "Within", a.ss_within, a.df_within, a.ms_within);
    println!("  {:<10}{:>14.4}{:>6}", "Total", a.ss_between + a.ss_within, a.df_between + a.df_within);
    println!("\n  Bartlett's test for inequality of population variances");
    println!("  chi-square = {}, df = {}, p = {}", num(t.bartlett.statistic), t.bartlett.df, p(t.bartlett.p));
    let kw = if m.groups.len() == 2 { "Mann-Whitney/Wilcoxon two-sample test (Kruskal-Wallis for two groups)" } else { "Kruskal-Wallis test for inequality of population means" };
    println!("\n  {kw}");
    println!("  H = {}, df = {}, p = {}\n", num(t.kruskal_wallis.statistic), t.kruskal_wallis.df, p(t.kruskal_wallis.p));
    ExitCode::SUCCESS
}
