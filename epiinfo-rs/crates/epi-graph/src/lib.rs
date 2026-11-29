//! Charts for Epi Info's GRAPH command and survival output, drawn as SVG.
//!
//! A [`Chart`] describes what to draw; [`svg`] draws it in the light or dark
//! theme. The same description will later be painted by the egui window.
//!
//! Design (colour-blind-checked palette, thin marks, 2px surface gaps
//! between touching bars, 4px rounded bar ends, hairline grid, a legend for
//! two or more series, a hover tooltip on every mark):
//! * [`Kind::EpiCurve`] – contiguous intervals (days, hours, …), stacked by
//!   a second variable, as Epi Info's "Epi Curve".
//! * [`Kind::Columns`] – one column per category, side by side or stacked
//!   ("Column"/"Bar").
//! * [`Kind::Steps`] – step functions such as Kaplan–Meier curves, with
//!   censoring ticks.

use std::fmt::Write;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Theme {
    Light,
    Dark,
}

/// A named series of values, one per category or interval.
#[derive(Debug, Clone, PartialEq)]
pub struct Series {
    pub name: String,
    pub values: Vec<f64>,
}

/// A step curve: (x, y) where y holds from x to the next point; `marks` are
/// extra points drawn as small ticks (censored records).
#[derive(Debug, Clone, PartialEq)]
pub struct StepSeries {
    pub name: String,
    pub points: Vec<(f64, f64)>,
    pub marks: Vec<(f64, f64)>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    /// Contiguous intervals; series stack.
    EpiCurve { bins: Vec<String>, series: Vec<Series> },
    /// Separate categories; series side by side or stacked.
    Columns { categories: Vec<String>, series: Vec<Series>, stacked: bool },
    /// Step functions on a numeric x axis (y from 0).
    Steps { series: Vec<StepSeries>, y_max: Option<f64> },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Chart {
    pub title: String,
    pub x_title: String,
    pub y_title: String,
    pub kind: Kind,
}

/// Colours by role. The categorical order is fixed (never cycled): a series
/// keeps its slot whatever else is shown.
struct Palette {
    surface: &'static str,
    ink: &'static str,
    ink2: &'static str,
    muted: &'static str,
    grid: &'static str,
    axis: &'static str,
    series: [&'static str; 8],
}

const LIGHT: Palette = Palette {
    surface: "#fcfcfb",
    ink: "#0b0b0b",
    ink2: "#52514e",
    muted: "#898781",
    grid: "#e1e0d9",
    axis: "#c3c2b7",
    series: ["#2a78d6", "#eb6834", "#1baf7a", "#eda100", "#e87ba4", "#008300", "#6250d6", "#e34948"],
};

const DARK: Palette = Palette {
    surface: "#1a1a19",
    ink: "#f0efec",
    ink2: "#c3c2b7",
    muted: "#898781",
    grid: "#2c2c2a",
    axis: "#383835",
    series: ["#3987e5", "#d95926", "#199e70", "#c98500", "#d55181", "#0ca30c", "#9085e9", "#e66767"],
};

/// Series beyond the palette are folded by the caller (into "Other"); here
/// a ninth series reuses the last slot rather than inventing a hue.
fn colour(p: &Palette, i: usize) -> &'static str {
    p.series[i.min(p.series.len() - 1)]
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Rough text width in px for layout (no font metrics in SVG).
fn text_w(s: &str, size: f64) -> f64 {
    s.chars().count() as f64 * size * 0.56
}

/// A "nice" axis: (step, top) with top ≥ max, about `target` ticks.
pub fn nice_axis(max: f64, target: usize) -> (f64, f64) {
    if max <= 0.0 || !max.is_finite() {
        return (1.0, 1.0);
    }
    let raw = max / target as f64;
    let mag = 10f64.powf(raw.log10().floor());
    let step = [1.0, 2.0, 2.5, 5.0, 10.0].iter().map(|m| m * mag).find(|s| *s >= raw).unwrap_or(10.0 * mag);
    (step, (max / step).ceil() * step)
}

fn fmt_tick(v: f64) -> String {
    if (v - v.round()).abs() < 1e-9 {
        format!("{}", v.round() as i64)
    } else {
        let s = format!("{v:.2}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

/// A rectangle with the top corners rounded (data end), square at the base.
fn top_rounded(o: &mut String, x: f64, y: f64, w: f64, h: f64, r: f64, fill: &str, tip: &str) {
    let r = r.min(w / 2.0).min(h);
    if h <= 0.0 || w <= 0.0 {
        return;
    }
    writeln!(
        o,
        r#"<path d="M{x:.2},{b:.2}V{y1:.2}Q{x:.2},{y:.2} {x1:.2},{y:.2}H{x2:.2}Q{xr:.2},{y:.2} {xr:.2},{y1:.2}V{b:.2}Z" fill="{fill}"><title>{tip}</title></path>"#,
        b = y + h,
        y1 = y + r,
        x1 = x + r,
        x2 = x + w - r,
        xr = x + w,
        tip = esc(tip)
    )
    .unwrap();
}

fn plain_rect(o: &mut String, x: f64, y: f64, w: f64, h: f64, fill: &str, tip: &str) {
    if h <= 0.0 || w <= 0.0 {
        return;
    }
    writeln!(o, r#"<rect x="{x:.2}" y="{y:.2}" width="{w:.2}" height="{h:.2}" fill="{fill}"><title>{}</title></rect>"#, esc(tip)).unwrap();
}

struct Frame {
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
}

impl Frame {
    fn w(&self) -> f64 {
        self.right - self.left
    }
    fn h(&self) -> f64 {
        self.bottom - self.top
    }
}

/// Title, legend, y grid with ticks, axis titles. Returns the plot frame.
fn chrome(o: &mut String, c: &Chart, p: &Palette, width: f64, height: f64, y_top: f64, y_step: f64, names: &[String], percent: bool) -> Frame {
    let font = r#"font-family="Lato, 'Noto Sans', 'Noto Sans Myanmar', sans-serif""#;
    let mut top = 20.0;
    if !c.title.is_empty() {
        writeln!(o, r#"<text x="16" y="30" font-family="Poppins, Lato, sans-serif" font-weight="600" font-size="18" fill="{}">{}</text>"#, p.ink, esc(&c.title)).unwrap();
        top = 44.0;
    }
    // legend for two or more series (identity never by colour alone: names beside swatches)
    if names.len() >= 2 {
        let mut x = 16.0;
        let y = top + 6.0;
        for (i, n) in names.iter().enumerate() {
            let w = text_w(n, 12.0) + 30.0;
            if x + w > width - 16.0 {
                break;
            }
            writeln!(o, r#"<rect x="{x}" y="{}" width="12" height="12" rx="3" fill="{}"/><text x="{}" y="{}" {font} font-size="12" fill="{}">{}</text>"#, y - 10.0, colour(p, i), x + 18.0, y, p.ink2, esc(n)).unwrap();
            x += w;
        }
        top += 22.0;
    }
    let ticks: Vec<f64> = (0..).map(|k| k as f64 * y_step).take_while(|v| *v <= y_top + 1e-9).collect();
    let tick_label = |v: f64| if percent { format!("{}%", fmt_tick(v * 100.0)) } else { fmt_tick(v) };
    let label_w = ticks.iter().map(|v| text_w(&tick_label(*v), 11.0)).fold(0.0, f64::max);
    let left = 16.0 + if c.y_title.is_empty() { 0.0 } else { 20.0 } + label_w + 8.0;
    let f = Frame { left, top: top + 10.0, right: width - 20.0, bottom: height - if c.x_title.is_empty() { 44.0 } else { 62.0 } };
    for v in &ticks {
        let y = f.bottom - v / y_top * f.h();
        let line = if *v == 0.0 { p.axis } else { p.grid };
        writeln!(o, r#"<line x1="{:.2}" x2="{:.2}" y1="{y:.2}" y2="{y:.2}" stroke="{line}" stroke-width="1"/>"#, f.left, f.right).unwrap();
        writeln!(o, r#"<text x="{:.2}" y="{:.2}" text-anchor="end" {font} font-size="11" fill="{}">{}</text>"#, f.left - 6.0, y + 4.0, p.muted, tick_label(*v)).unwrap();
    }
    if !c.y_title.is_empty() {
        let (x, y) = (24.0, f.top + f.h() / 2.0);
        writeln!(o, r#"<text x="{x}" y="{y:.2}" transform="rotate(-90 {x} {y:.2})" text-anchor="middle" {font} font-size="12" fill="{}">{}</text>"#, p.ink2, esc(&c.y_title)).unwrap();
    }
    if !c.x_title.is_empty() {
        writeln!(o, r#"<text x="{:.2}" y="{:.2}" text-anchor="middle" {font} font-size="12" fill="{}">{}</text>"#, f.left + f.w() / 2.0, height - 16.0, p.ink2, esc(&c.x_title)).unwrap();
    }
    f
}

/// Category labels under the plot; thinned to every k-th so they never
/// overlap.
fn x_labels(o: &mut String, f: &Frame, p: &Palette, labels: &[String], slot: f64) {
    let font = r#"font-family="Lato, 'Noto Sans', 'Noto Sans Myanmar', sans-serif""#;
    let widest = labels.iter().map(|l| text_w(l, 11.0)).fold(0.0, f64::max) + 8.0;
    let every = ((widest / slot).ceil() as usize).max(1);
    for (i, l) in labels.iter().enumerate() {
        if i % every == 0 {
            let x = f.left + slot * (i as f64 + 0.5);
            writeln!(o, r#"<text x="{x:.2}" y="{:.2}" text-anchor="middle" {font} font-size="11" fill="{}">{}</text>"#, f.bottom + 16.0, p.muted, esc(l)).unwrap();
        }
    }
}

/// Draw the chart as a standalone SVG document.
pub fn svg(c: &Chart, theme: Theme, width: f64, height: f64) -> String {
    let p = if theme == Theme::Dark { &DARK } else { &LIGHT };
    let mut o = String::new();
    writeln!(o, r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}" role="img" aria-label="{}">"#, esc(&c.title)).unwrap();
    writeln!(o, r#"<rect width="{width}" height="{height}" fill="{}"/>"#, p.surface).unwrap();
    match &c.kind {
        Kind::EpiCurve { bins, series } => {
            let totals: Vec<f64> = (0..bins.len()).map(|i| series.iter().map(|s| s.values[i]).sum()).collect();
            let (step, top) = nice_axis(totals.iter().copied().fold(0.0, f64::max), 6);
            let names: Vec<String> = series.iter().map(|s| s.name.clone()).collect();
            let f = chrome(&mut o, c, p, width, height, top, step, &names, false);
            let slot = f.w() / bins.len().max(1) as f64;
            let gap = if slot > 6.0 { 2.0 } else { 0.0 };
            for (i, bin) in bins.iter().enumerate() {
                let x = f.left + slot * i as f64 + gap / 2.0;
                let mut y = f.bottom;
                let last = series.iter().rposition(|s| s.values[i] > 0.0);
                for (k, s) in series.iter().enumerate() {
                    let v = s.values[i];
                    if v <= 0.0 {
                        continue;
                    }
                    let h = v / top * f.h();
                    let seg_gap = if Some(k) == last { 0.0 } else { gap }; // 2px surface gap between stacked parts
                    let tip = if series.len() > 1 { format!("{bin} · {}: {}", s.name, fmt_tick(v)) } else { format!("{bin}: {}", fmt_tick(v)) };
                    if Some(k) == last {
                        top_rounded(&mut o, x, y - h, slot - gap, h, 4.0, colour(p, k), &tip);
                    } else {
                        plain_rect(&mut o, x, y - h + seg_gap, slot - gap, h - seg_gap, colour(p, k), &tip);
                    }
                    y -= h;
                }
            }
            x_labels(&mut o, &f, p, bins, slot);
        }
        Kind::Columns { categories, series, stacked } => {
            let n = categories.len().max(1);
            let max = if *stacked {
                (0..categories.len()).map(|i| series.iter().map(|s| s.values[i]).sum::<f64>()).fold(0.0, f64::max)
            } else {
                series.iter().flat_map(|s| s.values.iter().copied()).fold(0.0, f64::max)
            };
            let (step, top) = nice_axis(max, 6);
            let names: Vec<String> = series.iter().map(|s| s.name.clone()).collect();
            let f = chrome(&mut o, c, p, width, height, top, step, &names, false);
            let slot = f.w() / n as f64;
            let bars = if *stacked { 1 } else { series.len().max(1) };
            // ≤ 24px per bar; the rest of the slot is air
            let bw = ((slot * 0.7 - 2.0 * (bars as f64 - 1.0)) / bars as f64).min(24.0).max(1.0);
            let group_w = bw * bars as f64 + 2.0 * (bars as f64 - 1.0);
            for (i, cat) in categories.iter().enumerate() {
                let x0 = f.left + slot * i as f64 + (slot - group_w) / 2.0;
                let mut y = f.bottom;
                let last = series.iter().rposition(|s| s.values[i] > 0.0);
                for (k, s) in series.iter().enumerate() {
                    let v = s.values[i];
                    let h = v / top * f.h();
                    let tip = if series.len() > 1 { format!("{cat} · {}: {}", s.name, fmt_tick(v)) } else { format!("{cat}: {}", fmt_tick(v)) };
                    if *stacked {
                        if v <= 0.0 {
                            continue;
                        }
                        if Some(k) == last {
                            top_rounded(&mut o, x0, y - h, bw, h, 4.0, colour(p, k), &tip);
                        } else {
                            plain_rect(&mut o, x0, y - h + 2.0, bw, h - 2.0, colour(p, k), &tip);
                        }
                        y -= h;
                    } else {
                        top_rounded(&mut o, x0 + k as f64 * (bw + 2.0), f.bottom - h, bw, h, 4.0, colour(p, k), &tip);
                    }
                }
            }
            x_labels(&mut o, &f, p, categories, slot);
        }
        Kind::Steps { series, y_max } => {
            let ymax = y_max.unwrap_or_else(|| series.iter().flat_map(|s| s.points.iter().map(|q| q.1)).fold(0.0, f64::max));
            let (ystep, ytop) = if (ymax - 1.0).abs() < 1e-12 { (0.25, 1.0) } else { nice_axis(ymax, 5) };
            let names: Vec<String> = series.iter().map(|s| s.name.clone()).collect();
            let percent = (ytop - 1.0).abs() < 1e-12;
            let f = chrome(&mut o, c, p, width, height, ytop, ystep, &names, percent);
            let xmax = series.iter().flat_map(|s| s.points.iter().chain(&s.marks).map(|q| q.0)).fold(0.0, f64::max);
            let (xstep, xtop) = nice_axis(xmax, 8);
            let sx = |x: f64| f.left + x / xtop * f.w();
            let sy = |y: f64| f.bottom - y / ytop * f.h();
            let font = r#"font-family="Lato, 'Noto Sans', 'Noto Sans Myanmar', sans-serif""#;
            for k in (0..).map(|k| k as f64 * xstep).take_while(|v| *v <= xtop + 1e-9) {
                writeln!(o, r#"<text x="{:.2}" y="{:.2}" text-anchor="middle" {font} font-size="11" fill="{}">{}</text>"#, sx(k), f.bottom + 16.0, p.muted, fmt_tick(k)).unwrap();
            }
            for (i, s) in series.iter().enumerate() {
                let Some(&(x0, y0)) = s.points.first() else { continue };
                let mut d = format!("M{:.2},{:.2}", sx(x0), sy(y0));
                for w in s.points.windows(2) {
                    write!(d, "H{:.2}V{:.2}", sx(w[1].0), sy(w[1].1)).unwrap();
                }
                let end = s.points.iter().chain(&s.marks).map(|q| q.0).fold(x0, f64::max);
                write!(d, "H{:.2}", sx(end)).unwrap();
                writeln!(o, r#"<path d="{d}" fill="none" stroke="{}" stroke-width="2" stroke-linejoin="round" stroke-linecap="round"><title>{}</title></path>"#, colour(p, i), esc(&s.name)).unwrap();
                for &(x, y) in &s.marks {
                    writeln!(o, r#"<line x1="{0:.2}" x2="{0:.2}" y1="{1:.2}" y2="{2:.2}" stroke="{3}" stroke-width="2" stroke-linecap="round"><title>{4}: censored at {5}</title></line>"#, sx(x), sy(y) - 5.0, sy(y) + 5.0, colour(p, i), esc(&s.name), fmt_tick(x)).unwrap();
                }
            }
        }
    }
    o.push_str("</svg>\n");
    o
}
