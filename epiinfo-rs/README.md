# Epi Info Community Edition — Rust Rebuild

> **Independent project — not CDC.** This is an independent rebuild. It is not
> made, endorsed, reviewed or supported by the U.S. Centers for Disease Control
> and Prevention (CDC). CDC has no connection with it and no responsibility for
> it; please do not contact CDC about it. Epi Info™ is a trademark of CDC, used
> here only to say where this work comes from. CDC's official Epi Info is at
> <https://www.cdc.gov/epiinfo>.

A rebuild of [CDC Epi Info 7](https://github.com/Epi-Info/Epi-Info-Community-Edition)
in Rust, so it runs natively on Linux, macOS and Windows. Epi Info 7 is .NET
Framework / WinForms / WPF and runs only on Windows.

How it was built, how results are checked and how to work on it:
**[DEVELOPING.md](DEVELOPING.md)**.

This folder lives in a fork of the Community Edition. The original C# and VB.NET
source next to it is the specification: each Rust module names the file it
replaces, and the tests check the Rust results against CDC's own code.

## Status

| Part | Replaces | State |
|---|---|---|
| `crates/epi-stats` – 2x2 table: OR, RR, RD, chi-square, exact CMLE, Fisher and mid-p limits and p-values | `StatisticsRepository/Table.vb`, `EIExact.vb`, `StatLib.vb` | done, tested |
| `apps/epi-cli` – `epi tables a b c d` | StatCalc "Tables 2x2" | done |
| `apps/statcalc` – StatCalc (egui), **all 8 calculators**: population survey, cohort, unmatched case-control, chi square for trend, Tables (2 x 2), Poisson, binomial, matched pair | `StatCalc/`, `EpiDashboard/StatCalc/*`, `Strat2X2.vb`, `Epi.Statistics/pmccTable.cs` | done |
| `epi-stats::stratified` – 2 x 2 x N: crude, Mantel–Haenszel OR (RGB limits) and RR (Greenland–Robins), MH chi-square, exact adjusted OR; on StatCalc's Tables screen | `Strat2X2.vb`, `EpiDashboard/StatCalc/TwoByTwo.xaml.cs` | done |
| `epi-stats::mxn` – M x N tables: Pearson chi-square, Fisher's exact (network algorithm, memory-capped; simulated p-value fallback) | `Epi.Statistics/SingleMxN.cs` | done (no screen yet: it belongs to Analysis) |
| `crates/epi-data` – datasets (number, text, yes/no, date, date-time; missing values); read CSV, Excel (.xlsx, .xls, .ods), SQLite, Epi Info 7 forms and Access `.mdb` projects (via jetdb, pure Rust) | `Epi.Data.*`, Analysis `READ` | done |
| `crates/epi-analysis` – FREQ (counts, percents, exact/Wilson limits as Epi Info, value labels); TABLES (2 x 2 with full statistics, larger tables with chi-square and Fisher, strata with MH, exact and Breslow–Day/Woolf homogeneity); MEANS (descriptives, t-tests, ANOVA, Bartlett, Kruskal–Wallis); `epi freq`, `epi tables <file> [--strata VAR] EXPOSURE OUTCOME`, `epi means <file> VAR [BY]` | `Epi.Analysis.Statistics/Frequency.cs`, `freq.vb` | done |
| `epi_analysis::program` – the Analysis command language: READ, SELECT, DEFINE, ASSIGN, IF/ELSE, RECODE, FREQ, TABLES, MEANS, LIST, SORT, TYPEOUT, Epi Info functions (HOURS, DAYS, YEARS, ROUND, SUBSTRING, …); `epi run program.pgm` | `Epi.Core.Interpreter` | first set done (other commands are skipped with a note) |
| `epi_analysis::logistic` – LOGISTIC: unconditional logistic regression with odds ratios, Wald limits, score and likelihood-ratio tests; text and `(VAR)` terms as dummies, Yes/No terms, `A*B` interactions; `epi logistic <file> [--match SET] OUTCOME TERM...` and the LOGISTIC command; MATCHVAR = conditional logistic regression for matched sets | `StatisticsRepository/EILogisticRegression.vb`, `EIDummyVariables.vb` | done (WEIGHTVAR, NOINTERCEPT next) |
| `epi_analysis::regress` – REGRESS: linear regression (coefficients with t limits, F-tests, r², ANOVA table, Pearson/Spearman for one predictor), same term coding as LOGISTIC (`epi_analysis::model`); `epi regress <file> OUTCOME TERM...` and the REGRESS command | `StatisticsRepository/EILinearRegression.vb` | done (WEIGHTVAR, NOINTERCEPT next) |
| `epi_analysis::kmsurvival` – KMSURVIVAL: Kaplan–Meier tables by group (Greenwood limits, median survival), log-rank and Wilcoxon (Gehan–Breslow) tests; `epi kmsurvival <file> [--by GROUP] TIME STATUS VALUE` and the KMSURVIVAL command | `StatisticsRepository/EIKaplanMeierSurvival.vb`, `EICoxGraph.vb` (`logrank2`) | done (survival graph, WEIGHTVAR next) |
| `epi_analysis::coxph` – COXPH: Cox proportional hazards (Breslow ties), hazard ratios with limits, score and likelihood-ratio tests, terms coded as in LOGISTIC, STRATAVAR = stratified model; `epi coxph <file> [--strata VAR] TIME STATUS VALUE TERM...` and the COXPH command | `StatisticsRepository/EICoxProportionalHazards.vb`, `EICoxLikelihood.vb` | done (time functions, WEIGHTVAR, survival graphs next) |
| `epi-graph` + `epi_analysis::graph` – GRAPH: epidemic curves (dates, date-times or numbers in any INTERVAL, empty intervals kept, stacked by a second variable, STRATAVAR = one graph per value), column charts, and the Kaplan–Meier curve drawn with KMSURVIVAL; SVG in light and dark themes with a colour-blind-checked palette; every graph prints its counts; `epi graph` and the GRAPH command (`epi run` writes `<program>_graphN.svg`) | `Epi.Core.Interpreter/Rules/Rule_Graph.cs`, `Epi.Windows.Analysis/Dialogs/GraphDialog.cs` | all seven types done: Epi Curve, Column, Bar (horizontal), Line, Area (stacked), Pie (ring with shares), Scatter |
| `apps/analysis` – the Analysis window (egui, binary `epi-analysis`): command list that inserts templates, program editor (Ctrl+Enter runs, open/save `.pgm`), output with results and graphs drawn in place, the dataset's variables (click to insert); light/dark; a dialog for READ (lists forms/tables/sheets), FREQ, TABLES, MEANS, LOGISTIC, REGRESS, KMSURVIVAL, COXPH, GRAPH, SELECT, SORT, LIST: pick variables from the dataset, see the command it writes, Insert or Insert & Run | `Epi.Windows.Analysis` (`Dialogs/*`) | done |
| Analysis window: variables listed first (with a search box), collapsible command groups; **Run all** (Ctrl+Enter, fresh session) and **Run selection** (Ctrl+Shift+Enter: the selected lines or the cursor's line, continuing the session as Epi Info does); **Save as web page** (results, graphs and the program in one .html; by default in `~/Documents/EpiInfo/`, name editable; then **Open page** / **Open folder**) | `Epi.Windows.Analysis` | done |
| `crates/epi-ui` – shared fonts and text styles of the windows | | done |
| `epi-stats::survey` + `epi_analysis::complex` – complex samples: FREQ, TABLES and MEANS with PSUVAR= (STRATAVAR= then the design's strata, WEIGHTVAR=): weighted percents with SE, t limits (df = PSUs − strata) and design effect; row percents and OR/RR/RD for 2 x 2; means by group and their difference; in programs, dialogs and `epi freq/tables/means --psu P [--weight W] [--design-strata S]` | `StatisticsRepository/EICSTables.vb`, `EICSMeans.vb` | done |
| `epi_data::project` – data entry storage: create Epi Info 7 projects in SQLite (metaDbInfo/metaViews/metaPages/metaFields, a base table and a table per page, as Epi Info lays them out); forms, pages, fields (text, uppercase, multiline, number, date, date-time, checkbox, yes/no, option, legal values, comment legal, labels) with required/range/length/choice rules; records saved, changed, deleted (RECSTATUS 0) and restored; what is entered reads back through READ with value labels | `Epi.Data`, `Epi.Core` (`View`, `Page`, `Field*`), Enter | storage done |
| `apps/enter` – Enter (egui, binary `epi-enter`): open a project, pick a form, type; one clean column per page, page tabs, inputs that fit each field (Yes/No buttons, options, drop-downs, Today for dates), required/range/length checks shown in red under the field; moving to another record saves it; New, Save, Delete/Restore, first/previous/next/last; Ctrl+S, Ctrl+N, Page Up/Down; a demo project to try | Enter (`Epi.Enter`) | first version done |
| Enter's **Design form** mode – a simple Form Designer (a list, no drag-and-drop): new project and forms, pages (add, rename, delete), fields of every type with question, required/read-only, min/max, max length and choices; reorder with ↑ ↓; a live preview of the page as Enter shows it. Once a form has records, field names and types are locked and fields with data cannot be deleted, so entered data never changes meaning | Form Designer (`Epi.Windows.MakeView`) | done |
| Check code, simply: per field **Show only if** (a builder: field, is/is not/more than…, value; AND), **Calculated as** (e.g. `YEARS(DOB, SYSTEMDATE)`), **Check** (a condition plus the message when it fails; waits until its fields have values), **Starts as** (e.g. SYSTEMDATE). Enter hides and skips fields, clears hidden ones on save, works out calculated fields, applies defaults to new records. Rules are kept in `metaRules` and written as Epi Info check code into `metaViews.CheckCode`; expressions run on the Analysis engine | Check code (`Epi.Core.EnterInterpreter`) | done (GOTO, DIALOG and the full language later) |
| `epi_analysis::combine` – SUMMARIZE (`N::COUNT(), M::AVG(AGE) TO T STRATAVAR=...`: COUNT, SUM, AVG, MIN, MAX, FIRST, LAST, STDEV, VAR; `READ T` reads the result), MERGE (`{file} ID::ID`: update matches and/or add new records, APPEND / UPDATE), RELATE (`{file} ID::CASEID`: add a linked table's fields, repeating for several matches; ALL / MATCHING) | `Rule_Summarize.cs`, `Rule_Merge.cs`, `Rule_Relate.cs` | done |
| Housekeeping commands: DISPLAY DBVARIABLES / TABLES / DBVIEWS, UNDEFINE (variables made in the session), HIDE / UNHIDE (incl. `* EXCEPT`; hidden ones stay out of `*` lists), DELETE / UNDELETE (marked for the session; PERMANENT drops them from the session data; files change only with WRITE), CANCEL SORT, ROUTEOUT {file} [APPEND] / CLOSEOUT (text, or a web page for .html), HEADER, TYPEOUT {file}, RUNPGM {file} (nesting guarded), QUIT | `Rule_*.cs` | done (SET, DIALOG next) |
| `epi_data::write` – WRITE: the current records (after SELECT/SORT) and chosen variables (`*`, a list, `* EXCEPT ...`) to CSV ("Text") or a SQLite table ("Epi7", `{file.db}:Table`); REPLACE, APPEND (columns matched by name) or refuse to overwrite; round-trips every kind of column; dialog, and `epi write` (also converts, e.g. .mdb → CSV) | `Epi.Core.Interpreter/Rules/Rule_Write.cs` | done (Excel output later) |
| `epi_analysis::weights` – WEIGHTVAR without PSUVAR: frequency weights (a record of weight 3 counts as three). FREQ, TABLES, MEANS, KMSURVIVAL repeat records by whole-number weights (so a table of counts gives exactly what the records give); LOGISTIC, REGRESS, COXPH weight their likelihood (any positive weight); in programs, dialogs and `--weight` on the CLI | `Frequency.cs`, `Means.cs`, `EILogisticRegression.vb`, ... | done | `Epi.Windows.Analysis`, `Epi.Analysis.Statistics`, `Epi.Core.Interpreter` | next |
| Related forms: a **Related form** field (Epi Info's type 20, `RelatedViewId`) is a button in Enter, e.g. **Members (3) →**: it saves the record and opens the other form showing only that record's records; new ones are linked (`FKEY` = the parent's `GlobalRecordId`); **◀ Back** returns. The designer picks the form or makes a new one. In Analysis, `READ {survey.db}:Household` then `RELATE Members` joins them with no keys | Related views (`Epi.Enter`, `Rule_Relate.cs`) | done |
| GPS location: **+ GPS location** in the designer adds Latitude (−90…90) and Longitude (−180…180) number fields; in Enter, pasting a whole location into the latitude box ("16.6741, 97.2096", "19.43 N, 99.13 W", a Google Maps / OpenStreetMap / geo: link) fills both, and **Show on map** opens it on OpenStreetMap. Any Number pair named …Lat/…Long works the same | Enter (GPS fields) | done |
| Photo field (Epi Info's Image, type 14): the picture is kept in the record (BLOB, JPEG/PNG/WebP up to 10 MB); in Enter type a file path or drop a picture on the window, see it on the form, Remove it. Analysis READ leaves photos out | Enter (Image field) | done |
| SET: `PROCESS = UNDELETED / DELETED / BOTH` (or `DELETED = NO / ONLY / YES`) chooses which records READ takes from a project and reads it again; `MISSING = ON` adds a (.) row to FREQ; `YN = "Yes","No","(.)"` and `(+)`, `(-)`, `(.)` relabel yes/no/missing in FREQ and TABLES; `PERCENTS = OFF` drops TABLES' row/column percents (on by default, as in Epi Info); `STATISTICS = NONE` prints counts only. Screen-only options (HYPERLINKS, SHOWPROMPTS, …) are accepted and do nothing; `SET` alone shows the settings | `Rule_Set.cs` | done |
| DIALOG: a message, or a question whose answer goes into a variable: `NUMERIC`, `TEXTINPUT`, `YN`, `DATEFORMAT` / `DATETIMEFORMAT` / `TIMEFORMAT`, a list of `"choices"`, `DBVALUES table VARIABLE` (the variable's values), `DBVARIABLES`, `DBVIEWS`, `READ` / `WRITE` (a file); `TITLETEXT=`. Programs now run in the background, so the Analysis window shows the box and the program waits for the answer (Cancel stops it); answers stay as variables across READs. Outside the window (`epi run`) messages are printed and questions stop with a note | `Rule_Dialog.cs` | done |
| MATCH (matched case-control): `MATCH EXPOSURE CASE MATCHVAR = SETID` (several MATCHVARs combine into one set key). Reports the sets (cases, controls, ratio; sets with only cases or only controls left out); for 1:1 pairs the pair table, pair odds ratio with Taylor and exact limits, McNemar and exact tests; for any matching the Mantel-Haenszel odds ratio (RGB limits) and the conditional MLE odds ratio. Epi Info 7 never implemented MATCH (its rule prints "not yet implemented"). Checked against R's `clogit(method="exact")`, `mantelhaen.test`, `mcnemar.test` (`crates/epi-analysis/tests/oracle_match.R`) | `Rule_Match.cs` (a stub) | done |
| `apps/dashboard` – the Dashboard (egui, binary `epi-dashboard`): one data source (**Open…** shows the system file window: CSV, Excel, Epi Info project; then pick the form), a filter (a SELECT condition), and cards: Frequency, Table (2×2 / M×N), Means, Chart (epi curve, column, bar, pie, line; split by a variable), Line list. Cards sit in a grid that fits the window, can be changed (✎), moved and removed. **Refresh** (or every 30 s) reads the data again, so it follows data entry live. Each card is one Analysis command, so a dashboard is saved (Save / Save as…) as an Analysis program (`.pgm`, also runs in Analysis) and every number matches Analysis; **Save as web page** writes the cards to one .html | Visual Dashboard (`EpiDashboard`) | first version done |
| File windows: every Open / Save / Choose button shows the system's own file window (Windows, macOS, Linux; `epi_ui::files`, rfd): Analysis program Open… / Save as…, READ and WRITE dialogs; Enter Open…, import an .mdb, new project file; Dashboard data and dashboard files. Each starts in the file's folder or `~/Documents/EpiInfo`, shows only the right kinds of file, and typing a path still works | — | done |
| Maps: `crates/epi-map` reads boundary files — KML (Google Earth), GeoJSON and shapefiles (.shp + .dbf) — with their attributes, and projects longitude/latitude (Web Mercator). **MAP** in Analysis (Epi Info 7's grammar, never implemented there): `MAP COUNT(ID) DISTRICT :: {districts.kml} : NAME` shades each area by the records whose key matches its attribute (COUNT, SUM, AVG, MIN, MAX; `DENOMINATOR = POP` for a rate; 5 quantile classes, "No data" in grey; lists the areas' values and keys that match no area); `MAP POINTS LATITUDE LONGITUDE * GROUP [:: {areas}]` puts a dot per record. Maps are charts, so they show in Analysis, in the Dashboard (**+ Map** card: Choose… the boundary file, pick the matching attribute) and in saved web pages. Checked on CDC's samples: Maryland counties (KML) by uninsured share, John Snow's 452 cholera deaths. RustGIS (opengeos) was considered: it is a whole GIS (GPU drawing, tiles, rasters), far more than shading areas needs, so maps stay a small crate of our own | Maps (`Epi.Windows.Enter` map field, EpiDashboard map), `MAP` grammar | done |
| Street-map background: `BACKGROUND=STREETS` on MAP (and a **Street map** tick on the Dashboard's Map card, on for new cards) puts OpenStreetMap under the areas or points; shading turns see-through, empty areas outlined. Following OSM's tile policy: a User-Agent naming this app, 2 downloads at a time, at most 30 tiles a map, tiles cached on disk for 30 days (`EPIINFO_CACHE`, else the user's cache folder) and "© OpenStreetMap contributors" on every map. Offline, cached tiles are used, else the map draws without them and says so. Off unless asked, so programs never go online by themselves | — | done |
| Faster form building, after Epi Info's Form Designer: type the **question first** and the field name is made from it as Epi Info does ("What is your age?" → `WhatIsYourAge`; non-Latin questions → `Field1`…; editable); **Enter** in the question box adds the field and starts the next of the same type; **Repeat last value** (Epi Info's `ShouldRepeatLast`): a new record starts with the last record's answer; new field types **Time** (9:05 pm → 21:05, Now button), **Phone number**, **Automatic ID** (made for each new record, read only) | MakeView field dialogs, `View.ComposeFieldNameFromPromptText` | done |
| Data dictionary: **Data dictionary** in the Form Designer writes every field page by page — name, question, type, what it accepts (ranges, lengths, choices with their codes), required / read only / repeats, and its rules — as one web page in `~/Documents/EpiInfo` to read, print or send with the data | MakeView `DataDictionary` | done |
| Templates and forms from spreadsheets, after Epi Info's MakeView: **Templates** in the Form Designer adds a block of questions to the page — ready-made *Interview* (interviewer repeats, date starts as today, consent), *Demographics* (age worked out from date of birth), *Symptoms* (onset shown only with a symptom, never in the future) and *Location* — or your own: save **this page** or the **whole form** as a template (`~/Documents/EpiInfo/Templates/*.json`). Clashing names get a number and the template's rules follow them. **From a spreadsheet…** makes a form from Excel/CSV: a *questionnaire sheet* (Epi Info's "form from Excel": one row per question with Question, Name, Type, Required, Choices, Page, Show if) or a *line list* (one column per variable; types from the values, text with few values becomes a drop-down) whose rows can come in as records | MakeView templates, `ProjectFromExcelDialog` | done |
| Paper look: a question can sit **beside the previous one** (stored as Epi Info stores layout: same top, further right, so forms made in Epi Info keep their side-by-side rows), and **Group** fields (Epi Info's type 21) draw a titled box around the questions ticked for it. **Print blank form** writes the form for paper collection — the same rows and boxes, answer lines, ☐ boxes for choices (coded lists show their codes), ranges, "Only if Ill = Yes" skip notes, each page on its own sheet — and opens it to print | MakeView canvas, Group field, Print | done |
| **Codes** field (Epi Info's type 18): a code table — pasted from Excel or typed, first line naming this field then the fields to fill — where choosing a row fills those fields (choose a township: its district and code follow; marked "from Township", not typed). Stored as Epi Info stores it (code table + `RelateCondition` column:FieldId), so Epi Info projects' Codes fields work too (checked on CDC's H1N1 form: state → ANSI code) | `DDLFieldOfCodes` | done |
| **Mirror** field (Epi Info's type 15): shows another field's answer again — the case ID at the top of every page — without storing it (`SourceFieldId`, as Epi Info; checked on CDC's Community Health Assessment). A Mirror's field and a Codes table's fields are checked before anything is saved | Mirror field | done |
| **Grid** field (Epi Info's type 16): a small table in the form — one row per medicine, contact, visit — with text, number, date, yes/no and list columns, + Row and ✕; each cell checked on save. Columns kept in `metaGridColumns` and rows in their own table (`<form><page><grid>`, `FKEY` = the record), as Epi Info does, so Analysis can READ a grid table and RELATE it; CDC's Hansen's disease grids read as they were made. Rows count as the field's data when it is deleted, and go with a record removed for good | `GridField`, `metaGridColumns` | done |
| PostgreSQL: a project can live on a PostgreSQL server so several people enter into it at once, each on their own computer. `epi_data::db` runs the same statements on SQLite or PostgreSQL (placeholders, column types, auto-numbering, case-insensitive names and table listings handled there); project storage and the form reader use it, so Enter, the Form Designer, Analysis `READ {postgresql://user@server/survey}:Cases` and the Dashboard all work on either. New records get their numbers one at a time under a table lock (tested: 4 people saving 25 records each at once, 100 records, numbers 1–100). Enter has a **Shared project on a server** panel (server, port, database, user, password); the password is kept only in memory and never shown or saved; programs can use `PGPASSWORD`. Tests run on both: `EPI_PG=postgresql:/// cargo test` | `Epi.Data.PostgreSQL` | done (TLS for servers across the internet later) |
| Maps: through [RustGIS](https://github.com/opengeos/RustGIS) (egui, Apache-2.0) instead of the discontinued ESRI WPF client | `Epi.Windows.Mapping` | planned |

The Analysis window running an Oswego program (FREQ, TABLES, an epidemic curve):

```sh
cargo run -p analysis -- oswego.pgm --run
```

![Analysis window](docs/analysis-window.png)

Dashboard, on CDC's Oswego sample (`cargo run -p dashboard`):

![Dashboard](docs/dashboard.png)

MAP POINTS with a street map (CDC's John Snow sample: cholera deaths, Soho 1854):

![John Snow map](docs/map-johnsnow.png)

A map card (CDC's Maryland sample: uninsured share by county):

![Dashboard map](docs/dashboard-map.png)

A Grid field (one row per medicine):

![Grid](docs/enter-grid.png)

A form laid out like paper — Name beside Case ID, a box around the person's details:

![Enter layout](docs/enter-layout.png)

Enter, on the demo outbreak form (`cargo run -p enter`, then **Demo project**):

![Enter window](docs/enter-window.png)

Designing the same form (**Design form**):

![Form Designer](docs/form-designer.png)

![StatCalc, Tables (2 x 2)](docs/statcalc-2x2.png)

StatCalc follows the desktop's light or dark setting, or a theme chosen at the
bottom of its menu (remembered between launches):

![StatCalc in light mode](docs/statcalc-light.png)

Typography: Poppins SemiBold for headings, Lato for text and numbers (its
digits are fixed-width, so columns line up), both bundled under the SIL Open
Font License (`crates/epi-ui/assets/fonts`). Other scripts — Burmese, Thai,
CJK, Arabic — are drawn with the system's fonts through eframe's automatic
fallback and shaped by harfrust, so stacked Burmese characters render
correctly (`--font-sample` shows a check screen):

![Font check](docs/statcalc-fonts.png)

## Build and test

The GUI uses egui 0.37 (the same as RustGIS), which needs Rust 1.95 or newer.
Access (`.mdb`) projects are read by [jetdb](https://crates.io/crates/jetdb), a pure-Rust reader: nothing to install, on Windows, macOS and Linux. On all 19 CDC sample projects it gives what mdbtools gives (670 tables, 60,578 rows), and better where mdbtools falls short: GUIDs, dates before 1900 (John Snow's 1854), text longer than 199,999 characters, full number precision. mdbtools is only used by that comparison test.
Tests against Epi Info's sample projects run when `EPI_SAMPLES` points at the
`Projects` folder of an Epi Info 7 install.
On Ubuntu: `sudo apt install rustc-1.97 cargo-1.97`, then use `cargo-1.97`.

```bash
cargo test
cargo run -p epi-cli -- tables 46 29 17 33
cargo run -p epi-cli -- freq Sample.mdb --form Oswego ILL VANILLA
cargo run -p epi-cli -- tables Sample.mdb --form Oswego VANILLA ILL
cargo run -p epi-cli -- tables Sample.mdb --form Oswego --strata SEX VANILLA ILL
cargo run -p epi-cli -- means Sample.mdb --form Oswego AGE ILL
cargo run -p epi-cli -- means Sample.mdb --form Oswego --hours TIMESUPPER DATEONSET   # incubation
cargo run -p epi-cli -- logistic Sample.mdb --form Oswego ILL VANILLA CHOCOLATE AGE SEX
cargo run -p epi-cli -- regress Sample.mdb --form Oswego AGE ILL
cargo run -p epi-cli -- kmsurvival Sample.mdb --form LEUKEM2 --by TREATMENT SURVTIME CENSORED 0
cargo run -p epi-cli -- graph Sample.mdb --form Oswego --by SEX --interval '2 hours' DATEONSET   # epi curve → DATEONSET.svg
cargo run -p epi-cli -- write Sample.mdb --form Oswego oswego.csv   # convert to CSV
cargo run -p epi-cli -- coxph Sample.mdb --form Addicts Survival_Time_Days Status 1 "(Clinic)" Prison_Record Methadone_dose__mg_day_
cargo run -p epi-cli -- run oswego.pgm   # an Epi Info Analysis program
RUSTC=rustc-1.97 cargo-1.97 run -p statcalc
RUSTC=rustc-1.97 cargo-1.97 run -p statcalc -- --screenshot shot.png   # save the window and quit
RUSTC=rustc-1.97 cargo-1.97 run -p statcalc -- --theme light --screenshot shot.png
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
- **Stratified tables.** MH estimates, limits (z = 1.96 at 95%, as Epi Info)
  and chi-square match CDC to 1e-12 on 231 sets of strata. The corrected MH
  chi-square follows R when |Σ(a − E[a])| < 0.5 (no correction); CDC still
  subtracts 0.5 there, which makes the "corrected" value larger than the
  uncorrected one. The exact adjusted odds ratio and limits are solved to full
  precision in log space (CDC: root-finder to 1e-5 on raw products; R's
  `mantelhaen.test(exact = TRUE)` drifts up to 0.3% on large limits).
- **Fisher's exact test for M x N tables is wrong in Epi Info for some
  tables.** CDC's C# translation of the FEXACT algorithm gave a different
  p-value from R's `fisher.test` (the same algorithm in its original form) on
  22 of 161 test tables, by up to 0.045 and in both directions (e.g.
  [[5,2,1],[1,4,6],[2,2,3]]: CDC 0.17403, R and Rust 0.17696, also confirmed
  by enumerating every table). Rust matches R on all 143 tables R computed.
  For large sparse tables (10 of 153 here, 4 x 4 and 5 x 5) the exact test
  stops after a few seconds and about 200 MB, where Epi Info says "Could not
  compute Fisher's Exact"; Rust then gives a simulated p-value instead (10,000
  random tables, as R's `simulate.p.value = TRUE`), labelled as simulated,
  which agrees with R's exact value within Monte Carlo error.
- **Value labels.** Epi Info's Analysis prints the stored codes of
  comment-legal and option fields ("1", "2"). Rust reads the labels from the
  project's code tables and option lists and shows "Male", "Female" (still in
  code order); `--codes` gives Epi Info's output.
- **Stratified TABLES.** Records missing the stratifying variable are left
  out (CDC makes them a stratum called "NULL"), and every stratum keeps the
  same rows and columns. Breslow–Day is reported with Tarone's correction
  (as Epi Info) and without it (as epiR); CDC's "bdOR"/"bdRR" are Woolf's tests.
- **MEANS.** Percentiles follow Epi Info's rule (= R's `quantile(type = 2)`).
- **LOGISTIC.** Matches R `glm(binomial)` to 1e-7 on 150 random datasets and on Oswego. Wald limits use the exact normal quantile (CDC's `ZFROMP` approximates it). A record missing a `(VAR)` term is left out; Epi Info silently counts it in the reference group.
- **LOGISTIC MATCHVAR.** Uses the exact conditional likelihood, matching R `survival::clogit(method = "exact")` to 1e-7 on 120 matched datasets (1:1, 1:M and M:N). Epi Info's `Conditional` divides by the sum over single records, which is right only with one case per matched set; with several cases per set its estimates are wrong. Sets with only cases or only controls are dropped (they carry no information).
- **KMSURVIVAL.** Tables, Greenwood SEs, log limits and medians match R `survfit`, the log-rank `survdiff`, to 1e-10 on 120 datasets with ties; the Wilcoxon is Epi Info's Gehan–Breslow (weights = number at risk), checked against a written-out R version. On CDC's LEUKEM2 sample (Gehan's 6-MP trial): log-rank 16.79, Wilcoxon 13.46, medians 23 and 8 weeks. Rows follow R's layout (one per distinct time) with added standard errors, limits and medians; a time of 0 is accepted (Epi Info refuses times ≤ 0).
- **GRAPH.** Oswego, onset of illness in 2-hour intervals by sex (`docs/oswego-epicurve.svg`):

  ![Oswego epidemic curve](docs/oswego-epicurve.svg)

  Charts are SVG drawn by `epi-graph` (no dependencies): bars ≤ the interval with 2px gaps, rounded data ends, hairline grid, a legend only for two or more series, a tooltip on every bar; the categorical palette passes colour-blind separation checks in both themes. Pie is a ring with the total in the middle and a legend giving counts and shares; Area stacks its series; Scatter makes large sets smaller and translucent so overlaps show.
- **COXPH.** Breslow's method for ties, as Epi Info; matches R `coxph(ties = "breslow")` to 1e-7 on 120 datasets (a third stratified) and on CDC's Addicts sample. R's default is Efron, so R users comparing must set `ties = "breslow"`. STRATAVAR fits a stratified model; Epi Info parses the option but its stratification was never finished.
- **Complex samples.** Taylor-series linearization, PSUs within strata drawn with replacement, a stratum with one PSU adding nothing; matches R `survey` (`svydesign(ids=~psu, strata=~stratum, weights=~w)`, `survey.lonely.psu = "certainty"`) to 1e-9 on 119 samples and on CDC's Smoke and Epi10 samples. Limits use t with df = PSUs − strata as Epi Info (R's `confint` uses the normal unless told `df`). The design effect is Epi Info's: variance ÷ [p(1 − p)/(n − 1)]. Percent limits are symmetric and may go below 0 for rare categories, as Epi Info and R.
- **Weights.** WEIGHTVAR (without PSUVAR) means frequency weights everywhere. LOGISTIC matches R `glm(weights=)`, COXPH `coxph(weights=, ties="breslow")` (model-based variance: R switches to robust SEs for fractional weights unless you read `naive.var`), REGRESS `lm` on the repeated records — note R's `lm(weights=)` treats weights as precision and uses n − k residual df, not Σw − k. MEANS and FREQ need whole-number weights; survey sampling weights belong with PSUVAR. Epi Info's MEANS mixes weighted and unweighted counts in its degrees of freedom; here it is consistently the repeated records.
- **REGRESS.** Matches R `lm` to 1e-8 on 150 datasets and Oswego. Solved by QR instead of CDC's normal equations (more accurate when terms are nearly collinear); limits use the t quantile with residual df. The ANOVA table also gives the F-test's p-value.
  The Welch t-test uses the exact t-distribution at the fractional
  Satterthwaite df (CDC interpolates between whole-number df). Bartlett's
  test is infinite (p = 0) when some but not all groups have no spread, as R;
  CDC's code silently resets its sums in that case.
- **Command language.** ASSIGN to a variable that was not DEFINEd creates it
  (typed from its values); Epi Info stops with an error. Commands not yet
  supported are skipped with a note instead of stopping the program.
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

Apache-2.0, as Epi Info 7 ([LICENSE](LICENSE)). [NOTICE](NOTICE) says where the
work comes from and that it is independent of CDC. The fonts are under the SIL
Open Font License (`crates/epi-ui/assets/fonts`); the outside Rust libraries'
licences go into each download as `THIRD-PARTY-LICENSES.txt`
(`packaging/third_party.py`).
