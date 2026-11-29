//! Epi Info Analysis, rebuilt in Rust with egui.
//!
//! The window of Epi Info's "Classic Analysis": a command list on the left
//! (click to insert a template), the program editor below, and the output
//! above it — results as Epi Info lays them out, graphs drawn in place.
//! The current dataset's variables are listed under the commands; clicking
//! one inserts its name at the cursor.
//!
//! Programs run with the same interpreter as `epi run`
//! (`epi_analysis::program`). Run with Ctrl+Enter.
//!
//!   epi-analysis [program.pgm] [--run] [--theme light|dark] [--screenshot out.png]
//!                [--dialog COMMAND]   (open a command's dialog at start, e.g. LOGISTIC)

use eframe::egui;

mod dialogs;
use dialogs::{Dialog, Vars};
use epi_analysis::program::{parse, Session};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// Command templates, grouped as in Epi Info's command tree. CAPITALS are
/// for the user to replace.
const COMMANDS: &[(&str, &[(&str, &str)])] = &[
    (
        "Data",
        &[
            ("READ", "READ {data.csv}"),
            ("LIST", "LIST *"),
            ("SELECT", "SELECT AGE > 18"),
            ("SORT", "SORT VARIABLE"),
            ("DEFINE", "DEFINE NEWVAR NUMERIC"),
            ("ASSIGN", "ASSIGN NEWVAR = VARIABLE * 2"),
            ("RECODE", "RECODE AGE TO AGEGROUP\n  LOVALUE - 14 = \"Child\"\n  15 - HIVALUE = \"Adult\"\nEND"),
            ("IF", "IF AGE >= 15 THEN\n  ASSIGN ADULT = (+)\nELSE\n  ASSIGN ADULT = (-)\nEND"),
            ("TYPEOUT", "TYPEOUT \"Note\""),
        ],
    ),
    (
        "Statistics",
        &[
            ("FREQ", "FREQ VARIABLE"),
            ("TABLES", "TABLES EXPOSURE OUTCOME"),
            ("MEANS", "MEANS VARIABLE GROUP"),
        ],
    ),
    (
        "Advanced statistics",
        &[
            ("LOGISTIC", "LOGISTIC OUTCOME = EXPOSURE AGE"),
            ("LOGISTIC (matched)", "LOGISTIC CASE = EXPOSURE MATCHVAR=SETID"),
            ("REGRESS", "REGRESS OUTCOME = PREDICTOR"),
            ("KMSURVIVAL", "KMSURVIVAL TIME = GROUP * STATUS (1)"),
            ("COXPH", "COXPH TIME = TERM * STATUS (1)"),
        ],
    ),
    (
        "Graphs",
        &[
            ("Epi curve", "GRAPH ONSET GRAPHTYPE=\"Epi Curve\" INTERVAL=\"1 Days\""),
            ("Column", "GRAPH VARIABLE * GROUP GRAPHTYPE=\"Column\""),
            ("Bar", "GRAPH VARIABLE GRAPHTYPE=\"Bar\""),
            ("Line", "GRAPH VARIABLE GRAPHTYPE=\"Line\""),
            ("Pie", "GRAPH VARIABLE GRAPHTYPE=\"Pie\""),
            ("Scatter", "GRAPH X Y GRAPHTYPE=\"Scatter\""),
        ],
    ),
];

/// A piece of output: text, an error, or graph `n` of the last run.
enum Block {
    Text(String),
    Error(String),
    Graph(usize),
}

struct App {
    program: String,
    /// The program file (open / save), as typed.
    path: String,
    output: Vec<Block>,
    graphs: Vec<epi_graph::Chart>,
    /// Increases with every run, so graph images are never served stale.
    run_id: u64,
    /// "Oswego: 75 records, 22 variables" and the variables, after a run.
    dataset: Option<(String, Vec<(String, &'static str)>)>,
    status: String,
    /// The open command dialog, if any.
    dialog: Option<Dialog>,
    /// What the dialogs offer: the dataset's variables and values.
    vars: Vars,
    shot: Option<Screenshot>,
}

struct Screenshot {
    path: PathBuf,
    frames: u32,
    requested: bool,
    done: Arc<AtomicBool>,
}

/// The editor's id, stable across frames (to read its cursor).
fn editor_id() -> egui::Id {
    egui::Id::unique("program-editor")
}

impl App {
    fn new(file: Option<PathBuf>, run: bool, shot: Option<PathBuf>) -> App {
        let mut app = App {
            program: String::new(),
            path: String::new(),
            output: Vec::new(),
            graphs: Vec::new(),
            run_id: 0,
            dataset: None,
            status: "Write a program below, or pick a command on the left. Ctrl+Enter runs it.".into(),
            dialog: None,
            vars: Vars::default(),
            shot: shot.map(|path| Screenshot { path, frames: 0, requested: false, done: Arc::new(AtomicBool::new(false)) }),
        };
        if let Some(f) = file {
            app.path = f.display().to_string();
            app.open();
        }
        if run {
            app.run();
        }
        app
    }

    fn base_dir(&self) -> PathBuf {
        let p = PathBuf::from(self.path.trim());
        match p.parent() {
            Some(d) if !self.path.trim().is_empty() && !d.as_os_str().is_empty() => d.to_path_buf(),
            _ => std::env::current_dir().unwrap_or_default(),
        }
    }

    fn open(&mut self) {
        match std::fs::read_to_string(self.path.trim()) {
            Ok(s) => {
                self.program = s;
                self.status = format!("Opened {}", self.path.trim());
            }
            Err(e) => self.status = format!("Could not open {}: {e}", self.path.trim()),
        }
    }

    fn save(&mut self) {
        if self.path.trim().is_empty() {
            self.status = "Type a file name (e.g. outbreak.pgm) in the box first.".into();
            return;
        }
        match std::fs::write(self.path.trim(), &self.program) {
            Ok(()) => self.status = format!("Saved {}", self.path.trim()),
            Err(e) => self.status = format!("Could not save {}: {e}", self.path.trim()),
        }
    }

    /// Run the whole program in a fresh session.
    fn run(&mut self) {
        self.output.clear();
        self.graphs.clear();
        self.run_id += 1;
        let program = match parse(&self.program) {
            Ok(p) => p,
            Err(e) => {
                self.output.push(Block::Error(e.to_string()));
                self.status = "The program has an error; nothing was run.".into();
                return;
            }
        };
        let mut session = Session::new(self.base_dir());
        let result = session.run(&program);
        // "[graph n: title]" lines mark where each graph goes
        let mut text = String::new();
        for line in session.output.lines() {
            let n = line.trim().strip_prefix("[graph ").and_then(|r| r.split(':').next()).and_then(|n| n.parse::<usize>().ok());
            match n {
                Some(n) => {
                    if !text.trim().is_empty() {
                        self.output.push(Block::Text(std::mem::take(&mut text)));
                    }
                    text.clear();
                    self.output.push(Block::Graph(n - 1));
                }
                None => {
                    text.push_str(line);
                    text.push('\n');
                }
            }
        }
        if !text.trim().is_empty() {
            self.output.push(Block::Text(text));
        }
        self.graphs = session.graphs;
        if let Some(d) = &session.data {
            self.vars = vars_of(d);
        }
        self.dataset = session.data.as_ref().map(|d| {
            let vars = d.columns.iter().map(|c| (c.name.clone(), kind_name(&c.data))).collect();
            (format!("{} records, {} variables", d.rows(), d.columns.len()), vars)
        });
        match result {
            Ok(()) => self.status = format!("Done. {} graph{}.", self.graphs.len(), if self.graphs.len() == 1 { "" } else { "s" }),
            Err(e) => {
                self.output.push(Block::Error(e.to_string()));
                self.status = "Stopped at an error.".into();
            }
        }
    }

    /// Insert text at the editor's cursor (or at the end), on its own line
    /// for commands.
    fn insert(&mut self, ctx: &egui::Context, text: &str, own_line: bool) {
        let id = editor_id();
        let state = egui::text_edit::TextEditState::load(ctx, id);
        let at = state
            .as_ref()
            .and_then(|s| s.cursor.char_range())
            .map_or(self.program.chars().count(), |r| r.primary.index.0.min(self.program.chars().count()));
        let byte = self.program.char_indices().nth(at).map_or(self.program.len(), |(b, _)| b);
        let mut piece = text.to_string();
        if own_line {
            if byte > 0 && !self.program[..byte].ends_with('\n') {
                piece.insert(0, '\n');
            }
            piece.push('\n');
        }
        self.program.insert_str(byte, &piece);
        if let Some(mut s) = state {
            let new = at + piece.chars().count();
            s.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(new))));
            s.store(ctx, id);
        }
        ctx.memory_mut(|m| m.request_focus(id));
    }

    /// The open command dialog: fields, the command it writes, and Insert /
    /// Insert & Run / Cancel.
    fn dialog_window(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.dialog.take() else { return };
        let (mut keep, mut insert, mut run) = (true, false, false);
        egui::Window::new(d.title())
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, -40.0])
            .show(ctx, |ui| {
                if self.vars.list.is_empty() && !matches!(d, Dialog::Read(_)) {
                    ui.label(egui::RichText::new("No data yet: READ a file and run, or type variable names.").weak());
                    ui.add_space(4.0);
                }
                d.ui(ui, &self.vars);
                ui.add_space(8.0);
                ui.separator();
                let cmd = d.command();
                match &cmd {
                    Ok(c) => {
                        ui.label(egui::RichText::new(c).monospace());
                    }
                    Err(e) => {
                        ui.label(egui::RichText::new(format!("To finish: {e}")).weak());
                    }
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let ok = cmd.is_ok();
                    if ui.add_enabled(ok, egui::Button::new("Insert")).clicked() {
                        insert = true;
                    }
                    if ui.add_enabled(ok, egui::Button::new("Insert & Run")).clicked() {
                        insert = true;
                        run = true;
                    }
                    if ui.button("Cancel").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                        keep = false;
                    }
                });
            });
        if insert {
            if let Ok(c) = d.command() {
                // a READ makes the variables known to the next dialogs at once
                if let Dialog::Read(r) = &d {
                    let what = (!r.part.is_empty()).then_some(r.part.as_str());
                    match epi_data::open(&epi_data::resolve(&self.base_dir(), &r.path), what) {
                        Ok(data) => {
                            self.vars = vars_of(&data);
                            self.status = format!("{}: {} records, {} variables", r.path.trim(), data.rows(), data.columns.len());
                        }
                        Err(e) => self.status = format!("Could not read it: {e}"),
                    }
                }
                self.insert(ctx, &c, true);
                if run {
                    self.run();
                }
            }
            keep = false;
        }
        if keep {
            self.dialog = Some(d);
        }
    }

    fn screenshot_step(&mut self, ctx: &egui::Context) {
        let Some(shot) = &mut self.shot else { return };
        if shot.done.load(Ordering::SeqCst) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        shot.frames += 1;
        // a few frames for the graphs to load
        if shot.frames >= 12 && !shot.requested {
            shot.requested = true;
            let (path, done, ctx2) = (shot.path.clone(), shot.done.clone(), ctx.clone());
            ctx.request_screenshot(move |img| {
                let [w, h] = img.size;
                let bytes: Vec<u8> = img.pixels.iter().flat_map(|c| c.to_array()).collect();
                match image::save_buffer(&path, &bytes, w as u32, h as u32, image::ColorType::Rgba8) {
                    Ok(()) => eprintln!("saved {}", path.display()),
                    Err(e) => eprintln!("could not save {}: {e}", path.display()),
                }
                done.store(true, Ordering::SeqCst);
                ctx2.request_repaint();
            });
        }
        ctx.request_repaint();
    }

    fn graph_image(&self, ui: &egui::Ui, n: usize) -> Option<egui::Image<'static>> {
        let chart = self.graphs.get(n)?;
        let dark = ui.visuals().dark_mode;
        let theme = if dark { epi_graph::Theme::Dark } else { epi_graph::Theme::Light };
        let svg = epi_graph::svg(chart, theme, 900.0, 480.0);
        let uri = format!("bytes://graph-{}-{n}-{}.svg", self.run_id, if dark { "dark" } else { "light" });
        Some(egui::Image::from_bytes(uri, svg.into_bytes()))
    }
}

/// Variables and their first distinct values, for the dialogs.
fn vars_of(d: &epi_data::Dataset) -> Vars {
    Vars {
        list: d.columns.iter().map(|c| (c.name.clone(), kind_name(&c.data))).collect(),
        values: d
            .columns
            .iter()
            .map(|c| {
                let mut v: Vec<String> = Vec::new();
                for i in 0..d.rows() {
                    if let Some(l) = c.label(i) {
                        if !v.contains(&l) {
                            v.push(l);
                            if v.len() >= 30 {
                                break;
                            }
                        }
                    }
                }
                v.sort();
                (c.name.clone(), v)
            })
            .collect(),
    }
}

fn kind_name(d: &epi_data::ColumnData) -> &'static str {
    use epi_data::ColumnData::*;
    match d {
        Number(_) => "number",
        Text(_) => "text",
        YesNo(_) => "yes/no",
        Date(_) => "date",
        DateTime(_) => "date-time",
    }
}

impl eframe::App for App {
    fn persist_egui_memory(&self) -> bool {
        self.shot.is_none()
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.screenshot_step(&ctx);
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Enter)) {
            self.run();
        }

        egui::Panel::left("commands").resizable(true).default_size(240.0).show(ui, |ui| {
            ui.add_space(8.0);
            ui.heading("Analysis");
            ui.label(egui::RichText::new("Epi Info, rebuilt in Rust").weak());
            egui::ScrollArea::vertical().show(ui, |ui| {
                let mut insert = None;
                for (group, cmds) in COMMANDS {
                    ui.add_space(10.0);
                    ui.label(egui::RichText::new(*group).small().strong());
                    ui.separator();
                    for (label, template) in *cmds {
                        if ui.selectable_label(false, *label).on_hover_text(*template).clicked() {
                            match Dialog::for_command(label) {
                                Some(d) => self.dialog = Some(d),
                                None => insert = Some((template.to_string(), true)),
                            }
                        }
                    }
                }
                if let Some((summary, vars)) = &self.dataset {
                    ui.add_space(14.0);
                    ui.label(egui::RichText::new("Variables").small().strong());
                    ui.label(egui::RichText::new(summary).small().weak());
                    ui.separator();
                    for (name, kind) in vars {
                        let r = ui.selectable_label(false, egui::RichText::new(name).monospace()).on_hover_text(format!("{kind} — click to insert"));
                        if r.clicked() {
                            insert = Some((name.clone(), false));
                        }
                    }
                }
                if let Some((t, own_line)) = insert {
                    self.insert(&ctx, &t, own_line);
                }
                ui.add_space(14.0);
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Theme").weak());
                    egui::widgets::global_theme_preference_buttons(ui);
                });
            });
        });

        egui::Panel::bottom("editor").resizable(true).default_size(260.0).show(ui, |ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Program").strong());
                if ui.button("▶ Run").on_hover_text("Run the whole program (Ctrl+Enter)").clicked() {
                    self.run();
                }
                ui.separator();
                ui.add(egui::TextEdit::singleline(&mut self.path).hint_text("program.pgm").desired_width(260.0));
                if ui.button("Open").clicked() {
                    self.open();
                }
                if ui.button("Save").clicked() {
                    self.save();
                }
                if ui.button("New").clicked() {
                    self.program.clear();
                    self.path.clear();
                }
                ui.separator();
                ui.label(egui::RichText::new(&self.status).weak());
            });
            ui.add_space(4.0);
            egui::ScrollArea::vertical().id_salt("editor-scroll").show(ui, |ui| {
                ui.add(
                    egui::TextEdit::multiline(&mut self.program)
                        .id(editor_id())
                        .code_editor()
                        .desired_width(f32::INFINITY)
                        .desired_rows(10)
                        .hint_text("READ {oswego.csv}\nFREQ ILL\nTABLES VANILLA ILL"),
                );
            });
        });

        self.dialog_window(&ctx);

        egui::CentralPanel::default().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.heading("Output");
                if !self.output.is_empty() && ui.small_button("Clear").clicked() {
                    self.output.clear();
                }
            });
            ui.separator();
            egui::ScrollArea::both().auto_shrink(false).stick_to_bottom(true).show(ui, |ui| {
                if self.output.is_empty() {
                    ui.label(egui::RichText::new("Results appear here when the program runs.").weak());
                }
                for b in &self.output {
                    match b {
                        Block::Text(t) => {
                            ui.add(egui::Label::new(egui::RichText::new(t.trim_end_matches('\n')).monospace()).extend());
                        }
                        Block::Error(e) => {
                            ui.colored_label(ui.visuals().error_fg_color, format!("Error: {e}"));
                        }
                        Block::Graph(n) => {
                            if let Some(img) = self.graph_image(ui, *n) {
                                let w = ui.available_width().min(900.0);
                                ui.add(img.fit_to_exact_size(egui::vec2(w, w * 480.0 / 900.0)));
                            }
                        }
                    }
                }
            });
        });
    }
}

fn main() -> eframe::Result {
    let mut args = std::env::args().skip(1);
    let (mut file, mut run, mut shot, mut theme, mut dialog) = (None, false, None, None, None);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--run" => run = true,
            "--dialog" => dialog = args.next(),
            "--screenshot" => shot = args.next().map(PathBuf::from),
            "--theme" => {
                theme = match args.next().as_deref() {
                    Some("light") => Some(egui::ThemePreference::Light),
                    Some("dark") => Some(egui::ThemePreference::Dark),
                    _ => None,
                }
            }
            f => file = Some(PathBuf::from(f)),
        }
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Analysis — Epi Info (Rust)")
            .with_inner_size([1280.0, 860.0])
            .with_min_inner_size([900.0, 600.0]),
        persist_window: shot.is_none(),
        ..Default::default()
    };
    eframe::run_native(
        "EpiInfoAnalysis",
        options,
        Box::new(move |cc| {
            epi_ui::fonts::install(&cc.egui_ctx);
            egui_extras::install_image_loaders(&cc.egui_ctx);
            if let Some(t) = theme {
                cc.egui_ctx.set_theme(t);
            }
            let mut app = App::new(file, run, shot);
            app.dialog = dialog.as_deref().and_then(Dialog::for_command);
            Ok(Box::new(app))
        }),
    )
}
