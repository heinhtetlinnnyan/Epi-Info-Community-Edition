# Epi Info Community Edition — Rust Rebuild

> **Independent project — not CDC.** This is an independent rebuild. It is not
> made, endorsed, reviewed or supported by the U.S. Centers for Disease Control
> and Prevention (CDC). CDC has no connection with it and no responsibility for
> it; please do not contact CDC about it. Epi Info™ is a trademark of CDC, used
> here only to say where this work comes from. CDC's official Epi Info is at
> <https://www.cdc.gov/epiinfo>.

[Epi Info 7](https://github.com/Epi-Info/Epi-Info-Community-Edition) with a new
engine: Rust instead of Windows .NET. It runs on Windows, macOS and Linux,
offline.

Same forms, same files, same commands. Every number is checked against CDC's
own code, R and CDC's sample projects.

- **Download:** the [Releases](../../releases) page.
- **Work on it:** [DEVELOPING.md](DEVELOPING.md).

## What's in it

**Enter and the Form Designer** (`epi-enter`)

- Make forms the way Epi Info does: type the question, and the field name
  follows. Press Enter for the next one.
- Every Epi Info field type but the Command button: text, numbers, dates,
  times, yes/no, lists, coded lists, Codes (one answer fills others), Mirror,
  Grid, photos, GPS, automatic IDs, related forms.
- Rules: show only if, calculate, check, starts as.
- Templates, forms from Excel, questions side by side, group boxes, a data
  dictionary, and a printed blank form for paper collection.
- Projects in a SQLite file, or on a PostgreSQL server for several people at
  once. Old Epi Info `.mdb` projects open directly.

**Analysis** (`epi-analysis`, and `epi` on the command line)

- Epi Info's command language: READ, SELECT, DEFINE, ASSIGN, IF, RECODE, SORT,
  LIST, WRITE, MERGE, RELATE, SUMMARIZE, SET, DIALOG and the rest.
- Statistics: FREQ, TABLES, MEANS, LOGISTIC (and matched), REGRESS,
  KMSURVIVAL, COXPH, MATCH, complex samples, weights.
- GRAPH (all seven chart types) and MAP (shaded areas or points, with an
  optional street map).
- Dialogs for each command. Results save as one web page.

**Dashboard** (`epi-dashboard`)

- Cards for frequencies, tables, means, charts, maps and line lists, with a
  filter. It refreshes to follow data entry live.

**StatCalc** (`epi-statcalc`)

- All eight calculators: population survey, cohort, case-control, trend,
  2×2 (with strata), Poisson, binomial, matched pairs.

Not rebuilt yet: web and Android publishing, data packages, AnthStat, more
databases, translations. See [DEVELOPING.md](DEVELOPING.md#open-work).

## Pictures

Analysis running a program on CDC's Oswego outbreak:

![Analysis window](docs/analysis-window.png)

The Dashboard:

![Dashboard](docs/dashboard.png)

John Snow's cholera deaths, Soho 1854, on a street map:

![John Snow map](docs/map-johnsnow.png)

Uninsured share by county, Maryland:

![Dashboard map](docs/dashboard-map.png)

A form laid out like paper, and a Grid field:

![Enter layout](docs/enter-layout.png)

![Grid](docs/enter-grid.png)

Enter and the Form Designer, on the demo form:

![Enter window](docs/enter-window.png)

![Form Designer](docs/form-designer.png)

StatCalc:

![StatCalc, Tables (2 x 2)](docs/statcalc-2x2.png)

The fonts are Poppins and Lato. Burmese, Thai, Chinese and Arabic use the
system's fonts and render correctly:

![Font check](docs/statcalc-fonts.png)

## Build

Rust 1.95 or newer. On Ubuntu: `sudo apt install rustc-1.97 cargo-1.97`.

```bash
cargo test
cargo run -p enter
cargo run -p analysis -- oswego.pgm --run
cargo run -p epi-cli -- tables Sample.mdb --form Oswego VANILLA ILL
```

More in [DEVELOPING.md](DEVELOPING.md).

## How results are checked

CDC's own C# and VB.NET run on the same inputs as the Rust, often hundreds of
cases per function. R checks them independently. Python makes the inputs and
breaks ties by brute force. CDC's sample projects check them on real data:
Oswego, LEUKEM2, Addicts, Smoke, H1N1, Hansen's disease, John Snow and more.

Old `.mdb` files are read by [jetdb](https://crates.io/crates/jetdb), in pure
Rust. On all 19 CDC sample projects it matches mdbtools on 670 tables and
60,578 rows. Where they differ, mdbtools is wrong: it drops GUIDs, garbles
dates before 1900 and cuts text at 199,999 characters.

### Where we differ from Epi Info, on purpose

Each of these is a bug or approximation in Epi Info 7. The Rust gives the
correct answer, confirmed by R.

- **Tiny chi-square p-values.** Epi Info returns 0 below about 1e-7; the Rust
  returns the true value (e.g. 7.764e-9 for 100, 50, 50, 100).
- **Fisher's exact test, M×N tables.** CDC's translation of the algorithm is
  wrong on 22 of 161 test tables, by up to 0.045. The Rust matches R. For
  tables too big to solve exactly, it gives a labelled simulated p-value
  instead of an error.
- **Matched pairs.** Epi Info's exact two-tailed p leaves out half the tail
  (30 vs 10 pairs: 0.00145, correct 0.00222). It also adds 0.5 to empty cells.
- **Conditional logistic regression** with more than one case per set is
  wrong in Epi Info. The Rust uses the exact likelihood and matches R's
  `clogit` on 120 datasets.
- **Poisson and binomial** with large counts overflow in Epi Info (infinity or
  NaN). The Rust matches R to 11–12 digits.
- **Sample sizes.** Epi Info approximates z at 97, 99 and 99.99%; a few results
  differ by one person.
- **Stratified tables.** Records missing the stratum variable are left out
  (Epi Info makes a "NULL" stratum). The corrected MH chi-square follows R.
- **Confidence levels** other than 90, 95 and 99% get the right z (Epi Info's
  fallback is negative).
- **Value labels.** FREQ shows "Male" and "Female", not the codes 1 and 2.
  `--codes` gives Epi Info's output.
- **COXPH** with STRATAVAR fits a stratified model; Epi Info never finished it.
- **MATCH and MAP** work; Epi Info lists them but never implemented them.

Checked against R throughout: LOGISTIC (`glm`), REGRESS (`lm`), KMSURVIVAL
(`survfit`, `survdiff`), COXPH (`coxph`, Breslow ties as Epi Info), complex
samples (`survey`), weights, MATCH (`clogit`, `mantelhaen.test`).

Kept to match Epi Info: 1.64, 1.96 and 2.58 for 90, 95 and 99%, and 1.96 for
the risk-difference interval.

## Licence

Apache-2.0, like Epi Info 7 ([LICENSE](LICENSE)). [NOTICE](NOTICE) says where
the work comes from and that it is independent of CDC.
