//! Design mode: make a project and forms, add pages and fields, change
//! them, with a live preview. A plain list of fields per page (no
//! drag-and-drop): simple and tidy. Once a form has records, a field's
//! name and type are locked and fields with data cannot be deleted
//! (epi_data::project explains why when asked).

use crate::model::Entry;
use eframe::egui;
use epi_data::project::{FieldDef, FieldType};

/// The field being edited, as typed.
#[derive(Debug, Clone)]
pub struct Draft {
    /// None: a new field.
    pub field_id: Option<i64>,
    pub name: String,
    pub prompt: String,
    pub kind: FieldType,
    pub required: bool,
    pub read_only: bool,
    pub lower: String,
    pub upper: String,
    pub max_length: String,
    /// One choice per line.
    pub choices: String,
}

impl Draft {
    pub fn new_field() -> Draft {
        Draft {
            field_id: None,
            name: String::new(),
            prompt: String::new(),
            kind: FieldType::Text,
            required: false,
            read_only: false,
            lower: String::new(),
            upper: String::new(),
            max_length: String::new(),
            choices: String::new(),
        }
    }

    pub fn of(field_id: i64, d: &FieldDef) -> Draft {
        Draft {
            field_id: Some(field_id),
            name: d.name.clone(),
            prompt: d.prompt.clone(),
            kind: d.kind,
            required: d.required,
            read_only: d.read_only,
            lower: d.lower.clone().unwrap_or_default(),
            upper: d.upper.clone().unwrap_or_default(),
            max_length: d.max_length.map(|m| m.to_string()).unwrap_or_default(),
            choices: d.choices.join("\n"),
        }
    }

    /// The field definition, or what is wrong with the draft.
    pub fn def(&self) -> Result<FieldDef, String> {
        let name = self.name.trim();
        if name.is_empty() {
            return Err("give the field a name (letters, digits, _; e.g. Age)".into());
        }
        epi_data::project::check_name(name)?;
        let mut d = FieldDef::new(name, if self.prompt.trim().is_empty() { name } else { self.prompt.trim() }, self.kind);
        d.required = self.required && self.kind.has_data();
        d.read_only = self.read_only;
        let opt = |s: &str| (!s.trim().is_empty()).then(|| s.trim().to_string());
        match self.kind {
            FieldType::Number => {
                for (what, v) in [("minimum", &self.lower), ("maximum", &self.upper)] {
                    if !v.trim().is_empty() && v.trim().parse::<f64>().is_err() {
                        return Err(format!("the {what} must be a number"));
                    }
                }
                (d.lower, d.upper) = (opt(&self.lower), opt(&self.upper));
            }
            FieldType::Date => {
                for (what, v) in [("earliest", &self.lower), ("latest", &self.upper)] {
                    if !v.trim().is_empty() && epi_data::Date::parse(v).is_none() {
                        return Err(format!("the {what} date must be a date, e.g. 2026-01-01"));
                    }
                }
                (d.lower, d.upper) = (opt(&self.lower), opt(&self.upper));
            }
            FieldType::Text | FieldType::Uppercase | FieldType::Multiline => {
                if !self.max_length.trim().is_empty() {
                    d.max_length = Some(self.max_length.trim().parse().map_err(|_| "the maximum length must be a whole number".to_string())?);
                }
            }
            FieldType::Option | FieldType::LegalValues | FieldType::CommentLegal => {
                d.choices = self.choices.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_string).collect();
                if d.choices.is_empty() {
                    return Err("type the choices, one per line".into());
                }
                if self.kind == FieldType::CommentLegal && d.choices.iter().any(|c| !c.contains('-')) {
                    return Err("comment legal choices are \"code- meaning\", e.g. 1- Male".into());
                }
            }
            _ => {}
        }
        Ok(d)
    }
}

/// Design state.
pub struct Designer {
    pub draft: Draft,
    pub page: usize,
    pub page_name: String,
    pub new_form: String,
    pub new_project: String,
    pub new_project_form: String,
    pub message: String,
    /// Why the last Create failed, shown under the button.
    pub create_error: Option<String>,
    /// A project file that already exists at the name typed (offer to open it).
    pub existing: Option<String>,
    /// What the preview holds (not saved anywhere).
    pub preview: Vec<String>,
    /// A permanent removal to confirm (the app asks).
    pub ask: Option<Ask>,
}

/// Removals that cannot be undone; the app confirms them first.
#[derive(Debug, Clone, PartialEq)]
pub enum Ask {
    /// field id, its name, records with a value
    DeleteFieldData(i64, String, usize),
    DeleteForm(String),
}

/// The first project name not taken yet: survey.db, survey2.db, ...
pub fn free_project_name() -> String {
    let here = std::env::current_dir().unwrap_or_default();
    (1..1000)
        .map(|n| if n == 1 { "~/Documents/EpiInfo/survey.db".to_string() } else { format!("~/Documents/EpiInfo/survey{n}.db") })
        .find(|p| !epi_data::resolve(&here, p).exists())
        .unwrap_or_else(|| "~/Documents/EpiInfo/new.db".into())
}

impl Default for Designer {
    fn default() -> Self {
        Designer {
            draft: Draft::new_field(),
            page: 0,
            page_name: String::new(),
            new_form: String::new(),
            new_project: free_project_name(),
            new_project_form: "Cases".into(),
            message: String::new(),
            create_error: None,
            existing: None,
            preview: Vec::new(),
            ask: None,
        }
    }
}

/// What the design panel asks the app to do.
pub enum Action {
    None,
    /// Make a project (path, first form) and open it.
    NewProject(String, String),
    /// Open a project that already exists.
    Open(String),
}

/// The left column: pages and their fields.
pub fn outline(ui: &mut egui::Ui, e: &mut Entry, d: &mut Designer) {
    let form = e.form.clone();
    ui.label(egui::RichText::new("Pages").strong());
    for (i, p) in form.pages.iter().enumerate() {
        if ui.selectable_label(d.page == i, format!("{}. {}", i + 1, p.name)).clicked() {
            d.page = i;
            d.page_name = p.name.clone();
            d.draft = Draft::new_field();
        }
    }
    ui.horizontal(|ui| {
        if ui.small_button("+ Page").clicked() {
            let n = form.pages.len() + 1;
            match e.project.add_page(&form.name, &format!("Page {n}")) {
                Ok(_) => {
                    d.page = form.pages.len();
                    d.message = format!("Page {n} added");
                }
                Err(err) => d.message = err.to_string(),
            }
            let _ = e.reload();
        }
        if let Some(p) = form.pages.get(d.page) {
            if ui.small_button("Delete page").clicked() {
                d.message = match e.project.delete_page(&form, p.page_id) {
                    Ok(()) => {
                        d.page = d.page.saturating_sub(1);
                        "Page deleted".into()
                    }
                    Err(err) => err.to_string(),
                };
                let _ = e.reload();
            }
        }
    });
    if let Some(p) = form.pages.get(d.page) {
        ui.horizontal(|ui| {
            if d.page_name.is_empty() {
                d.page_name = p.name.clone();
            }
            ui.add(egui::TextEdit::singleline(&mut d.page_name).desired_width(140.0));
            if ui.small_button("Rename").clicked() {
                d.message = match e.project.rename_page(p.page_id, &d.page_name) {
                    Ok(()) => "Page renamed".into(),
                    Err(err) => err.to_string(),
                };
                let _ = e.reload();
            }
        });
    }
    ui.add_space(10.0);
    ui.label(egui::RichText::new("Fields on this page").strong());
    let page_id = form.pages.get(d.page).map(|p| p.page_id);
    let fields: Vec<_> = form.fields.iter().filter(|f| Some(f.page_id) == page_id).cloned().collect();
    if fields.is_empty() {
        ui.label(egui::RichText::new("none yet").weak());
    }
    for (k, f) in fields.iter().enumerate() {
        ui.horizontal(|ui| {
            let selected = d.draft.field_id == Some(f.field_id);
            let r = ui
                .selectable_label(selected, egui::RichText::new(format!("{}  ·  {}", f.def.name, short(f.def.kind))))
                .on_hover_text(f.def.kind.label());
            if r.clicked() {
                d.draft = Draft::of(f.field_id, &f.def);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                for (up, sym) in [(false, "↓"), (true, "↑")] {
                    let can = if up { k > 0 } else { k + 1 < fields.len() };
                    if ui.add_enabled(can, egui::Button::new(sym).small()).clicked() {
                        if let Err(err) = e.project.move_field(&form, f.field_id, up) {
                            d.message = err.to_string();
                        }
                        let _ = e.reload();
                    }
                }
            });
        });
    }
    ui.add_space(6.0);
    if ui.button("+ Add field").clicked() {
        d.draft = Draft::new_field();
        d.message = "New field: fill it in, then press Add to page".into();
    }
}

/// A short name for a field type, for the field list.
fn short(k: FieldType) -> &'static str {
    match k {
        FieldType::Text => "text",
        FieldType::Label => "label",
        FieldType::Uppercase => "TEXT",
        FieldType::Multiline => "notes",
        FieldType::Number => "number",
        FieldType::Date => "date",
        FieldType::DateTime => "date-time",
        FieldType::Checkbox => "checkbox",
        FieldType::YesNo => "yes/no",
        FieldType::Option => "option",
        FieldType::LegalValues => "list",
        FieldType::CommentLegal => "coded list",
    }
}

/// The middle column: the field editor.
pub fn editor(ui: &mut egui::Ui, e: &mut Entry, d: &mut Designer) {
    let form = e.form.clone();
    let new = d.draft.field_id.is_none();
    ui.label(egui::RichText::new(if new { "New field" } else { "Field" }).heading());
    egui::Grid::new("draft").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
        ui.label("Type");
        egui::ComboBox::from_id_salt("kind").width(220.0).selected_text(d.draft.kind.label()).show_ui(ui, |ui| {
            for k in FieldType::ALL {
                ui.selectable_value(&mut d.draft.kind, k, k.label());
            }
        });
        ui.end_row();
        ui.label("Name");
        ui.add(egui::TextEdit::singleline(&mut d.draft.name).hint_text("e.g. Age (no spaces)").desired_width(220.0));
        ui.end_row();
        ui.label(if d.draft.kind == FieldType::Label { "Text" } else { "Question" });
        ui.add(egui::TextEdit::singleline(&mut d.draft.prompt).hint_text("e.g. Age (years)").desired_width(320.0));
        ui.end_row();
        if d.draft.kind.has_data() {
            ui.label("");
            ui.horizontal(|ui| {
                ui.checkbox(&mut d.draft.required, "Required");
                ui.checkbox(&mut d.draft.read_only, "Read only");
            });
            ui.end_row();
        }
        match d.draft.kind {
            FieldType::Number | FieldType::Date => {
                let (lo, hi, hint) = if d.draft.kind == FieldType::Number { ("Minimum", "Maximum", "") } else { ("Earliest", "Latest", "YYYY-MM-DD") };
                ui.label(lo);
                ui.add(egui::TextEdit::singleline(&mut d.draft.lower).hint_text(hint).desired_width(140.0));
                ui.end_row();
                ui.label(hi);
                ui.add(egui::TextEdit::singleline(&mut d.draft.upper).hint_text(hint).desired_width(140.0));
                ui.end_row();
            }
            FieldType::Text | FieldType::Uppercase | FieldType::Multiline => {
                ui.label("Max length");
                ui.add(egui::TextEdit::singleline(&mut d.draft.max_length).hint_text("no limit").desired_width(80.0));
                ui.end_row();
            }
            FieldType::Option | FieldType::LegalValues | FieldType::CommentLegal => {
                ui.label("Choices");
                let hint = if d.draft.kind == FieldType::CommentLegal { "1- Male\n2- Female" } else { "one per line" };
                ui.add(egui::TextEdit::multiline(&mut d.draft.choices).hint_text(hint).desired_rows(5).desired_width(260.0));
                ui.end_row();
            }
            _ => {}
        }
    });
    ui.add_space(8.0);
    let def = d.draft.def();
    if let Err(m) = &def {
        ui.label(egui::RichText::new(format!("To finish: {m}")).weak());
    }
    ui.horizontal(|ui| {
        let page_id = form.pages.get(d.page).map(|p| p.page_id);
        if new {
            if ui.add_enabled(def.is_ok() && page_id.is_some(), egui::Button::new("Add to page")).clicked() {
                let def = def.clone().expect("checked");
                d.message = match e.project.add_field(&form.name, page_id.expect("checked"), &def) {
                    Ok(f) => {
                        d.draft = Draft::new_field();
                        format!("{} added", f.def.name)
                    }
                    Err(err) => err.to_string(),
                };
                let _ = e.reload();
            }
        } else {
            let id = d.draft.field_id.expect("existing field");
            if ui.add_enabled(def.is_ok(), egui::Button::new("Save changes")).clicked() {
                d.message = match e.project.update_field(&form, id, def.as_ref().expect("checked")) {
                    Ok(()) => "Saved".into(),
                    Err(err) => err.to_string(),
                };
                let _ = e.reload();
            }
            if ui.button("Delete field").clicked() {
                let used = e.project.values_in(&form, id).unwrap_or(0);
                if used > 0 {
                    // it holds data: ask before removing it with its data
                    d.ask = Some(Ask::DeleteFieldData(id, d.draft.name.clone(), used));
                } else {
                    d.message = match e.project.delete_field(&form, id) {
                        Ok(()) => {
                            d.draft = Draft::new_field();
                            "Field deleted".into()
                        }
                        Err(err) => err.to_string(),
                    };
                    let _ = e.reload();
                }
            }
            if ui.button("New field").clicked() {
                d.draft = Draft::new_field();
            }
        }
    });
    if !d.message.is_empty() {
        ui.add_space(6.0);
        ui.label(egui::RichText::new(&d.message).color(ui.visuals().warn_fg_color));
    }
    ui.add_space(16.0);
    ui.separator();
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(format!("Form {}", form.name)).strong());
        if ui.small_button("Delete this form…").clicked() {
            d.ask = Some(Ask::DeleteForm(form.name.clone()));
        }
    });
    ui.add_space(8.0);
    ui.label(egui::RichText::new("Another form in this project").strong());
    ui.horizontal(|ui| {
        ui.add(egui::TextEdit::singleline(&mut d.new_form).hint_text("e.g. Contacts").desired_width(160.0));
        if ui.button("New form").clicked() {
            d.message = match e.project.add_form(d.new_form.trim()) {
                Ok(f) => format!("Form {} made; pick it at the top", f.name),
                Err(err) => err.to_string(),
            };
        }
    });
}

/// A blank page to start a project from (shown when nothing is open, and
/// in Design mode for a new project).
pub fn new_project_panel(ui: &mut egui::Ui, d: &mut Designer) -> Action {
    let mut act = Action::None;
    ui.label(egui::RichText::new("New project").strong());
    egui::Grid::new("newproj").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
        ui.label("File");
        ui.add(egui::TextEdit::singleline(&mut d.new_project).hint_text("~/Documents/EpiInfo/survey.db").desired_width(300.0));
        ui.end_row();
        ui.label("First form");
        ui.add(egui::TextEdit::singleline(&mut d.new_project_form).desired_width(160.0));
        ui.end_row();
    });
    if ui.button("Create").clicked() {
        act = Action::NewProject(d.new_project.clone(), d.new_project_form.clone());
    }
    if let Some(e) = &d.create_error {
        ui.label(egui::RichText::new(e).color(ui.visuals().error_fg_color));
    }
    if let Some(p) = d.existing.clone() {
        ui.horizontal(|ui| {
            if ui.button("Open it").clicked() {
                act = Action::Open(p.clone());
            }
            if ui.button("Use a new name").clicked() {
                d.new_project = free_project_name();
                d.existing = None;
                d.create_error = None;
            }
        });
    }
    act
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draft(kind: FieldType, name: &str) -> Draft {
        Draft { kind, name: name.into(), ..Draft::new_field() }
    }

    #[test]
    fn drafts_become_fields_or_say_what_is_missing() {
        assert!(draft(FieldType::Text, "").def().unwrap_err().contains("name"));
        assert!(draft(FieldType::Text, "first name").def().unwrap_err().contains("not a valid name"));
        let mut d = draft(FieldType::Number, "Age");
        (d.lower, d.upper) = ("0".into(), "abc".into());
        assert!(d.def().unwrap_err().contains("maximum must be a number"));
        d.upper = "120".into();
        let f = d.def().unwrap();
        assert_eq!((f.prompt.as_str(), f.lower.as_deref(), f.upper.as_deref()), ("Age", Some("0"), Some("120")));
        let mut o = draft(FieldType::Option, "Outcome");
        assert!(o.def().unwrap_err().contains("choices"));
        o.choices = "Recovered\n\n Died \n".into();
        assert_eq!(o.def().unwrap().choices, ["Recovered", "Died"]);
        let mut c = draft(FieldType::CommentLegal, "Sex");
        c.choices = "Male\nFemale".into();
        assert!(c.def().unwrap_err().contains("code- meaning"));
        let mut t = draft(FieldType::Text, "Note");
        t.max_length = "x".into();
        assert!(t.def().is_err());
        // round trip through a stored field
        let back = Draft::of(7, &f).def().unwrap();
        assert_eq!(back, f);
    }
}
