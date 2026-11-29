//! The SVG drawing: structure, legend rule, empty bins, escaping, themes.

use epi_graph::{nice_axis, svg, Chart, Kind, Series, StepSeries, Theme};

fn curve(series: Vec<Series>) -> Chart {
    Chart { title: "A & B <test>".into(), x_title: "Onset".into(), y_title: "Count".into(), kind: Kind::EpiCurve { bins: vec!["d1".into(), "d2".into(), "d3".into()], series } }
}

#[test]
fn epi_curve_marks_and_tooltips() {
    let s = svg(&curve(vec![Series { name: "Ill".into(), values: vec![2.0, 0.0, 5.0] }]), Theme::Light, 600.0, 300.0);
    assert!(s.starts_with("<svg") && s.trim_end().ends_with("</svg>"));
    // two bars (the empty interval draws nothing but keeps its slot), each with a tooltip
    assert_eq!(s.matches("<path").count(), 2);
    assert!(s.contains("<title>d3: 5</title>"));
    // one series: no legend swatch; title escaped
    assert!(!s.contains(r#"rx="3""#));
    assert!(s.contains("A &amp; B &lt;test&gt;"));
    assert!(s.contains("#fcfcfb") && s.contains("#2a78d6"));
}

#[test]
fn stacked_series_get_legend_and_fixed_colours() {
    let c = curve(vec![Series { name: "F".into(), values: vec![1.0, 2.0, 3.0] }, Series { name: "M".into(), values: vec![1.0, 0.0, 1.0] }]);
    let light = svg(&c, Theme::Light, 600.0, 300.0);
    assert_eq!(light.matches(r#"rx="3""#).count(), 2); // legend swatches
    assert!(light.contains("#eb6834")); // slot 2
    let dark = svg(&c, Theme::Dark, 600.0, 300.0);
    assert!(dark.contains("#1a1a19") && dark.contains("#3987e5") && !dark.contains("#2a78d6"));
}

#[test]
fn steps_draw_curve_and_censor_ticks() {
    let c = Chart {
        title: "S".into(),
        x_title: "t".into(),
        y_title: "S(t)".into(),
        kind: Kind::Steps { series: vec![StepSeries { name: "g".into(), points: vec![(0.0, 1.0), (3.0, 0.5)], marks: vec![(4.0, 0.5)] }], y_max: Some(1.0) },
    };
    let s = svg(&c, Theme::Light, 600.0, 300.0);
    assert!(s.contains(r#"fill="none""#) && s.contains("censored at 4"));
    assert!(s.contains(">100%<") && s.contains(">50%<"));
}

#[test]
fn nice_axes() {
    assert_eq!(nice_axis(10.0, 6), (2.0, 10.0));
    assert_eq!(nice_axis(46.0, 6), (10.0, 50.0));
    assert_eq!(nice_axis(0.0, 6), (1.0, 1.0));
}
