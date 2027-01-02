//! `import pdf`: the v0.4.15 functions (content analysis, compression,
//! images to PDF, watermarks, forms, encryption). The older ones
//! stay in `pdf_call`; both go through `pdf_dispatch`.

use std::sync::Arc;

use super::*;

/// The `pdf.*` functions dispatched here.
pub(crate) const NAMES: &[&str] = &[
    "compress", "content_box", "crop_to_content", "decrypt", "encrypt", "fill_form", "fix_field_names", "fonts",
    "form_fields", "from_html", "from_images", "objects", "page_size", "watermark",
];

fn record(fields: Vec<(&str, Value)>) -> Value {
    Value::Record(Arc::new(fields.into_iter().map(|(k, v)| (k.to_string(), v)).collect()))
}

fn list(items: Vec<Value>) -> Value {
    Value::List(Arc::new(items))
}

fn numbers(xs: &[f64]) -> Value {
    Value::Vec(Arc::new(xs.to_vec()))
}

fn optional<T>(v: Option<T>, wrap: impl FnOnce(T) -> Value) -> Value {
    v.map_or(Value::Nothing, wrap)
}

/// One value of `pdf.fill_form`'s record or dict.
fn pdf_fill_value(v: &Value, field: &str, short: &str) -> R<qu_pdf::FillValue> {
    let wrong = |found: &str| {
        e(format!("{short}: field \"{field}\" takes text, a number, true/false or a list of text, found {found}"))
    };
    match v {
        Value::Str(s) => Ok(qu_pdf::FillValue::Text(s.to_string())),
        Value::Num(_) => Ok(qu_pdf::FillValue::Text(display_value(v))),
        Value::Bool(b) => Ok(qu_pdf::FillValue::Bool(*b)),
        // `[]` clears a multiple selection.
        Value::Vec(xs) if xs.is_empty() => Ok(qu_pdf::FillValue::Many(Vec::new())),
        Value::List(items) => {
            let mut out = Vec::with_capacity(items.len());
            for item in items.iter() {
                match item {
                    Value::Str(s) => out.push(s.to_string()),
                    other => return wrong(&format!("a list holding {}", other.type_name())),
                }
            }
            Ok(qu_pdf::FillValue::Many(out))
        }
        other => wrong(other.type_name()),
    }
}

impl Interp {
    /// `method=` (and, for `"render"` only, `dpi=` and `threshold=`) of
    /// `content_box` and `crop_to_content`.
    fn pdf_content_method(&mut self, style: &[(String, Value)], short: &str) -> R<qu_pdf::ContentMethod> {
        let method = match style_entry(style, "method") {
            None => "objects".to_string(),
            Some((_, v)) => pdf_value_str(v, short, "method=")?,
        };
        match method.as_str() {
            "objects" => {
                for key in ["dpi", "threshold"] {
                    if style_entry(style, key).is_some() {
                        return e(format!("{short}: {key}= only applies with method=\"render\""));
                    }
                }
                Ok(qu_pdf::ContentMethod::Objects)
            }
            "render" => Ok(qu_pdf::ContentMethod::Render {
                dpi: style_num_checked(style, "dpi", 150.0, short)?,
                threshold: style_num_checked(style, "threshold", 0.99, short)?,
            }),
            other => e(format!("{short}: method= is \"objects\" or \"render\", found \"{other}\"")),
        }
    }

    /// Every `pdf.*` call, plus the `out=` keyword of the ones that build a
    /// PDF: the file is written AS WELL, and the returned value is the byte
    /// vector with or without it. (The sandbox refuses such a call before it
    /// gets here, see `check_sandbox`.)
    pub(crate) fn pdf_dispatch(&mut self, f: &str, args: &[Value], style: &[(String, Value)]) -> R<Value> {
        let short = f.rsplit("::").next().unwrap_or(f);
        let out = if PDF_OUT_FUNCTIONS.contains(&short) {
            match style_entry(style, "out") {
                None => None,
                Some((_, Value::Str(p))) if !p.is_empty() => Some(p.clone()),
                Some((_, other)) => {
                    return e(format!("{short}: out= is the path of the file to write, found {}", other.type_name()))
                }
            }
        } else {
            None
        };
        let value = if NAMES.contains(&short) {
            self.pdf_ops_call(f, args, style)?
        } else {
            self.pdf_call(f, args, style)?
        };
        if let Some(path) = out {
            if self.dry_run {
                self.say_skipped(format_args!("writing {path} ({short}, out=)"));
            } else {
                let bytes = self.pdf_bytes(Some(&value), short)?;
                crate::qfs::write(&*path, bytes).map_err(|err| EvalError {
                    msg: format!("{short}: could not write `{path}`: {err}"),
                })?;
            }
        }
        Ok(value)
    }

    /// `from_html(src, [width=, height=, margin=, wait=0, timeout=60, browser=, out=])`.
    /// The second value names the page in what is said about it.
    fn print_page(&mut self, args: &[Value], style: &[(String, Value)]) -> R<(crate::web_print::Printed, String)> {
        use crate::web_print::{Page, Print};
        const WHO: &str = "from_html";
        crate::serve_ops::check_options(WHO, style, &["width", "height", "margin", "wait", "timeout", "browser", "out"])?;
        let Some(Value::Str(src)) = arg_get(args, 0) else {
            return e(format!("{WHO}: takes the path of an .html file, an address, or the HTML text itself"));
        };
        let (page, name) = if src.trim_start_matches('\u{feff}').trim_start().starts_with('<') {
            (Page::Html(src), "the page".to_string())
        } else if src.starts_with("http://") || src.starts_with("https://") {
            (Page::Address(src), src.to_string())
        } else if crate::qfs::path(&**src).is_file() {
            (Page::File(crate::qfs::path(&**src)), src.to_string())
        } else {
            let short: String = src.chars().take(80).collect();
            return e(format!("{WHO}: there is no file `{short}` (HTML text begins with `<`)"));
        };
        let number = |key: &str, default: f64, low: f64, high: f64| -> R<f64> {
            let v = style_num_checked(style, key, default, WHO)?;
            if !(low..=high).contains(&v) {
                return e(format!("{WHO}: {key}= is between {low} and {high}, found {v}"));
            }
            Ok(v)
        };
        let given = |key: &str| style_entry(style, key).is_some();
        let paper = match (given("width"), given("height")) {
            (false, false) => None,
            (true, true) => Some((number("width", 0.0, 5.0, 5000.0)?, number("height", 0.0, 5.0, 5000.0)?)),
            _ => return e(format!("{WHO}: the paper has a width= and a height=, both in mm")),
        };
        // a page of its own size is a figure, and starts at the edge
        let margin = number("margin", if paper.is_some() { 0.0 } else { 10.0 }, 0.0, 1000.0)?;
        let margin_asked = style.iter().any(|(k, _)| k == "margin");
        let (width, height) = paper.unwrap_or((210.0, 297.0));
        if 2.0 * margin >= width.min(height) {
            return e(format!("{WHO}: margin={margin} mm on each side leaves nothing of a page of {width} mm x {height} mm"));
        }
        let browser = match crate::serve_ops::text(WHO, style, "browser")?.as_deref() {
            None | Some("auto") => crate::app_window::Browser::Auto,
            Some(p) if crate::qfs::path(p).is_file() => {
                let real = crate::qfs::path(p);
                crate::app_window::Browser::Program(std::path::absolute(&real).unwrap_or(real))
            }
            Some(p) => return e(format!("{WHO}: browser= is \"auto\" or the path of Edge, Chrome, Chromium or Brave; there is no file `{p}`")),
        };
        let job = Print {
            page,
            browser: &browser,
            paper,
            margin,
            margin_asked,
            wait: number("wait", 0.0, 0.0, 3600.0)?,
            timeout: number("timeout", 60.0, 1.0, 86400.0)?,
        };
        let flag = self.interrupt.clone();
        let stop = move || flag.as_ref().is_some_and(|f| f.load(std::sync::atomic::Ordering::Relaxed));
        let printed = crate::web_print::print(&job, &stop).map_err(|m| EvalError {
            msg: if m == "interrupted" { m } else { format!("{WHO}: {m}") },
        })?;
        Ok((printed, name))
    }

    fn pdf_ops_call(&mut self, f: &str, args: &[Value], style: &[(String, Value)]) -> R<Value> {
        let short = f.rsplit("::").next().unwrap_or(f);
        let fail = |msg: String| EvalError { msg };
        match short {
            "objects" => {
                let bytes = self.pdf_bytes(arg_get(args, 0), short)?;
                let Some(page_v) = arg_get(args, 1).or_else(|| style_entry(style, "page").map(|(_, v)| v)) else {
                    return e(format!("{short}: which page? Pass a page number (numbered from 1)"));
                };
                let page = pdf_one_page(page_v, short)?;
                let o = qu_pdf::page_objects(&bytes, page).map_err(fail)?;
                let rgb = |c: Option<[f64; 3]>| optional(c, |c| numbers(&c));
                let size = |n: Option<i64>| optional(n, |n| Value::Num(n as f64));
                let text = o.text.into_iter().map(|t| {
                    record(vec![
                        ("text", Value::Str(t.text.into())),
                        ("bbox", numbers(&t.bbox)),
                        ("font", Value::Str(t.font.into())),
                        ("size", Value::Num(t.size)),
                        ("visible", Value::Bool(t.visible)),
                    ])
                });
                let images = o.images.iter().map(|i| {
                    record(vec![
                        ("bbox", numbers(&i.bbox)),
                        ("width", size(i.width)),
                        ("height", size(i.height)),
                        ("index", optional(i.index, |n| Value::Num(n as f64))),
                        ("visible", Value::Bool(i.visible)),
                    ])
                });
                let paths = o.paths.iter().map(|p| {
                    record(vec![
                        ("bbox", numbers(&p.bbox)),
                        ("stroke", Value::Bool(p.stroke)),
                        ("fill", Value::Bool(p.fill)),
                        ("stroke_color", rgb(p.stroke_color)),
                        ("fill_color", rgb(p.fill_color)),
                        ("visible", Value::Bool(p.visible)),
                    ])
                });
                let (images, paths) = (images.collect(), paths.collect());
                Ok(record(vec![("text", list(text.collect())), ("images", list(images)), ("paths", list(paths))]))
            }
            "content_box" => {
                let bytes = self.pdf_bytes(arg_get(args, 0), short)?;
                let Some(page_v) = arg_get(args, 1).or_else(|| style_entry(style, "page").map(|(_, v)| v)) else {
                    return e(format!("{short}: which page? Pass a page number (numbered from 1)"));
                };
                let page = pdf_one_page(page_v, short)?;
                let method = self.pdf_content_method(style, short)?;
                let b = qu_pdf::content_box(&bytes, page, method).map_err(fail)?;
                Ok(optional(b, |b| {
                    record(vec![
                        ("x0", Value::Num(b.x0)),
                        ("y0", Value::Num(b.y0)),
                        ("x1", Value::Num(b.x1)),
                        ("y1", Value::Num(b.y1)),
                    ])
                }))
            }
            "crop_to_content" => {
                let bytes = self.pdf_bytes(arg_get(args, 0), short)?;
                let pages = match arg_get(args, 1) {
                    Some(v) => Some(pdf_page_list(v, short)?),
                    None => match style_entry(style, "pages") {
                        Some((_, v)) => Some(pdf_page_list(v, short)?),
                        None => None,
                    },
                };
                let padding = style_num_checked(style, "padding", 0.0, short)?;
                let method = self.pdf_content_method(style, short)?;
                let out = qu_pdf::crop_to_content(&bytes, pages.as_deref(), padding, method).map_err(fail)?;
                self.pdf_deliver(out, None, short)
            }
            "page_size" => {
                let bytes = self.pdf_bytes(arg_get(args, 0), short)?;
                let Some(page_v) = arg_get(args, 1).or_else(|| style_entry(style, "page").map(|(_, v)| v)) else {
                    return e(format!("{short}: which page? Pass a page number (numbered from 1)"));
                };
                let page = pdf_one_page(page_v, short)?;
                let (w, h) = qu_pdf::page_size(&bytes, page).map_err(fail)?;
                Ok(record(vec![("width", Value::Num(w)), ("height", Value::Num(h))]))
            }
            "fonts" => {
                let bytes = self.pdf_bytes(arg_get(args, 0), short)?;
                let rows = qu_pdf::fonts(&bytes).map_err(fail)?;
                Ok(list(
                    rows.into_iter()
                        .map(|r| {
                            record(vec![
                                ("name", Value::Str(r.name.into())),
                                ("type", Value::Str(r.kind.into())),
                                ("embedded", Value::Bool(r.embedded)),
                            ])
                        })
                        .collect(),
                ))
            }
            "compress" => {
                let bytes = self.pdf_bytes(arg_get(args, 0), short)?;
                let out = qu_pdf::compress(&bytes).map_err(fail)?;
                self.pdf_deliver(out, None, short)
            }
            "from_images" => {
                let items: &[Value] = match arg_get(args, 0) {
                    Some(Value::List(items)) => items,
                    // `[]` is an empty numeric vector, not an empty list.
                    Some(Value::Vec(v)) if v.is_empty() => &[],
                    _ => {
                        return e(format!(
                            "{short}: takes a LIST of pictures (paths or Images), e.g. {short}([\"a.png\", \"b.jpg\"])"
                        ))
                    }
                };
                let dpi = style_num_checked(style, "dpi", 150.0, short)?;
                let mut pictures = Vec::with_capacity(items.len());
                for (i, item) in items.iter().enumerate() {
                    pictures.push(self.pdf_picture(item, i + 1, short)?);
                }
                let out = qu_pdf::from_images(&pictures, dpi).map_err(fail)?;
                self.pdf_deliver(out, None, short)
            }
            "from_html" => {
                let (printed, name) = self.print_page(args, style)?;
                for r in printed.remarks.iter().take(5) {
                    self.out.push_str(&format!("  note: {name}: {r}\n"));
                }
                if printed.remarks.len() > 5 {
                    self.out.push_str(&format!("  note: {name}: {} more\n", printed.remarks.len() - 5));
                }
                self.pdf_deliver(printed.pdf, None, short)
            }
            "watermark" => {
                let bytes = self.pdf_bytes(arg_get(args, 0), short)?;
                let Some(text_v) = arg_get(args, 1) else {
                    return e(format!("{short}(src, text): needs the text to stamp"));
                };
                let size = match style_entry(style, "size") {
                    None => None,
                    Some(_) => Some(style_num_checked(style, "size", 0.0, short)?),
                };
                let pages = match style_entry(style, "pages") {
                    Some((_, v)) => Some(pdf_page_list(v, short)?),
                    None => None,
                };
                let color = match style_entry(style, "color") {
                    None => [0.5, 0.5, 0.5],
                    Some((_, Value::Vec(xs))) if xs.len() == 3 && xs.iter().all(|c| (0.0..=1.0).contains(c)) => {
                        [xs[0], xs[1], xs[2]]
                    }
                    Some(_) => return e(format!("{short}: color= is [r, g, b] with each value between 0 and 1")),
                };
                let mark = qu_pdf::Watermark {
                    text: pdf_value_str(text_v, short, "text")?,
                    opacity: style_num_checked(style, "opacity", 0.3, short)?,
                    angle: style_num_checked(style, "angle", 45.0, short)?,
                    size,
                    color,
                };
                let out = qu_pdf::watermark(&bytes, pages.as_deref(), &mark).map_err(fail)?;
                self.pdf_deliver(out, None, short)
            }
            "form_fields" => {
                let bytes = self.pdf_bytes(arg_get(args, 0), short)?;
                let fields = qu_pdf::form_fields(&bytes).map_err(fail)?;
                let strings = |v: Vec<String>| list(v.into_iter().map(|arg0: std::string::String| Value::Str(arg0.into())).collect());
                Ok(list(
                    fields
                        .into_iter()
                        .map(|f| {
                            let value = match f.value {
                                qu_pdf::FormValue::Empty => Value::Nothing,
                                qu_pdf::FormValue::Text(s) => Value::Str(s.into()),
                                qu_pdf::FormValue::Checked(b) => Value::Bool(b),
                                qu_pdf::FormValue::Many(v) => strings(v),
                            };
                            record(vec![
                                ("name", Value::Str(f.name.into())),
                                ("type", Value::Str(f.kind.to_string().into())),
                                ("value", value),
                                ("options", strings(f.options)),
                                ("duplicate", Value::Bool(f.duplicate)),
                            ])
                        })
                        .collect(),
                ))
            }
            "fill_form" => {
                let bytes = self.pdf_bytes(arg_get(args, 0), short)?;
                let pairs: &[(String, Value)] = match arg_get(args, 1) {
                    Some(Value::Record(fields)) => fields,
                    Some(Value::Dict(d)) => d,
                    other => {
                        return e(format!(
                            "{short}(src, values): values is a record or a dict of field names and values, found {}",
                            other.map_or("nothing", Value::type_name)
                        ))
                    }
                };
                let mut values = Vec::with_capacity(pairs.len());
                for (name, v) in pairs {
                    values.push((name.clone(), pdf_fill_value(v, name, short)?));
                }
                let all = match style_entry(style, "all") {
                    None => false,
                    Some((_, Value::Bool(b))) => *b,
                    Some((_, other)) => return e(format!("{short}: all= is true or false, found {}", other.type_name())),
                };
                let out = qu_pdf::fill_form_opts(&bytes, &values, all).map_err(fail)?;
                self.pdf_deliver(out, None, short)
            }
            "fix_field_names" => {
                let bytes = self.pdf_bytes(arg_get(args, 0), short)?;
                let names = match style_entry(style, "names") {
                    None => None,
                    Some((_, Value::List(items))) => {
                        let mut out = Vec::with_capacity(items.len());
                        for item in items.iter() {
                            match item {
                                Value::Str(s) => out.push(s.to_string()),
                                other => {
                                    return e(format!("{short}: names= is a list of text, found a list holding {}", other.type_name()))
                                }
                            }
                        }
                        Some(out)
                    }
                    Some((_, Value::Vec(xs))) if xs.is_empty() => Some(Vec::new()),
                    Some((_, other)) => return e(format!("{short}: names= is a list of text, found {}", other.type_name())),
                };
                let from_labels = match style_entry(style, "from_labels") {
                    None => false,
                    Some((_, Value::Bool(b))) => *b,
                    Some((_, other)) => return e(format!("{short}: from_labels= is true or false, found {}", other.type_name())),
                };
                let source = match (names, from_labels) {
                    (Some(_), true) => return e(format!("{short}: give names= or from_labels=true, not both")),
                    (Some(list), false) => qu_pdf::NameSource::Given(list),
                    (None, true) => qu_pdf::NameSource::FromLabels,
                    (None, false) => qu_pdf::NameSource::Suffix,
                };
                let out = qu_pdf::fix_field_names(&bytes, &source).map_err(fail)?;
                self.pdf_deliver(out, None, short)
            }
            "encrypt" | "decrypt" => {
                let bytes = self.pdf_bytes(arg_get(args, 0), short)?;
                let Some(password_v) = arg_get(args, 1) else {
                    return e(format!("{short}(src, password): needs the password"));
                };
                let password = pdf_value_str(password_v, short, "password")?;
                let out = if short == "encrypt" {
                    let owner = match style_entry(style, "owner") {
                        None => None,
                        Some((_, v)) => Some(pdf_value_str(v, short, "owner=")?),
                    };
                    qu_pdf::encrypt(&bytes, &password, owner.as_deref())
                } else {
                    qu_pdf::decrypt(&bytes, &password)
                }
                .map_err(fail)?;
                self.pdf_deliver(out, None, short)
            }
            other => e(format!("pdf: no such function `{other}`")),
        }
    }

    /// One entry of `pdf.from_images`' list: an `Image`, or an image file
    /// (path or bytes). A JPEG file is embedded as it is; anything else is
    /// decoded to pixels.
    fn pdf_picture(&mut self, item: &Value, number: usize, short: &str) -> R<qu_pdf::PageImage> {
        let pixels = |img: &image::Image| qu_pdf::PageImage::Rgb {
            width: img.width,
            height: img.height,
            rgb: img.pixels.clone(),
        };
        match item {
            Value::Image(img) => Ok(pixels(img)),
            Value::Str(_) | Value::Vec(_) => {
                let data = self.pdf_bytes(Some(item), short)?;
                if data.starts_with(&[0xFF, 0xD8, 0xFF]) {
                    return Ok(qu_pdf::PageImage::Jpeg(data));
                }
                let img = image::decode(&data).map_err(|msg| EvalError { msg: format!("{short}: image {number}: {msg}") })?;
                Ok(pixels(&img))
            }
            other => e(format!(
                "{short}: image {number} is a {} -- the list holds paths or Images",
                other.type_name()
            )),
        }
    }
}
