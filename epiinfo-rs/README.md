# Epi Info in Rust

A rebuild of [CDC Epi Info 7](https://github.com/Epi-Info/Epi-Info-Community-Edition)
in Rust, so it runs natively on Linux, macOS and Windows. Epi Info 7 is .NET
Framework / WinForms / WPF and runs only on Windows.

This folder lives in a fork of the Community Edition. The original C# and VB.NET
source next to it is the specification: each Rust module names the file it
replaces, and the tests check the Rust results against CDC's own code.

## Status

| Part | Replaces | State |
|---|---|---|
| `crates/epi-stats` – 2x2 table: OR, RR, RD, chi-square, exact CMLE, Fisher and mid-p limits and p-values | `StatisticsRepository/Table.vb`, `EIExact.vb`, `StatLib.vb` | done, tested |
| `apps/epi-cli` – `epi tables a b c d` | StatCalc "Tables 2x2" | done |
| `apps/statcalc` – StatCalc (egui), **all 8 calculators**: population survey, cohort, unmatched case-control, chi square for trend, Tables (2 x 2), Poisson, binomial, matched pair | `StatCalc/`, `EpiDashboard/StatCalc/*`, `Strat2X2.vb`, `Epi.Statistics/pmccTable.cs` | done |
| Tables 2 x 2 x N (stratified, Mantel-Haenszel) | `Strat2X2.vb` | next |
| Stratified 2x2 (Mantel-Haenszel, exact), MxN tables | `Strat2X2.vb`, `Epi.Statistics/SingleMxN.cs` | planned |
| Analysis: data with `polars`; FREQ, MEANS, TABLES, regression, survival | `Epi.Windows.Analysis`, `StatisticsRepository/*` | planned |
| Projects and data entry: SQLite by default, PostgreSQL for shared use, `.mdb` import | `Epi.Windows.MakeView`, `Epi.Windows.Enter`, `Epi.Data.*` | planned |
| Maps: through [RustGIS](https://github.com/opengeos/RustGIS) (egui, Apache-2.0) instead of the discontinued ESRI WPF client | `Epi.Windows.Mapping` | planned |

![StatCalc, Tables (2 x 2)](docs/statcalc-2x2.png)

## Build and test

The GUI uses egui 0.37 (the same as RustGIS), which needs Rust 1.95 or newer.
On Ubuntu: `sudo apt install rustc-1.97 cargo-1.97`, then use `cargo-1.97`.

```bash
cargo test
cargo run -p epi-cli -- tables 46 29 17 33
RUSTC=rustc-1.97 cargo-1.97 run -p statcalc
RUSTC=rustc-1.97 cargo-1.97 run -p statcalc -- --screenshot shot.png   # save the window and quit
```

## How results are checked

`tests/oracle.rs` runs 392 tables (random small and large tables, zero cells,
90/95/99% confidence) and compares every field with CDC's `cTable.SigTable`.
`tests/r_reference.rs` compares the same tables with R (`fisher.test`,
`chisq.test`).

Known differences from Epi Info, all deliberate:

- **Small chi-square p-values** (2x2 table and chi square for trend). CDC's
  `PfromX2` / `calcP` return exactly 0 below about 1e-7. Rust returns the true value, which R confirms (e.g. 7.764e-9 for
  100,50,50,100).
- **Population survey at 97, 99 and 99.99%.** CDC finds z by bisection on an
  approximation; Rust uses the exact value. Sizes are identical at 80, 90, 95
  and 99.9%; at the other three, 83 of 1,524 test cases differ by at most 0.1%
  (defaults at 99.99%: Rust 1,511, Epi Info 1,512).
- **Cohort and unmatched case-control sample size** (CDC's code for the two
  is identical). Same cause: 37 of 4,572 numbers differ by one
  person per group (two in a total), always at a rounding boundary. Rust also
  works from the typed effect directly, where Epi Info first rounds the odds
  ratio to 5 decimals.
- **Poisson with large counts.** CDC's `poipdf` computes λʲ directly, which
  overflows for large counts; in the tests 25 of 310 inputs (all with 153+
  observed events) came back as infinity or NaN. Rust uses the incomplete
  gamma function and agrees with R's `ppois` to 12 digits everywhere,
  and with CDC to 1e-9 wherever CDC returns a number.
- **Binomial with large n.** Same kind of overflow in `binpdf`: 8 of 309 test
  inputs (all with n > 1,280) came back as NaN. Rust uses the incomplete beta
  function and matches R (`pbinom`, `binom.test`) to 11 digits everywhere.
  It also accepts a numerator equal to the total, which Epi Info refuses, and
  shows the Clopper–Pearson interval as a percentage as well as Epi Info's
  rounded counts.
- **Matched pairs.** CDC's exact two-tailed p (`pmccTable.twoFish`) leaves
  out the mirror-image outcome and so is too small (30 vs 10 discordant pairs:
  CDC 0.00145, correct 0.00222, as R's `binom.test`). When a discordant cell
  is 0, CDC adds 0.5 to both cells, which also changes McNemar's statistic and
  blanks the exact results; Rust reports an odds ratio of 0 or infinity with
  exact limits. McNemar p-values are exact (CDC's are off by up to ~1.2e-6),
  and exact limits are solved fully (CDC steps F by 0.0001). Odds ratio,
  Taylor limits, McNemar statistics and one-tailed exact p match CDC.
- **Confidence levels other than 90/95/99%.** CDC's fallback `ZFROMP(P)` returns
  a negative one-sided z. Rust uses the correct two-sided z. 90/95/99% keep
  CDC's rounded 1.64/1.96/2.58 so results match exactly.

Kept on purpose to match Epi Info: the risk-difference interval always uses
1.96, and `LowNPQ` is NaN only when the exposed row is empty.

R's `fisher.test` is less precise than CDC for the CMLE (its `uniroot`
tolerance is ~1e-4; for 46,29,17,33 R gives 3.05005, CDC and Rust give
3.050232). It also fails at extreme odds ratios, returning 0, 2^14 or 2^52.
So CDC is the tight check, and R the independent one.

`oracle/regenerate.sh` rebuilds all fixtures (`StatCheck` for the 2x2 table, `StatCalcOracle` for the sample-size calculators, whose CDC functions are copied verbatim from the WPF controls). It needs the .NET SDK and R.

## License

Apache-2.0, as the original.
