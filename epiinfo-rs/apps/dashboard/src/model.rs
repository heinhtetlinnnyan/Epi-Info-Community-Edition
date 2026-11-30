//! A dashboard: one data source, an optional filter, and cards. Each card
//! is one Analysis command, so a dashboard is saved as an Analysis
//! program (READ, SELECT, then one command per card) that the Analysis
//! window can also run, and every number matches Analysis.

use epi_analysis::program::{parse, Session, Stmt};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Frequency,
    Table,
    Means,
    Chart,
    List,
    Map,
}

impl Kind {
    pub const ALL: [Kind; 6] = [Kind::Frequency, Kind::Table, Kind::Means, Kind::Chart, Kind::Map, Kind::List];

    pub fn label(self) -> &'static str {
        match self {
            Kind::Frequency => "Frequency",
            Kind::Table => "Table (2×2 / M×N)",
            Kind::Means => "Means",
            Kind::Chart => "Chart",
            Kind::List => "Line list",
            Kind::Map => "Map",
        }
    }
}

/// Map card types.
pub const MAPS: [&str; 2] = ["Shaded areas", "Points"];
/// How shaded areas sum up the records.
pub const AGGS: [&str; 5] = ["COUNT", "SUM", "AVG", "MIN", "MAX"];

/// Chart types offered (GRAPHTYPE values).
pub const CHARTS: [&str; 5] = ["Epi Curve", "Column", "Bar", "Pie", "Line"];

/// One card.
#[derive(Debug, Clone, PartialEq)]
pub struct Card {
    pub kind: Kind,
    /// The variable (Frequency, Means, Chart), exposure (Table), or the
    /// variables, space-separated (List).
    pub a: String,
    /// Outcome (Table), group (Means), split by (Chart); may be empty.
    pub b: String,
    /// Chart type.
    pub chart: String,
    /// Epi curve interval, e.g. "1 day".
    pub interval: String,
    /// Map: the boundary file; the areas' key attribute (shaded) or the
    /// group variable (points); COUNT/SUM/AVG/MIN/MAX.
    pub file: String,
    pub c: String,
    pub agg: String,
    /// Map: OpenStreetMap under it.
    pub background: bool,
}

impl Card {
    pub fn new(kind: Kind) -> Card {
        let chart = match kind {
            Kind::Chart => "Column",
            Kind::Map => "Shaded areas",
            _ => "",
        };
        Card { kind, a: String::new(), b: String::new(), chart: chart.into(), interval: String::new(), file: String::new(), c: String::new(), agg: if kind == Kind::Map { "COUNT".into() } else { String::new() }, background: kind == Kind::Map }
    }

    /// The card's heading.
    pub fn title(&self) -> String {
        let (a, b) = (self.a.trim(), self.b.trim());
        match self.kind {
            Kind::Frequency => format!("Frequency of {a}"),
            Kind::Table => format!("{a} by {b}"),
            Kind::Means if b.is_empty() => format!("Mean {a}"),
            Kind::Means => format!("Mean {a} by {b}"),
            Kind::Chart if b.is_empty() => format!("{} of {a}", self.chart),
            Kind::Chart => format!("{} of {a} by {b}", self.chart),
            Kind::List => "Line list".into(),
            Kind::Map if self.chart == "Points" && c_empty(&self.c) => "Map of records".into(),
            Kind::Map if self.chart == "Points" => format!("Map of records by {}", self.c.trim()),
            Kind::Map if self.agg == "COUNT" => format!("Records by {b}"),
            Kind::Map => format!("{} of {a} by {b}", self.agg),
        }
    }

    /// What is missing before the card can run.
    pub fn problem(&self) -> Option<&'static str> {
        if self.kind == Kind::Map {
            let points = self.chart == "Points";
            return match (self.a.trim().is_empty(), self.b.trim().is_empty(), self.file.trim().is_empty(), self.c.trim().is_empty()) {
                (true, _, _, _) if points => Some("choose the latitude"),
                (_, true, _, _) if points => Some("choose the longitude"),
                _ if points => None,
                (true, _, _, _) => Some("choose the variable to count or sum"),
                (_, true, _, _) => Some("choose the variable naming each area"),
                (_, _, true, _) => Some("choose the map file (.kml, .geojson, .shp)"),
                (_, _, _, true) => Some("choose the map's matching attribute"),
                _ => None,
            };
        }
        match (self.kind, self.a.trim().is_empty(), self.b.trim().is_empty()) {
            (_, true, _) => Some("choose a variable"),
            (Kind::Table, _, true) => Some("choose the outcome"),
            _ => None,
        }
    }

    /// The Analysis command.
    pub fn command(&self) -> String {
        let (a, b) = (self.a.trim(), self.b.trim());
        match self.kind {
            Kind::Frequency => format!("FREQ {a}"),
            Kind::Table => format!("TABLES {a} {b}"),
            Kind::Means if b.is_empty() => format!("MEANS {a}"),
            Kind::Means => format!("MEANS {a} {b}"),
            Kind::List => format!("LIST {a}"),
            Kind::Map => {
                let (file, c) = (self.file.trim(), self.c.trim());
                if self.chart == "Points" {
                    let mut m = format!("MAP POINTS {a} {b}");
                    if !c.is_empty() {
                        m.push_str(&format!(" * {c}"));
                    }
                    if !file.is_empty() {
                        m.push_str(&format!(" :: {{{file}}}"));
                    }
                    if self.background {
                        m.push_str(" BACKGROUND=STREETS");
                    }
                    m
                } else {
                    let c = if c.chars().all(|ch| ch.is_alphanumeric() || ch == '_') { c.to_string() } else { format!("\"{c}\"") };
                    format!("MAP {}({a}) {b} :: {{{file}}} : {c}{}", self.agg, if self.background { " BACKGROUND=STREETS" } else { "" })
                }
            }
            Kind::Chart => {
                let mut c = if b.is_empty() { format!("GRAPH {a}") } else { format!("GRAPH {a} * {b}") };
                c.push_str(&format!(" GRAPHTYPE=\"{}\"", self.chart));
                if self.chart == "Epi Curve" && !self.interval.trim().is_empty() {
                    c.push_str(&format!(" INTERVAL=\"{}\"", self.interval.trim()));
                }
                c
            }
        }
    }

    /// A card from a command of a saved dashboard (None: not a card).
    fn from_stmt(s: &Stmt) -> Option<Card> {
        Some(match s {
            Stmt::Freq { vars, .. } => Card { a: vars.join(" "), ..Card::new(Kind::Frequency) },
            Stmt::Tables { exposure, outcome, .. } => Card { a: exposure.clone(), b: outcome.clone(), ..Card::new(Kind::Table) },
            Stmt::Means { var, by, .. } => Card { a: var.clone(), b: by.clone().unwrap_or_default(), ..Card::new(Kind::Means) },
            Stmt::List { vars } => Card { a: vars.join(" "), ..Card::new(Kind::List) },
            Stmt::MapAreas { agg, var, key, shapes, feature_key, background, .. } => Card { a: var.clone(), b: key.clone(), file: shapes.clone(), c: feature_key.clone(), agg: agg.clone(), background: *background, ..Card::new(Kind::Map) },
            Stmt::MapPoints { lat, lon, group, shapes, background, .. } => Card { a: lat.clone(), b: lon.clone(), c: group.clone().unwrap_or_default(), file: shapes.clone().unwrap_or_default(), chart: "Points".into(), background: *background, ..Card::new(Kind::Map) },
            Stmt::Graph(g) => Card { a: g.var.clone(), b: g.by.clone().unwrap_or_default(), chart: g.kind.clone(), interval: g.interval.clone().unwrap_or_default(), ..Card::new(Kind::Chart) },
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Dashboard {
    /// The data file, as typed.
    pub source: String,
    /// Form, table or sheet.
    pub form: String,
    /// A SELECT condition, e.g. AGE > 15 AND ILL = (+).
    pub filter: String,
    pub cards: Vec<Card>,
}

/// What one card shows after a run.
#[derive(Debug, Clone, Default)]
pub struct CardOut {
    pub text: String,
    pub graphs: Vec<epi_graph::Chart>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Results {
    /// Records read, and those the filter keeps.
    pub total: usize,
    pub shown: usize,
    pub cards: Vec<CardOut>,
    /// The data's variables, for the card pickers.
    pub vars: Vec<String>,
}

impl Dashboard {
    fn read_line(&self) -> String {
        let f = self.form.trim();
        let plain = f.chars().all(|c| c.is_alphanumeric() || c == '_') && !f.starts_with(|c: char| c.is_ascii_digit());
        match (f.is_empty(), plain) {
            (true, _) => format!("READ {{{}}}", self.source.trim()),
            (false, true) => format!("READ {{{}}}:{f}", self.source.trim()),
            (false, false) => format!("READ {{{}}}:[{f}]", self.source.trim()),
        }
    }

    /// The dashboard as an Analysis program.
    pub fn to_program(&self) -> String {
        let mut p = String::from("* Epi Info dashboard: open in Dashboard, or run in Analysis\n");
        p.push_str(&self.read_line());
        p.push('\n');
        if !self.filter.trim().is_empty() {
            p.push_str(&format!("SELECT {}\n", self.filter.trim()));
        }
        for c in &self.cards {
            p.push_str(&c.command());
            p.push('\n');
        }
        p
    }

    /// Read a saved dashboard (or any program with READ and card commands).
    pub fn from_program(src: &str) -> Result<Dashboard, String> {
        let prog = parse(src).map_err(|e| e.to_string())?;
        let lines: Vec<&str> = src.lines().collect();
        let mut d = Dashboard::default();
        for s in &prog {
            match &s.stmt {
                Stmt::Read { path, what, .. } => {
                    d.source = path.clone();
                    d.form = what.clone().unwrap_or_default();
                }
                Stmt::Select(Some(_)) => {
                    let line = lines.get(s.line - 1).copied().unwrap_or("");
                    let t = line.trim();
                    d.filter = t.get(6..).unwrap_or("").trim().to_string();
                }
                st => {
                    if let Some(c) = Card::from_stmt(st) {
                        d.cards.push(c);
                    }
                }
            }
        }
        if d.source.is_empty() {
            return Err("this file has no READ, so it is not a dashboard".into());
        }
        Ok(d)
    }

    /// Read the data, apply the filter and run every card.
    pub fn run(&self, base: &Path) -> Result<Results, String> {
        let mut s = Session::new(base.to_path_buf());
        let read = parse(&self.read_line()).map_err(|e| e.to_string())?;
        s.run(&read).map_err(|e| e.message)?;
        let total = s.data.as_ref().map_or(0, |d| d.rows());
        let vars: Vec<String> = s.data.as_ref().map(|d| d.names().iter().map(|n| n.to_string()).collect()).unwrap_or_default();
        if !self.filter.trim().is_empty() {
            let sel = parse(&format!("SELECT {}", self.filter.trim())).map_err(|e| format!("Filter: {}", e.message))?;
            s.run(&sel).map_err(|e| format!("Filter: {}", e.message))?;
        }
        let shown = s.selected.as_ref().map_or(total, |v| v.iter().filter(|x| **x).count());
        let mut cards = Vec::new();
        for c in &self.cards {
            if let Some(p) = c.problem() {
                cards.push(CardOut { error: Some(format!("To show this card: {p}")), ..Default::default() });
                continue;
            }
            let (before, graphs_before) = (s.output.len(), s.graphs.len());
            let result = parse(&c.command()).map_err(|e| e.message).and_then(|p| s.run(&p).map_err(|e| e.message));
            let text: String = s.output[before..].lines().filter(|l| !l.trim().starts_with("[graph ")).map(|l| format!("{l}\n")).collect();
            cards.push(CardOut { text: text.trim_matches('\n').to_string(), graphs: s.graphs[graphs_before..].to_vec(), error: result.err() });
        }
        Ok(Results { total, shown, cards, vars })
    }
}

fn c_empty(s: &str) -> bool {
    s.trim().is_empty()
}

/// A dashboard file's folder, for relative READ paths.
pub fn base_of(file: &str) -> PathBuf {
    let p = epi_data::resolve(&std::env::current_dir().unwrap_or_default(), file.trim());
    p.parent().map(Path::to_path_buf).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tests_dir() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../crates/epi-analysis/tests")
    }

    fn sample() -> Dashboard {
        let mut chart = Card::new(Kind::Chart);
        (chart.a, chart.chart) = ("ONSET".into(), "Epi Curve".into());
        Dashboard {
            source: "cases.csv".into(),
            form: String::new(),
            filter: "AGE > 10".into(),
            cards: vec![
                Card { a: "ILL".into(), ..Card::new(Kind::Frequency) },
                Card { a: "VILLAGE".into(), b: "ILL".into(), ..Card::new(Kind::Table) },
                Card { a: "AGE".into(), b: "ILL".into(), ..Card::new(Kind::Means) },
                chart,
                Card { a: "NAME AGE".into(), ..Card::new(Kind::List) },
                Card::new(Kind::Frequency), // not filled in yet
            ],
        }
    }

    #[test]
    fn runs_every_card_on_the_filtered_records() {
        let r = sample().run(&tests_dir()).unwrap();
        assert_eq!((r.total, r.shown), (4, 3)); // Ko Aung (8) filtered out
        assert_eq!(r.cards.len(), 6);
        assert!(r.cards[0].text.contains("Yes") && r.cards[0].error.is_none(), "{:?}", r.cards[0]);
        assert!(r.cards[1].text.contains("Loikaw"));
        assert!(r.cards[2].text.contains("AGE") || r.cards[2].text.contains("Mean"), "{}", r.cards[2].text);
        assert_eq!(r.cards[3].graphs.len(), 1);
        assert!(!r.cards[3].text.contains("[graph"));
        assert!(r.cards[4].text.contains("Daw Mya") && !r.cards[4].text.contains("Ko Aung"));
        assert!(r.cards[5].error.as_deref().unwrap().contains("choose a variable"));
    }

    #[test]
    fn a_bad_card_or_filter_is_explained() {
        let mut d = sample();
        d.cards[0].a = "NOPE".into();
        let r = d.run(&tests_dir()).unwrap();
        assert!(r.cards[0].error.as_deref().unwrap().contains("NOPE"));
        assert!(r.cards[1].error.is_none()); // the others still show
        d.filter = "AGE >".into();
        assert!(d.run(&tests_dir()).unwrap_err().starts_with("Filter"));
        d.source = "nowhere.csv".into();
        assert!(d.run(&tests_dir()).is_err());
    }

    #[test]
    fn saved_as_an_analysis_program_and_read_back() {
        let mut d = sample();
        d.cards.pop();
        let p = d.to_program();
        assert!(p.contains("READ {cases.csv}\nSELECT AGE > 10\nFREQ ILL\nTABLES VILLAGE ILL\nMEANS AGE ILL\nGRAPH ONSET GRAPHTYPE=\"Epi Curve\"\nLIST NAME AGE\n"), "{p}");
        let back = Dashboard::from_program(&p).unwrap();
        assert_eq!(back, d);
        // Analysis runs it as it is
        let mut s = Session::new(tests_dir());
        s.run(&parse(&p).unwrap()).unwrap();
        assert!(Dashboard::from_program("FREQ ILL\n").is_err());
    }
}

#[cfg(test)]
mod map_tests {
    use super::*;

    #[test]
    fn sheet_names_with_spaces() {
        let d = Dashboard { source: "a.xls".into(), form: "Pct Uninsured by County".into(), ..Default::default() };
        let p = d.to_program();
        assert!(p.contains("READ {a.xls}:[Pct Uninsured by County]"), "{p}");
        assert_eq!(Dashboard::from_program(&p).unwrap().form, "Pct Uninsured by County");
        let q = parse("READ {a.xls}:\"Pct Uninsured\"\n").unwrap();
        assert!(matches!(&q[0].stmt, Stmt::Read { what: Some(w), .. } if w == "Pct Uninsured"));
    }

    #[test]
    fn map_cards_round_trip_and_run() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../crates/epi-analysis/tests");
        let mut areas = Card::new(Kind::Map);
        (areas.a, areas.b, areas.file, areas.c, areas.background) = ("ID".into(), "VILLAGE".into(), "villages.geojson".into(), "name".into(), false);
        let mut pts = Card::new(Kind::Map);
        (pts.chart, pts.a, pts.b, pts.c) = ("Points".into(), "LAT".into(), "LON".into(), "ILL".into());
        assert!(pts.background); // new map cards show the street map
        assert!(pts.command().ends_with(" BACKGROUND=STREETS"));
        pts.background = false; // tests stay offline
        let d = Dashboard { source: "cases_gps.csv".into(), form: String::new(), filter: String::new(), cards: vec![areas.clone(), pts.clone()] };
        let p = d.to_program();
        assert!(p.contains("MAP COUNT(ID) VILLAGE :: {villages.geojson} : name\nMAP POINTS LAT LON * ILL\n"), "{p}");
        assert_eq!(Dashboard::from_program(&p).unwrap(), d);
        let r = d.run(&dir).unwrap();
        assert!(r.cards.iter().all(|c| c.error.is_none() && c.graphs.len() == 1), "{:?}", r.cards.iter().map(|c| &c.error).collect::<Vec<_>>());
        let mut half = Card::new(Kind::Map);
        half.a = "ID".into();
        assert_eq!(half.problem(), Some("choose the variable naming each area"));
    }
}
