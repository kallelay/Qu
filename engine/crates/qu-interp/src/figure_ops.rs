//! `figure_data()`: the curves of a figure as data, without a file between.

use std::sync::Arc;

use crate::plotting::{self, Figure};
use crate::serve_ops::{check_options, flag};
use crate::{arg_get, e, text_arg, EvalError, Interp, Value, R};

const WHO: &str = "figure_data";

fn record(fields: Vec<(&str, Value)>) -> Value {
    Value::Record(Arc::new(fields.into_iter().map(|(k, v)| (k.to_string(), v)).collect()))
}
fn words(s: &str) -> Value {
    Value::Str(s.into())
}
fn numbers(v: Vec<f64>) -> Value {
    Value::Vec(Arc::new(v))
}

/// Everything a program needs to draw the figure's curves again: the data,
/// the looks as they are drawn (a colour from the palette is a colour), the
/// names, and the limits that the axes really have.
pub(crate) fn figure_value(fig: &Figure, svg: bool) -> Value {
    let width = plotting::resolved_width(fig, fig.width);
    let height = plotting::resolved_height(fig, width, fig.height);
    let (_, geometry) = plotting::build_draw_ops_with_geometry(fig, fig.width, fig.height);
    let mut panels = Vec::new();
    let mut all = Vec::new();
    for (at, panel) in fig.panels.iter().enumerate() {
        let curves: Vec<Value> = panel
            .series
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let look = plotting::curve_look(fig, panel, i);
                record(vec![
                    ("panel", Value::Num(at as f64)),
                    ("kind", words(look.kind)),
                    ("x", numbers(s.x.clone())),
                    ("y", numbers(s.y.clone())),
                    ("label", words(s.label.as_deref().unwrap_or(""))),
                    ("color", words(&look.color)),
                    ("alpha", Value::Num(s.alpha.unwrap_or(1.0))),
                    ("width", Value::Num(look.width)),
                    ("dash", numbers(look.dash)),
                    ("marker", words(look.marker)),
                    ("marker_size", Value::Num(look.marker_size)),
                    ("filled", Value::Bool(look.filled)),
                    ("yaxis", words(if panel.is_right_axis(i) { "right" } else { "left" })),
                    ("xaxis", words(if panel.is_top_axis(i) { "top" } else { "bottom" })),
                ])
            })
            .collect();
        all.extend(curves.iter().cloned());
        let text = |t: &Option<String>| words(t.as_deref().unwrap_or(""));
        let geom = geometry.iter().find(|g| g.panel == at);
        let real = |v: f64, log: bool| if log { 10f64.powf(v) } else { v };
        let (xlim, ylim, area) = match geom {
            Some(g) => (
                numbers(vec![real(g.xmin, g.log_x), real(g.xmax, g.log_x)]),
                numbers(vec![real(g.ymin, g.log_y), real(g.ymax, g.log_y)]),
                numbers(vec![g.left, g.top, g.right, g.bottom]),
            ),
            None => (Value::Nothing, Value::Nothing, Value::Nothing),
        };
        // Said, so that a reader knows that the curves are not everything.
        let second = |r: Option<(f64, f64, bool)>| {
            r.map_or(Value::Nothing, |(lo, hi, log)| numbers(vec![real(lo, log), real(hi, log)]))
        };
        let names = |l: &Option<Vec<String>>| Value::List(Arc::new(l.iter().flatten().map(|s| words(s)).collect()));
        let at_ticks = |v: &Option<Vec<f64>>| numbers(v.clone().unwrap_or_default());
        let other = [
            ("boxplot", !panel.boxplots.is_empty()),
            ("raincloud", !panel.raincloud.is_empty()),
            ("spider", panel.spider.is_some()),
            ("heatmap", panel.heatmap.is_some()),
            ("pie", panel.pie.is_some()),
            ("image", panel.image.is_some()),
            ("shapes", !panel.shapes.is_empty()),
            ("notes", !panel.callouts.is_empty()),
            ("inset", panel.inset.is_some()),
            ("axis_break", panel.x_break.is_some() || panel.y_break.is_some()),
        ];
        let other = other.iter().filter(|(_, there)| *there).map(|(name, _)| words(name)).collect();
        panels.push(record(vec![
            ("title", text(&panel.title)),
            ("xlabel", text(&panel.xlabel)),
            ("ylabel", text(&panel.ylabel)),
            ("ylabel2", text(&panel.ylabel2)),
            ("xlabel2", text(&panel.xlabel2)),
            ("xlim", xlim),
            ("ylim", ylim),
            ("ylim2", second(geom.and_then(|g| g.right_range))),
            ("ylog2", Value::Bool(geom.and_then(|g| g.right_range).is_some_and(|r| r.2))),
            ("xlim2", second(geom.and_then(|g| g.top_range))),
            ("xticks", at_ticks(&panel.xtick_positions)),
            ("xticklabels", names(&panel.xtick_labels)),
            ("yticks", at_ticks(&panel.ytick_positions)),
            ("yticklabels", names(&panel.ytick_labels)),
            ("xlog", Value::Bool(geom.map_or(panel.xscale == plotting::Scale::Log, |g| g.log_x))),
            ("ylog", Value::Bool(geom.map_or(panel.yscale == plotting::Scale::Log, |g| g.log_y))),
            ("area", area),
            ("legend", Value::Bool(panel.legend.visible)),
            ("curves", Value::List(Arc::new(curves))),
            ("other", Value::List(Arc::new(other))),
        ]));
    }
    let mut fields = vec![
        ("width", Value::Num(width)),
        ("height", Value::Num(height)),
        ("curves", Value::List(Arc::new(all))),
        ("panels", Value::List(Arc::new(panels))),
    ];
    if svg {
        fields.push(("svg", words(&plotting::render_svg(fig, fig.width, fig.height, false))));
    }
    record(fields)
}

/// `figure_data([path], [svg=false], [all=false])`.
pub fn figure_data(interp: &Interp, args: &[Value], style: &[(String, Value)]) -> R<Value> {
    check_options(WHO, style, &["svg", "all"])?;
    let (svg, all) = (flag(WHO, style, "svg")?, flag(WHO, style, "all")?);
    if arg_get(args, 0).is_some() {
        let path = text_arg(args, 0)?;
        if all {
            return e(format!("{WHO}: a file holds one figure, so all= has nothing to add"));
        }
        let text = crate::qfs::read_to_string(&path).map_err(|err| EvalError { msg: format!("{WHO}: `{path}`: {err}") })?;
        let fig = crate::qufig::from_str(&text).map_err(|msg| EvalError { msg: format!("{WHO}: `{path}`: {msg}") })?;
        return Ok(figure_value(&fig, svg));
    }
    let figures = interp.figures();
    if all {
        return Ok(Value::List(Arc::new(figures.iter().map(|f| figure_value(f, svg)).collect())));
    }
    if interp.figure.is_pristine() {
        return e(format!("{WHO}: nothing is plotted yet"));
    }
    Ok(figure_value(&interp.figure, svg))
}
