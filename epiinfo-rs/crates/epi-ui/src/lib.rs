//! What the Epi Info Sieben windows share: fonts, the file window, portable
//! mode, the recent-projects list, launching, settings and crash logs.

pub mod files;
pub mod portable;
pub mod fonts;
pub mod recent;
pub mod launch;
pub mod settings;
pub mod crash;

/// Display the frequency report as a table. Keep the complete report available to copy.
pub fn report(ui: &mut eframe::egui::Ui, text: &str) {
    use eframe::egui;
    let mut lines = text.lines().peekable();
    while let Some(line) = lines.next() {
        if let Some(header) = line.trim().strip_suffix("Frequency   Percent  Cum. Percent") {
            let id = ui.next_auto_id();
            egui::Grid::new(id).striped(true).show(ui, |ui| {
                for h in [header.trim(), "Frequency", "Percent", "Cum. percent"] { ui.strong(h); }
                ui.end_row();
                while let Some(line) = lines.peek() {
                    let mut rest = line.trim_end();
                    let mut numbers = Vec::new();
                    for _ in 0..3 {
                        if let Some((label, value)) = rest.rsplit_once(char::is_whitespace) {
                            numbers.push(value);
                            rest = label.trim_end();
                        }
                    }
                    if numbers.len() != 3 || !numbers[0].ends_with('%') || !numbers[1].ends_with('%') || numbers[2].parse::<usize>().is_err() { break; }
                    ui.label(rest.trim());
                    for value in numbers.iter().rev() {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.monospace(*value));
                    }
                    ui.end_row();
                    lines.next();
                }
            });
        } else {
            ui.add(egui::Label::new(egui::RichText::new(line).monospace()).extend());
        }
    }
}
