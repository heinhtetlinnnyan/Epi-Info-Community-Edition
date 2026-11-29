//! Typography: Poppins SemiBold for titles and headings, Lato for everything
//! else. Both are bundled (see `assets/fonts/README.md`). Scripts they lack
//! (Myanmar, Thai, CJK, Arabic, ...) fall back to the system's fonts through
//! eframe's `system_fonts` feature, and egui shapes them with harfrust.

use eframe::egui::{self, FontData, FontDefinitions, FontFamily, FontId, TextStyle};
use std::sync::Arc;

/// Family for headings (Poppins SemiBold, then Lato).
pub const HEADING: &str = "heading";
/// Bold body text (Lato Bold).
pub const BOLD: &str = "bold";

pub fn install(ctx: &egui::Context) {
    let mut defs = FontDefinitions::default();
    for (name, bytes) in [
        ("Lato-Regular", &include_bytes!("../assets/fonts/Lato-Regular.ttf")[..]),
        ("Lato-Bold", &include_bytes!("../assets/fonts/Lato-Bold.ttf")[..]),
        ("Poppins-SemiBold", &include_bytes!("../assets/fonts/Poppins-SemiBold.ttf")[..]),
    ] {
        defs.font_data.insert(name.into(), Arc::new(FontData::from_static(bytes)));
    }
    // egui's own fonts stay after ours: they carry the symbols and emoji
    // (e.g. the theme buttons' sun and moon).
    let rest = defs.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let with = |first: &[&str]| -> Vec<String> {
        first.iter().map(|s| s.to_string()).chain(rest.iter().cloned()).collect()
    };
    defs.families.insert(FontFamily::Proportional, with(&["Lato-Regular"]));
    defs.families.insert(FontFamily::Name(HEADING.into()), with(&["Poppins-SemiBold", "Lato-Regular"]));
    defs.families.insert(FontFamily::Name(BOLD.into()), with(&["Lato-Bold", "Lato-Regular"]));
    ctx.set_fonts(defs);

    // Generous sizes for reading results on screen.
    ctx.all_styles_mut(|style| {
        let heading = FontFamily::Name(HEADING.into());
        style.text_styles = [
            (TextStyle::Heading, FontId::new(24.0, heading)),
            (TextStyle::Body, FontId::new(15.5, FontFamily::Proportional)),
            (TextStyle::Button, FontId::new(15.0, FontFamily::Proportional)),
            (TextStyle::Small, FontId::new(12.5, FontFamily::Proportional)),
            (TextStyle::Monospace, FontId::new(14.0, FontFamily::Monospace)),
        ]
        .into();
        style.spacing.item_spacing.y = 6.0;
    });
}

/// `--font-sample`: titles, body text in several scripts, and a column of
/// numbers to check that digits line up.
pub fn sample(ui: &mut egui::Ui) {
    ui.heading("Malaria surveillance, Tak province");
    ui.label("Lato body text: crude and adjusted odds ratios, 95% confidence intervals.");
    ui.add_space(8.0);
    for (lang, text) in [
        ("Burmese", "ငှက်ဖျားရောဂါ စောင့်ကြည့်ခြင်း — ကွင်းဆင်းစစ်တမ်း ၂၀၂၆"),
        ("Thai", "การเฝ้าระวังโรคมาลาเรีย จังหวัดตาก"),
        ("Vietnamese", "Giám sát bệnh sốt rét ở tỉnh Gia Lai"),
        ("French", "Surveillance épidémiologique, déclaration obligatoire"),
    ] {
        ui.horizontal(|ui| {
            ui.add_sized([110.0, 20.0], egui::Label::new(egui::RichText::new(lang).weak()));
            ui.label(text);
        });
    }
    ui.add_space(12.0);
    ui.label(egui::RichText::new("Digits (right-aligned; should line up)").strong());
    egui::Grid::new("digits").striped(true).show(ui, |ui| {
        for v in ["1.4585", "11.1111", "6.5005", "0.0024", "38.3270", "147.0000"] {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(v);
            });
            ui.end_row();
        }
    });
}
