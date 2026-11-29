//! "Tables (2 x 2)": type the four cells, results update as you type.
//!
//! Single stratum for now; Epi Info's 2 x 2 x N strata come with the
//! stratified (Mantel-Haenszel) port.

use eframe::egui::{self, Align, Layout, RichText};
use epi_stats::table2x2::Estimate;
use epi_stats::{TwoByTwo, TwoByTwoResults};

pub struct TwoByTwoPanel {
    /// Cells as typed: a, b, c, d.
    cells: [String; 4],
    confidence: f64,
}

impl Default for TwoByTwoPanel {
    fn default() -> Self {
        Self { cells: ["".into(), "".into(), "".into(), "".into()], confidence: 0.95 }
    }
}

impl TwoByTwoPanel {
    /// The table Epi Info's own examples use.
    pub fn fill_example(&mut self) {
        self.cells = ["46".into(), "29".into(), "17".into(), "33".into()];
    }

    fn parsed(&self) -> Result<[f64; 4], String> {
        let mut out = [0.0; 4];
        for (i, s) in self.cells.iter().enumerate() {
            let s = s.trim();
            if s.is_empty() {
                return Err(String::new());
            }
            match s.parse::<u64>() {
                Ok(v) => out[i] = v as f64,
                Err(_) => return Err(format!("\"{s}\" is not a whole number of people.")),
            }
        }
        Ok(out)
    }

    pub fn ui(&mut self, ui: &mut egui::Ui) {
        ui.add_space(8.0);
        ui.heading("Tables (2 x 2)");
        ui.label("Counts of people by exposure and outcome. Results update as you type.");
        ui.add_space(12.0);

        ui.horizontal(|ui| {
            ui.label("Confidence level:");
            for c in [0.90, 0.95, 0.99] {
                ui.radio_value(&mut self.confidence, c, format!("{:.0}%", c * 100.0));
            }
            ui.add_space(24.0);
            if ui.button("Example").on_hover_text("Fill in 46, 29, 17, 33").clicked() {
                self.fill_example();
            }
            if ui.button("Clear").clicked() {
                self.cells = Default::default();
            }
        });
        ui.add_space(12.0);

        let parsed = self.parsed();
        self.input_grid(ui, parsed.as_ref().ok());

        ui.add_space(16.0);
        match parsed {
            Err(msg) if msg.is_empty() => {
                ui.label(RichText::new("Enter all four cells to see results.").weak());
            }
            Err(msg) => {
                ui.colored_label(ui.visuals().error_fg_color, msg);
            }
            Ok([a, b, c, d]) => {
                let r = TwoByTwo::new(a, b, c, d).analyze(self.confidence);
                results(ui, &r);
            }
        }
    }

    fn input_grid(&mut self, ui: &mut egui::Ui, cells: Option<&[f64; 4]>) {
        let cell_w = 90.0;
        egui::Grid::new("cells").spacing([12.0, 8.0]).show(ui, |ui| {
            ui.label("");
            ui.label(RichText::new("Outcome +").strong());
            ui.label(RichText::new("Outcome −").strong());
            ui.label(RichText::new("Total").strong());
            ui.end_row();

            for (row, name) in [(0, "Exposed +"), (1, "Exposed −")] {
                ui.label(RichText::new(name).strong());
                for col in 0..2 {
                    let i = row * 2 + col;
                    ui.add(
                        egui::TextEdit::singleline(&mut self.cells[i])
                            .desired_width(cell_w)
                            .align(egui::Align2::RIGHT_CENTER)
                            .hint_text(["a", "b", "c", "d"][i]),
                    );
                }
                ui.label(total(cells.map(|c| c[row * 2] + c[row * 2 + 1])));
                ui.end_row();
            }

            ui.label(RichText::new("Total").strong());
            ui.label(total(cells.map(|c| c[0] + c[2])));
            ui.label(total(cells.map(|c| c[1] + c[3])));
            ui.label(total(cells.map(|c| c.iter().sum())));
            ui.end_row();
        });
    }
}

fn total(v: Option<f64>) -> String {
    v.map(|x| format!("{x:.0}")).unwrap_or_default()
}

fn results(ui: &mut egui::Ui, r: &TwoByTwoResults) {
    let pct = (r.confidence * 100.0).round();

    ui.label(RichText::new("Measures of association").heading().size(16.0));
    ui.add_space(4.0);
    egui::Grid::new("estimates").striped(true).spacing([24.0, 6.0]).min_col_width(80.0).show(ui, |ui| {
        ui.label("");
        right(ui, RichText::new("Estimate").strong());
        right(ui, RichText::new(format!("Lower {pct}%")).strong());
        right(ui, RichText::new(format!("Upper {pct}%")).strong());
        ui.label("");
        ui.end_row();

        estimate_row(ui, "Odds ratio (cross product)", &r.odds_ratio, "Taylor series");
        if let Some(e) = r.exact {
            estimate_row(
                ui,
                "Odds ratio (MLE)",
                &Estimate { value: Some(e.cmle), lower: Some(e.midp_lower), upper: Some(e.midp_upper) },
                "Mid-p exact",
            );
            estimate_row(
                ui,
                "",
                &Estimate { value: None, lower: Some(e.fisher_lower), upper: Some(e.fisher_upper) },
                "Fisher exact",
            );
        }
        estimate_row(ui, "Risk ratio (RR)", &r.risk_ratio, "Taylor series");
        estimate_row(ui, "Risk difference (RD %)", &r.risk_difference, "Taylor series");
    });

    ui.add_space(16.0);
    ui.label(RichText::new("Statistical tests").heading().size(16.0));
    ui.add_space(4.0);
    egui::Grid::new("tests").striped(true).spacing([24.0, 6.0]).min_col_width(80.0).show(ui, |ui| {
        ui.label("");
        right(ui, RichText::new("Chi-square").strong());
        right(ui, RichText::new("1-tailed p").strong());
        right(ui, RichText::new("2-tailed p").strong());
        ui.end_row();

        for (name, x) in [
            ("Chi-square, uncorrected", r.chi_uncorrected),
            ("Chi-square, Mantel-Haenszel", r.chi_mantel_haenszel),
            ("Chi-square, corrected (Yates)", r.chi_yates),
        ] {
            ui.label(name);
            right(ui, num(x.value));
            ui.label("");
            right(ui, p(x.p));
            ui.end_row();
        }
        if let Some(e) = r.exact {
            ui.label("Mid-p exact");
            ui.label("");
            right(ui, p(e.midp_one_tailed()));
            ui.label("");
            ui.end_row();
            ui.label("Fisher exact");
            ui.label("");
            right(ui, p(e.fisher_p_one_tailed()));
            right(ui, p(e.fisher_p_two_tailed));
            ui.end_row();
        }
    });

    ui.add_space(12.0);
    if r.exact.is_none() {
        ui.label(RichText::new("Exact tests are not computed: a row or column is empty.").weak());
    }
    if r.lowest_expected < 5.0 {
        ui.colored_label(
            ui.visuals().warn_fg_color,
            format!(
                "An expected cell count is {:.2} (below 5). Use the exact results.",
                r.lowest_expected
            ),
        );
    }
}

fn estimate_row(ui: &mut egui::Ui, name: &str, e: &Estimate, method: &str) {
    let f = |v: Option<f64>| v.map(num).unwrap_or_else(|| "Undefined".into());
    ui.label(name);
    right(ui, if name.is_empty() { String::new() } else { f(e.value) });
    right(ui, f(e.lower));
    right(ui, f(e.upper));
    ui.label(RichText::new(method).weak());
    ui.end_row();
}

fn right(ui: &mut egui::Ui, text: impl Into<egui::WidgetText>) {
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        ui.label(text);
    });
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
        "Undefined".into()
    } else if v < 1e-4 {
        format!("{v:.2e}")
    } else {
        format!("{v:.4}")
    }
}
