# Epi Info Community Edition — Rust Rebuild: developer guide

> **Independent project — not CDC.** This is an independent rebuild. It is not
> made, endorsed, reviewed or supported by the U.S. Centers for Disease Control
> and Prevention (CDC). CDC has no connection with it and no responsibility for
> it; please do not contact CDC about it. Epi Info™ is a trademark of CDC, used
> here only to say where this work comes from. CDC's official Epi Info is at
> <https://www.cdc.gov/epiinfo>.

This is the guide for anyone who wants to work on this code: why it exists,
how it is put together, how it was built, how results are checked, and how
to add to it.

## Why: the philosophy

CDC's Epi Info 7 is an excellent public-health tool, but it is a .NET
Framework / WinForms / WPF program. It runs only on Windows, needs
installing (often impossible on office computers without administrator
rights), and its code is hard to change.

The idea here is simple: **move Epi Info from old Windows .NET to Rust, so
that further improvement becomes possible.** Not a new tool with new habits:
the same Epi Info people know, the same files, the same commands, the same
numbers. Once it is in plain, modern, tested Rust that runs everywhere,
anyone can improve it.

The result is **one local, standalone chain, from the entry form to the last
step of analysis and the report**:

```
Form Designer  →  Enter  →  project (.db file, or a shared PostgreSQL server)
                                    ↓
              Analysis (programs: READ, FREQ, TABLES, LOGISTIC, GRAPH, MAP…)
              Dashboard (live cards)
                                    ↓
              report: a web page (results, graphs, maps) to read, print, send
```

Everything runs on the person's own computer, offline. Nothing needs
installing: on Windows the programs run from a folder or a USB stick.

Principles we kept to throughout:

1. **Epi Info's original code is the specification.** The C# and VB.NET
   source sits beside this folder in the same repository. Every Rust module
   names the file it replaces, and the tests compare the Rust results with
   CDC's own code.
2. **Every number is cross-checked: CDC's code, R, and Python as needed.**
   CDC's own C#/VB.NET is compiled and run on the same inputs as the Rust
   (`oracle/StatCheck`, `oracle/StatCalcOracle`); R gives an independent
   answer (`oracle/r_*.R`: `fisher.test`, `glm`, `survival`, `survey`…);
   Python makes the test inputs (`oracle/make_*_inputs.py`) and, where
   needed, settles a disagreement by brute force (e.g. enumerating every
   possible table). Then CDC's sample projects check it on real Epi Info
   data. When CDC and R disagree, we find out who is right and keep the
   correct answer; the README lists every deliberate difference from Epi
   Info with its evidence.
3. **Epi Info's file formats stay.** A project made here has Epi Info 7's
   layout (`metaViews`, `metaFields`, `metaPages`, page tables, code tables,
   `metaGridColumns`…), so old projects open and new ones stay readable.
4. **Simple, fast and workable for real fieldwork.** Keyboard first, few
   clicks, clear messages in plain words, nothing half-saved. Where Epi Info
   is complicated (a drag-and-drop canvas), we chose the simpler way that
   keeps its strengths (a list-based designer that still lays questions side
   by side and prints the paper form).
5. **Local first.** No account, no server, no internet needed. The street-map
   background and a shared PostgreSQL project are the only network uses, and
   both are the user's choice.

## What is where

The Rust code lives in `epiinfo-rs/`, a Cargo workspace (about 28,000 lines,
216 tests).

### Libraries (`crates/`)

| Crate | What it does | Replaces |
|---|---|---|
| `epi-stats` | The statistics, with no dependencies but `libm`: 2×2 tables and exact methods, stratified (Mantel–Haenszel) tables, M×N with Fisher's exact, sample sizes, Poisson, binomial, matched pairs, means and tests, logistic (unconditional and conditional), linear regression, Kaplan–Meier, Cox, complex-sample (survey) estimates | `StatisticsRepository/*.vb`, `Epi.Statistics`, StatCalc |
| `epi-data` | Datasets (number, text, yes/no, date, date-time, missing), readers (CSV, Excel, SQLite, Epi Info forms, Access `.mdb` through jetdb), writers, and **projects**: forms, pages, every field type, records, rules, grids, related forms — on SQLite or PostgreSQL through one database layer (`db.rs`) | `Epi.Data.*`, `Epi.Core` (View, Page, Field…) |
| `epi-analysis` | The Analysis command language (lexer, parser, interpreter in `program/`), each command's work (FREQ, TABLES, MEANS, LOGISTIC, REGRESS, KMSURVIVAL, COXPH, GRAPH, MAP, MATCH, SUMMARIZE, MERGE, RELATE, WRITE…), the text reports | `Epi.Core.Interpreter`, `Epi.Analysis.Statistics` |
| `epi-graph` | Charts and maps as SVG, light and dark, a colour-blind-checked palette | Analysis graphs, Dashboard charts |
| `epi-map` | Boundary files (KML, GeoJSON, shapefile), Web Mercator, OpenStreetMap tiles with a disk cache | Epi Info Maps (ESRI) |
| `epi-ui` | What the windows share: fonts (Poppins, Lato; system fallback for Burmese, Thai, CJK…), the system file window, portable mode | — |

### Programs (`apps/`)

| Program | Binary | What it is |
|---|---|---|
| `enter` | `epi-enter` | Enter **and** the Form Designer ("Design form" mode): projects, forms, pages, fields, rules, templates, forms from spreadsheets, data dictionary, printed form, entry |
| `analysis` | `epi-analysis` | The Analysis window: program editor, command dialogs, output with graphs and maps, save as web page |
| `dashboard` | `epi-dashboard` | Cards (frequency, table, means, chart, map, line list) over one data source, refreshed live |
| `statcalc` | `epi-statcalc` | StatCalc's eight calculators |
| `epi-cli` | `epi` | The same analyses from the command line, and `epi run program.pgm` |

The GUI is [egui](https://github.com/emilk/egui) 0.37 (immediate mode: each
window is a function that draws its state every frame). The main outside
crates: `rusqlite` (bundled SQLite), `postgres`, `jetdb` (Access files, pure
Rust), `calamine` (Excel), `csv`, `shapefile`, `roxmltree`, `serde_json`,
`ureq` (map tiles), `rfd` (system file window), `image`.

### Other folders

- `oracle/` — the reference programs and fixtures: `StatCheck` and
  `StatCalcOracle` run CDC's own C# code; `r_*.R` run R; `make_*_inputs.py`
  make the test inputs; `regenerate.sh` rebuilds everything (needs the .NET
  SDK and R).
- `packaging/` — what goes into the downloads (Windows `portable.txt` and
  README, Linux menu entries and `install.sh`, the macOS `.app` script).
- `docs/` — screenshots used by the README.
- `../.github/workflows/epiinfo-rs.yml` — the automatic builds.

## How the data flows

**A project** is an Epi Info 7 database: a SQLite file (`survey.db`) or a
PostgreSQL database (`postgresql://user@server/survey`). For each form:

- `metaViews` (the form), `metaPages`, `metaFields` (one row per field: type,
  question, position, rules' columns…);
- a base table named after the form (`UniqueKey`, `RECSTATUS`,
  `GlobalRecordId`, `FKEY`, save times), and one table per page
  (`<form><PageId>`) with the fields' values, all keyed by `GlobalRecordId`;
- code tables for lists (`code<form><field>`), `metaGridColumns` and a table
  per grid (`<form><page><grid>`, rows linked by `FKEY`), `metaRules` for the
  simple check code (also written into `metaViews.CheckCode` as Epi Info
  check code).

Deleting a record marks it (`RECSTATUS = 0`), as Epi Info does; "delete for
good" is separate and asks first.

**Analysis** reads a form with `READ {survey.db}:Cases` (or an `.mdb`, CSV,
Excel sheet, or a PostgreSQL address). The form reader
(`epi-data/src/sqlite.rs`) joins the page tables into one dataset, adds value
labels from code tables and option lists, and shows only undeleted records
(SET PROCESS changes that). An `.mdb` is first converted to a temporary
SQLite copy by jetdb (`mdb.rs`), then read the same way.

**Reports** are text plus SVG graphs; the Analysis window and the Dashboard
save them as one self-contained web page.

## How it was built

In order, one piece at a time, each finished (tested, documented, committed)
before the next:

1. **StatCalc and the statistics** (`epi-stats`), because everything else
   stands on them. Each function was ported from CDC's VB.NET/C#, then run
   side by side with CDC's own code (compiled from this repository) on
   hundreds of generated inputs. Where CDC disagreed with R, we worked out
   who was right (often by enumerating every possible table) and kept the
   correct answer.
2. **Reading data** (`epi-data`): CSV, Excel, SQLite, Epi Info forms, `.mdb`.
3. **Analysis commands**, one by one: FREQ, TABLES, MEANS, then the
   command language, then LOGISTIC, REGRESS, KMSURVIVAL, COXPH, GRAPH,
   complex samples, weights, WRITE, SUMMARIZE / MERGE / RELATE, the
   housekeeping commands, SET, DIALOG, MATCH (Epi Info lists MATCH but never
   implemented it), MAP (likewise).
4. **The Analysis window**: editor, command dialogs, output, web page.
5. **Data entry**: project storage, then Enter, then the Form Designer, then
   check code (show only if, calculate, check, starts as), related forms,
   GPS, photos, `.mdb` import.
6. **The Dashboard**, **maps** (boundaries, points, street background), and
   **PostgreSQL** (one database layer for both; four people saving at once
   is tested).
7. **Epi Info's form-design strengths**, after studying MakeView: question
   first with names made from it, templates, forms from spreadsheets, side
   by side and group boxes, printed blank forms, the data dictionary, and
   the remaining field types (Codes, Mirror, Grid, Time, Phone, GUID).
8. **Packaging last**: portable mode, `.mdb` through jetdb (no outside tool),
   and automatic builds for Windows, macOS and Linux.

## Building and running

Rust 1.95 or newer (egui 0.37 needs it).

```bash
cd epiinfo-rs
cargo test                      # everything
cargo run -p enter              # Enter and the Form Designer (Demo project to try)
cargo run -p analysis           # the Analysis window
cargo run -p dashboard          # the Dashboard
cargo run -p statcalc           # StatCalc
cargo run -p epi-cli -- run oswego.pgm
```

On Ubuntu with an older system Rust: `sudo apt install rustc-1.97 cargo-1.97`,
then `RUSTC=rustc-1.97 cargo-1.97 …`.

Every window takes `--screenshot out.png` (draw, save, quit) and
`--theme light|dark`; Enter also `--form NAME --page N --design`; Analysis
`program.pgm --run`. These make the README's pictures and let changes be
checked without clicking.

The release build (`cargo build --release`) uses thin LTO and strips symbols.
Builds are memory-hungry; on a small machine use `-j 2`.

### Tests that need more

- **CDC's sample projects**: set `EPI_SAMPLES` to the `Projects` folder of an
  Epi Info 7 install (Sample.mdb with Oswego, LEUKEM2, Addicts; the H1N1,
  Hansen's disease, John Snow and other projects). The tests then also check
  results on real Epi Info data (Oswego: 46 ill, 29 not; VANILLA × ILL RR
  5.57; and so on), and compare jetdb with mdbtools when mdbtools is
  installed.
- **PostgreSQL**: set `EPI_PG=postgresql:///` (a server you may create
  databases on). The project and Enter tests then run against PostgreSQL as
  well, each in a fresh database, including several people saving at once.
- **R and CDC references**: the fixtures are checked in, so tests run without
  R or .NET. To rebuild them, `oracle/regenerate.sh`.

## How to add or port something

The way every feature here was made:

1. **Find the Epi Info code** that does it (the solution files beside
   `epiinfo-rs/`: `Epi.Core.Interpreter/Rules/Rule_*.cs` for Analysis
   commands, `StatisticsRepository/*.vb` for statistics,
   `Epi.Windows.MakeView` for the Form Designer, `Epi.Core` for fields…).
   Read what it really does, including its quirks.
2. **Write the Rust**, naming the file it replaces in the module's comment.
   Keep the logic in a library crate (testable without a window); the
   window only shows it.
3. **Check it**: against CDC's code (oracle), R (`r_*.R` → fixture CSV →
   a Rust test), and CDC's sample projects. Write the test before believing
   the code. If Epi Info is wrong, keep the correct answer and add a line
   with the evidence to "Known differences" in the README.
4. **Keep Epi Info's storage.** New field types and settings use Epi Info's
   own columns and tables, so imported projects work and nothing is lost.
5. **Make the window simple**: plain words, keyboard first, explain problems
   where they happen, never leave something half-done (check before saving).
6. **Test in the window** with `--screenshot`, and headless egui tests for
   anything that could crash at an odd size.
7. **Update the README** status table (what it does, what it replaces).

Code style: `cargo fmt` (the workspace uses long lines), comments say *why*,
messages to users are plain English without jargon.

## Packaging

`.github/workflows/epiinfo-rs.yml` runs the tests and builds on every push to
`rust-rebuild`; a tag `v*` (e.g. `v0.1.0`) publishes a Release:

- **Windows**: `EpiInfo-<version>-windows-portable.zip` — unzip anywhere (a
  USB stick, any folder) and run; no installing, no administrator rights.
  `portable.txt` beside the programs makes them keep everything (projects,
  output, templates, map tiles, temporary files, window settings) in the
  `Data` folder there and nowhere else (`crates/epi-ui/src/portable.rs`).
  No console window opens.
- **macOS**: `.app` bundles, one build for Apple chips and Intel (not signed:
  right-click → Open the first time).
- **Linux**: the programs, menu entries and `install.sh` (per user, no root).

## What is not done yet: open work for others

The original is about 613,000 lines of C# and VB.NET (plus 32,000 of XAML)
in 45 projects; this rebuild is about 28,500 lines of Rust including its
tests. Part of that gap is the leaner design, but part is Epi Info that has
not been rebuilt yet. Each item below is a good piece of work to take on;
the original code for it is in this repository (folder in brackets), so
the method in "How to add or port something" applies directly.

**Parts of Epi Info not rebuilt yet**

- **Web survey publishing** — publishing a form to Epi Info Web Survey /
  Web Enter and bringing the responses back (`Epi.Windows.WebSurveyExporter`,
  `Epi.Data.EpiWeb`, the Web dialogs in `Epi.Windows.MakeView`).
- **Android** — copying forms to the Epi Info Companion app and importing its
  data (`CopyToAndroid` in `Epi.Windows.MakeView`, `SyncFile2CSV` for sync files).
- **Data packages** — encrypted packages for sending field data and merging
  them centrally (`Epi.Windows.DataPackager`, `Epi.Windows.DataUnpackager`,
  `Epi.ImportExport`).
- **AnthStat** — child growth and nutrition (z-scores and centiles against
  the WHO/CDC references) (`AnthStat`, `NutriDataCalc.cs`).
- **Other databases** — SQL Server, MySQL, MongoDB, REDCap, Office files
  (`Epi.Data.SqlServer`, `Epi.Data.MySQL`, `Epi.Data.MongoDB`, `Epi.Data.REDCap`,
  `Epi.Data.Office`); SQLite and PostgreSQL are done.
- **Languages** — Epi Info ships Spanish and French (`es-ES`, `fr-FR`,
  `Epi.Windows.Globalization`); the windows here are in English only so far.
  Translations (Burmese among them; the fonts already draw it) are welcome.
- **Plugins** — Epi Info's plugin points for added commands and menus
  (`EpiInfoPlugin`, `EpiMenuCommandPlugin`).
- **The rest of the Dashboard** — gadgets not done here: aberration
  detection, combined frequency, Pareto, logistic and Kaplan–Meier gadgets,
  word cloud and others (`EpiDashboard/Gadgets`).
- **Richer maps** — several layers, dot density, map servers
  (`Epi.Windows.Mapping`); shaded areas, points and a street background are done.
- **Check code in full** — the whole Enter check-code language (GOTO,
  DIALOG, ASSIGN across forms…) and the **Command button** field that runs
  it (`Epi.Core.EnterInterpreter`, `Epi.Enter.CheckCodeEngine`); the simple
  rules here cover show only if, calculate, check and starts as.

**Smaller things**

- Excel output from WRITE; NOINTERCEPT in LOGISTIC and REGRESS.
- Encrypted (TLS) connections to PostgreSQL across the internet (an office
  network is fine today); importing an `.mdb` straight into PostgreSQL.
- Signed Windows and macOS builds (so Windows and macOS do not warn).
- A speed comparison with Epi Info 7 on the same Windows computer and the
  same large dataset (expected faster — compiled, in-memory — but not yet
  measured).

**Left out on purpose**

- Installers, the updater and MSIX packaging (`Setup`, `Updater`, `MSIX`):
  the portable folder replaces them.
- Silverlight (`SilverlightControls`): the technology no longer exists.

## Licence

Apache-2.0, as Epi Info 7 ([LICENSE](LICENSE)). [NOTICE](NOTICE) says where the
work comes from and that it is independent of CDC. The fonts are under the SIL
Open Font License (`crates/epi-ui/assets/fonts`); the outside Rust libraries'
licences go into each download as `THIRD-PARTY-LICENSES.txt`
(`packaging/third_party.py`).
