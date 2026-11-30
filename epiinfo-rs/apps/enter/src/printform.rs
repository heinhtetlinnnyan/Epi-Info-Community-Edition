//! The blank form for paper collection, as Epi Info prints it: each page
//! on its own sheet, questions laid out as in Enter (side by side, group
//! boxes), an answer line or box fitting each type, ☐ for choices, and the
//! skip rules written out for the interviewer.

use epi_data::project::{comment_code, FieldType, Form, Rule, RuleKind};

fn esc(t: &str) -> String {
    t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// The answer space for a field.
fn answer(f: &epi_data::project::FieldDef) -> String {
    let boxes = |c: &[String], show: &dyn Fn(&str) -> String| c.iter().map(|x| format!("<span class=\"opt\">☐ {}</span>", esc(&show(x)))).collect::<String>();
    match f.kind {
        FieldType::YesNo | FieldType::Checkbox => "<span class=\"opt\">☐ Yes</span><span class=\"opt\">☐ No</span>".into(),
        FieldType::Option | FieldType::LegalValues => boxes(&f.choices, &|x| x.to_string()),
        FieldType::CommentLegal => boxes(&f.choices, &|x| {
            let code = comment_code(x);
            let rest = x.split_once('-').map(|(_, r)| r.trim()).unwrap_or(x);
            format!("{rest} ({code})")
        }),
        FieldType::Codes => {
            let first: Vec<String> = f.code_table.iter().skip(1).filter_map(|r| r.first().cloned()).collect();
            boxes(&first, &|x| x.to_string())
        }
        FieldType::Multiline => "<div class=\"area\"></div>".into(),
        FieldType::Date => "<span class=\"line short\"></span> <small>YYYY-MM-DD</small>".into(),
        FieldType::DateTime => "<span class=\"line short\"></span> <small>YYYY-MM-DD HH:MM</small>".into(),
        FieldType::Time => "<span class=\"line tiny\"></span> <small>HH:MM</small>".into(),
        FieldType::Number => {
            let range = match (&f.lower, &f.upper) {
                (Some(l), Some(u)) => format!(" <small>({l} – {u})</small>"),
                _ => String::new(),
            };
            format!("<span class=\"line short\"></span>{range}")
        }
        FieldType::Image => "<div class=\"area photo\">photo</div>".into(),
        FieldType::Grid => {
            let head: String = f.grid.iter().map(|c| format!("<th>{}</th>", esc(&c.text))).collect();
            let blank: String = f.grid.iter().map(|_| "<td></td>").collect();
            format!("<table class=\"grid\"><tr>{head}</tr>{}</table>", format!("<tr>{blank}</tr>").repeat(5))
        }
        FieldType::Mirror => "<span class=\"line short\"></span> <small>(copy from earlier)</small>".into(),
        FieldType::AutoId => "<small>(made by the computer)</small>".into(),
        FieldType::Related => format!("<small>→ continue on the {} sheet</small>", esc(f.related.as_deref().unwrap_or(""))),
        _ => "<span class=\"line\"></span>".into(),
    }
}

/// A condition in words for paper: (+) is Yes, (-) No, (.) blank.
fn plain(e: &str) -> String {
    e.replace("(+)", "Yes").replace("(-)", "No").replace("(.)", "blank").replace("<>", "is not").replace(">=", "≥").replace("<=", "≤")
}

fn question(f: &epi_data::project::FieldDef, rules: &[Rule]) -> String {
    if f.kind == FieldType::Label {
        return format!("<div class=\"label\">{}</div>", esc(&f.prompt));
    }
    let q = if f.prompt.is_empty() { &f.name } else { &f.prompt };
    let star = if f.required { " <b>*</b>" } else { "" };
    let mut notes = String::new();
    for r in rules.iter().filter(|r| r.field.eq_ignore_ascii_case(&f.name)) {
        match r.kind {
            RuleKind::ShowIf => notes.push_str(&format!("<div class=\"note\">Only if {}</div>", esc(&plain(&r.expression)))),
            RuleKind::Calculate => notes.push_str(&format!("<div class=\"note\">Worked out later: {}</div>", esc(&r.expression))),
            _ => {}
        }
    }
    format!("<div class=\"q\"><div class=\"prompt\">{}{star}</div><div class=\"ans\">{}</div>{notes}</div>", esc(q), answer(f))
}

/// The whole printable page.
pub fn html(project: &str, form: &Form, rules: &[Rule]) -> String {
    let mut body = String::new();
    for (k, p) in form.pages.iter().enumerate() {
        body.push_str(&format!("<section{}><h2>{}</h2>", if k > 0 { " class=\"break\"" } else { "" }, esc(&p.name)));
        for (g, rows) in crate::model::page_blocks(form, Some(p.page_id), |_| true) {
            let mut inner = String::new();
            for row in rows {
                inner.push_str(&format!("<div class=\"row\" style=\"grid-template-columns: repeat({}, 1fr)\">", row.len()));
                for i in row {
                    inner.push_str(&question(&form.fields[i].def, rules));
                }
                inner.push_str("</div>");
            }
            match g {
                Some(g) => {
                    let t = &form.fields[g].def;
                    body.push_str(&format!("<fieldset><legend>{}</legend>{inner}</fieldset>", esc(if t.prompt.is_empty() { &t.name } else { &t.prompt })));
                }
                None => body.push_str(&inner),
            }
        }
        body.push_str("</section>\n");
    }
    format!(
        "<!doctype html>\n<html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>{form}</title>\n<style>\n\
body {{ font-family: Lato, 'Noto Sans', 'Noto Sans Myanmar', sans-serif; color: #111; max-width: 820px; margin: 24px auto; padding: 0 16px; font-size: 14px; }}\n\
header {{ display: flex; flex-wrap: wrap; gap: 6px 24px; justify-content: space-between; align-items: baseline; border-bottom: 2px solid #111; padding-bottom: 6px; }}\n\
h1 {{ font-size: 20px; margin: 0; }} h2 {{ font-size: 15px; margin: 18px 0 8px; }}\n\
.row {{ display: grid; gap: 14px; }}\n\
.q {{ padding: 7px 0; break-inside: avoid; }} .prompt {{ margin-bottom: 4px; }}\n\
.line {{ display: inline-block; border-bottom: 1px solid #333; width: 100%; min-width: 120px; height: 18px; }}\n\
.line.short {{ width: 140px; }} .line.tiny {{ width: 70px; }}\n\
.area {{ border: 1px solid #333; height: 64px; }} .photo {{ height: 110px; width: 150px; color: #888; font-size: 12px; text-align: center; line-height: 110px; }}\n\
.opt {{ display: inline-block; margin: 2px 16px 2px 0; }}\n\
.note {{ font-size: 12px; color: #444; font-style: italic; margin-top: 2px; }}\n\
.label {{ font-weight: bold; font-size: 15px; padding: 8px 0 2px; }}\n\
fieldset {{ border: 1px solid #333; border-radius: 6px; margin: 10px 0; padding: 4px 12px 8px; }} legend {{ font-weight: bold; padding: 0 6px; }}\n\
small {{ color: #555; }}\n\
table.grid {{ border-collapse: collapse; width: 100%; }} table.grid th, table.grid td {{ border: 1px solid #333; padding: 4px 6px; height: 22px; font-size: 12px; text-align: left; }}\n\
@media print {{ body {{ margin: 0; max-width: none; }} .break {{ break-before: page; }} }}\n\
</style></head><body>\n<header><h1>{form}</h1><span>Record no. ________ &nbsp; Interviewer ____________ &nbsp; Date ___________</span></header>\n\
<p><small>Project {project}. Questions marked * must be answered. Tick one box ☐ where there are choices.</small></p>\n{body}</body></html>\n",
        form = esc(&form.name),
        project = esc(project),
    )
}

#[cfg(test)]
mod tests {
    #[test]
    fn blank_form_has_every_question_and_its_answer_space() {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/tmp-enter-tests");
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("print.db");
        let _ = std::fs::remove_file(&p);
        crate::model::create_demo(&p).unwrap();
        let mut pr = epi_data::project::Project::open(&p).unwrap();
        let f = pr.form("Outbreak").unwrap();
        pr.set_rule(&f, "Onset", epi_data::project::RuleKind::ShowIf, Some(("Ill = (+)", ""))).unwrap();
        let h = super::html("demo", &f, &pr.rules(&f).unwrap());
        for f in f.fields.iter() {
            assert!(h.contains(&super::esc(&f.def.prompt)), "{}", f.def.prompt);
        }
        assert!(h.contains("☐ Male (1)") && h.contains("☐ Loikaw") && h.contains("(0 – 120)") && h.contains("Only if Ill = Yes"));
        assert!(h.contains("class=\"break\"")); // page 2 on a new sheet
        if let Ok(out) = std::env::var("PRINT_OUT") {
            std::fs::write(out, &h).unwrap();
        }
    }
}
