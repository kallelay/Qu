//! Arrays that carry a unit (`Value::Quantity`), v0.4.31.
//!
//! One rule everywhere: an operation keeps a correct unit or it is an
//! error. Nothing hands back bare numbers that used to be volts.

use super::*;

/// The plain value and its unit, for a tagged scalar or array.
pub(crate) fn split(v: Value) -> (Value, Option<UnitTag>) {
    match v {
        Value::Unit(n, tag) => (Value::Num(n), Some(tag)),
        Value::Quantity(inner, tag) => (*inner, Some(tag)),
        other => (other, None),
    }
}

/// Put a unit on a result. A mask, a bool and anything that is not numeric
/// stays as it is.
pub(crate) fn wrap(v: Value, tag: UnitTag) -> Value {
    match v {
        Value::Num(n) => Value::Unit(n, tag),
        v @ (Value::Vec(_) | Value::Mat(_) | Value::CVec(_) | Value::CMat(_) | Value::Complex(_)) => {
            Value::Quantity(Box::new(v), tag)
        }
        other => other,
    }
}

/// How many kelvin one step of a temperature scale is.
pub(crate) fn kelvin_per_step(scale: TempScale) -> f64 {
    match scale {
        TempScale::Celsius => 1.0,
        TempScale::Fahrenheit => 5.0 / 9.0,
    }
}

/// `f` on every number of a real or complex scalar or array.
fn map_numbers(v: Value, f: &(dyn Fn(f64) -> f64 + Sync)) -> Value {
    let c = |z: &Complex64| Complex64::new(f(z.re), f(z.im));
    match v {
        Value::Num(n) => Value::Num(f(n)),
        Value::Vec(xs) => Value::Vec(Arc::new(xs.iter().map(|&x| f(x)).collect())),
        Value::Mat(m) => Value::Mat(Arc::new(m.map(f))),
        Value::Complex(z) => Value::Complex(c(&z)),
        Value::CVec(zs) => Value::CVec(Arc::new(zs.iter().map(c).collect())),
        Value::CMat(m) => Value::CMat(Arc::new(CMatrix::from_col_major(
            m.rows(),
            m.cols(),
            m.as_slice().iter().map(c).collect(),
        ))),
        other => other,
    }
}

fn is_numeric(v: &Value) -> bool {
    matches!(
        v,
        Value::Num(_)
            | Value::Bool(_)
            | Value::Vec(_)
            | Value::Mat(_)
            | Value::Mask(_)
            | Value::Complex(_)
            | Value::CVec(_)
            | Value::CMat(_)
    )
}

fn is_empty_array(v: &Value) -> bool {
    matches!(v, Value::Vec(x) if x.is_empty())
}

fn kelvin_offset(s: TempScale) -> impl Fn(f64) -> f64 {
    move |x| s.to_kelvin(x)
}

impl Interp {
    /// What one stored number of this unit is worth in SI. 1 except after
    /// `in` (`5 V in mV` stores 5000).
    pub(crate) fn si_factor(&self, tag: &UnitTag) -> f64 {
        match tag {
            UnitTag::Dim(d, Some(sp)) if Some(*sp) != name_for_dim(*d) => self
                .domain_unit(sp)
                .map(|(_, s, _)| s)
                .or_else(|| apply_unit(1.0, sp))
                .unwrap_or(1.0),
            _ => 1.0,
        }
    }

    /// The value rescaled to SI, tagged with the dimension's own name.
    pub(crate) fn to_si(&self, v: Value, tag: UnitTag) -> (Value, UnitTag) {
        match tag {
            UnitTag::Dim(d, _) => {
                let k = self.si_factor(&tag);
                let v = if k == 1.0 { v } else { map_numbers(v, &|x| x * k) };
                (v, UnitTag::Dim(d, name_for_dim(d)))
            }
            t => (v, t),
        }
    }

    /// Numbers in unit `from`, restated in unit `to`.
    pub(crate) fn convert_between(&self, v: Value, from: UnitTag, to: UnitTag) -> R<Value> {
        match (from, to) {
            (UnitTag::Dim(a, _), UnitTag::Dim(b, _)) if a == b => {
                let k = self.si_factor(&from) / self.si_factor(&to);
                Ok(if k == 1.0 { v } else { map_numbers(v, &|x| x * k) })
            }
            (UnitTag::Temp(a), UnitTag::Temp(b)) => Ok(if a == b {
                v
            } else {
                map_numbers(v, &|x| {
                    let k = a.to_kelvin(x);
                    match b {
                        TempScale::Celsius => k - 273.15,
                        TempScale::Fahrenheit => (k - 273.15) * 9.0 / 5.0 + 32.0,
                    }
                })
            }),
            _ => e(format!("cannot use a value in {} as {}", unit_tag_name(&from), unit_tag_name(&to))),
        }
    }

    /// Arithmetic and comparison where at least one side is a unit array,
    /// or a unit scalar meets a plain array.
    pub(crate) fn array_unit_binop(&self, op: &str, a: Value, b: Value) -> R<Value> {
        let (pa, ta) = split(a);
        let (pb, tb) = split(b);
        for p in [&pa, &pb] {
            if !is_numeric(p) {
                let unit = ta.or(tb).map(|t| unit_tag_name(&t)).unwrap_or_default();
                return e(format!(
                    "operator `{op}` cannot combine a value in {unit} and a {}",
                    p.type_name()
                ));
            }
        }
        let compare = matches!(op, "==" | "!=" | "<" | ">" | "<=" | ">=");
        let temp = matches!(ta, Some(UnitTag::Temp(_))) || matches!(tb, Some(UnitTag::Temp(_)));
        if temp {
            return self.array_temp_binop(op, pa, ta, pb, tb);
        }
        // Same dimension, different spelling (`mV` after `in`): work in SI.
        let same_spelling = match (&ta, &tb) {
            (Some(x), Some(y)) => unit_tag_name(x) == unit_tag_name(y),
            _ => false,
        };
        let keep_spelling = match op {
            "+" | "-" => same_spelling,
            _ => compare && same_spelling,
        } || (matches!(op, "*" | ".*") && (ta.is_none() || tb.is_none()))
            || (matches!(op, "/" | "./") && tb.is_none());
        let (mut pa, mut ta, mut pb, mut tb) = (pa, ta, pb, tb);
        if !keep_spelling {
            if let Some(t) = ta {
                let (v, t) = self.to_si(pa, t);
                pa = v;
                ta = Some(t);
            }
            if let Some(t) = tb {
                let (v, t) = self.to_si(pb, t);
                pb = v;
                tb = Some(t);
            }
        }
        // The unit of the answer is decided by the scalar rules, so arrays
        // and scalars cannot disagree. `.*` and `./` are `*` and `/` there.
        let rule_op = match op {
            ".*" => "*",
            "./" => "/",
            other => other,
        };
        let probe = |t: Option<UnitTag>| t.map(|t| Value::Unit(1.0, t)).unwrap_or(Value::Num(1.0));
        let out_tag = match crate::unit_binop(rule_op, probe(ta), probe(tb))? {
            Value::Unit(_, t) => Some(t),
            _ => None,
        };
        let out = self.binop(op, pa, pb)?;
        Ok(match out_tag {
            Some(t) => wrap(out, t),
            None => out,
        })
    }

    /// `base ^ n` where `base` carries a unit: the unit's exponents are
    /// multiplied by `n`, which must therefore be one number and leave them
    /// whole. The base goes to SI first, as for `*`, so the spelling after
    /// `in` does not change the answer.
    pub(crate) fn unit_power(&self, op: &str, base: Value, exponent: Value) -> R<Value> {
        let Value::Num(n) = exponent else {
            return e("the exponent of a quantity must be one number, because the unit depends on it");
        };
        let (plain, tag) = split(base);
        let Some(tag @ UnitTag::Dim(d, _)) = tag else {
            return e(format!("operator `{op}` needs a number raised to the power of a number"));
        };
        let unit = unit_tag_name(&tag);
        if !n.is_finite() {
            return e(format!("the exponent of a quantity in {unit} must be a finite number, got {n}"));
        }
        let mut raised = [0i8; 7];
        for (out, &k) in raised.iter_mut().zip(d.0.iter()) {
            if k == 0 {
                continue;
            }
            let x = k as f64 * n;
            if (x - x.round()).abs() > 1e-9 {
                // A unit with a name can be divided away by a literal; a
                // composed one (`kg m s^-2`) cannot be written as one.
                let fix = match name_for_dim(d) {
                    Some(name) => format!("divide first: (x / (1 {name}))^{n}"),
                    None => "divide by a reference value in the same unit first".to_string(),
                };
                let shown = if unit.contains(' ') || unit.contains('^') { format!("({unit})") } else { unit };
                return e(format!(
                    "x^{n} would need the unit {shown}^{n}, and units have whole powers only -- {fix}"
                ));
            }
            let x = x.round();
            if x < i8::MIN as f64 || x > i8::MAX as f64 {
                return e(format!(
                    "operator `{op}` cannot raise a {unit} quantity to the power {n} -- the derived \
                     dimension's exponent overflows i8. See docs/design/physical-units.md §8."
                ));
            }
            *out = x as i8;
        }
        let (si, _) = self.to_si(plain, tag);
        let out = self.binop(op, si, Value::Num(n))?;
        let dim = Dim(raised);
        Ok(if dim.is_dimensionless() { out } else { wrap(out, UnitTag::Dim(dim, name_for_dim(dim))) })
    }

    /// `hypot(x, y)`: both in the same dimension, and the answer in it.
    fn hypot_with_units(
        &mut self,
        args: Vec<Value>,
        seed: Option<u64>,
        style: Vec<(String, Value)>,
    ) -> R<Value> {
        let tag_of = |a: &Value| match a {
            Value::Unit(_, t) | Value::Quantity(_, t) => Some(*t),
            _ => None,
        };
        let dim = match (tag_of(&args[0]), tag_of(&args[1])) {
            (Some(UnitTag::Dim(x, _)), Some(UnitTag::Dim(y, _))) if x == y => x,
            (Some(UnitTag::Temp(_)), _) | (_, Some(UnitTag::Temp(_))) => {
                return e("hypot: not defined on temperatures");
            }
            _ => {
                let shown: Vec<String> = args.iter().map(display_value).collect();
                return e(format!(
                    "hypot needs both arguments in the same unit (or both plain numbers), got {} -- \
                     write the unit on both, or divide each by a reference, e.g. `hypot(x / (1 V), y / (1 V))`",
                    shown.join(" and ")
                ));
            }
        };
        let args = args
            .into_iter()
            .map(|a| match split(a) {
                (v, Some(t)) => self.to_si(v, t).0,
                (v, None) => v,
            })
            .collect();
        let out = self.call_builtin("hypot", args, seed, style)?;
        Ok(wrap(out, UnitTag::Dim(dim, name_for_dim(dim))))
    }

    fn array_temp_binop(
        &self,
        op: &str,
        pa: Value,
        ta: Option<UnitTag>,
        pb: Value,
        tb: Option<UnitTag>,
    ) -> R<Value> {
        let compare = matches!(op, "==" | "!=" | "<" | ">" | "<=" | ">=");
        let add = matches!(op, "+" | "-");
        let kelvin = dim_for_name("K");
        let refuse = || {
            e(format!(
                "operator `{op}` is not defined on these temperatures -- a temperature can be shifted (+, -), compared, or subtracted from another one"
            ))
        };
        let shift = |t: Value, s: TempScale, delta: Value| -> R<Value> {
            let k = if s == TempScale::Fahrenheit { 9.0 / 5.0 } else { 1.0 };
            let d = map_numbers(delta, &|x| x * k);
            Ok(wrap(self.binop(op, t, d)?, UnitTag::Temp(s)))
        };
        match (ta, tb) {
            (Some(UnitTag::Temp(x)), Some(UnitTag::Temp(y))) if compare || op == "-" => {
                let a = map_numbers(pa, &kelvin_offset(x));
                let b = map_numbers(pb, &kelvin_offset(y));
                self.binop(op, a, b)
            }
            (Some(t @ UnitTag::Temp(_)), None) if add => Ok(wrap(self.binop(op, pa, pb)?, t)),
            (None, Some(t @ UnitTag::Temp(_))) if op == "+" => Ok(wrap(self.binop(op, pa, pb)?, t)),
            (Some(UnitTag::Temp(_)), None) | (None, Some(UnitTag::Temp(_))) if compare => self.binop(op, pa, pb),
            (Some(UnitTag::Temp(s)), Some(UnitTag::Dim(d, _))) if add && Some(d) == kelvin => shift(pa, s, pb),
            (Some(UnitTag::Dim(d, _)), Some(UnitTag::Temp(s))) if op == "+" && Some(d) == kelvin => shift(pb, s, pa),
            _ => refuse(),
        }
    }

    /// `x in mV` on a unit array.
    pub(crate) fn array_in_unit(&self, inner: Value, tag: UnitTag, unit: &str) -> R<Value> {
        // The scalar conversion of "one" gives the target unit and checks it.
        let Value::Unit(_, target) = self.eval_in_unit(Value::Unit(1.0, tag), unit)? else {
            return e(format!("cannot convert to `{unit}`"));
        };
        let out = self.convert_between(inner, tag, target)?;
        Ok(Value::Quantity(Box::new(out), target))
    }

    /// `x[i] = v` / `x[i] += v` where `x` is a unit array.
    pub(crate) fn exec_quantity_index_assign(
        &mut self,
        name: &str,
        indices: &[Idx],
        op: &str,
        rhs: &crate::Expr,
    ) -> R<()> {
        let (rows, cols, len, tag) = match self.var_get(name) {
            Some(Value::Quantity(inner, tag)) => match &**inner {
                Value::Vec(x) => (0, 0, x.len(), *tag),
                Value::CVec(x) => (0, 0, x.len(), *tag),
                Value::Mat(m) => (m.rows(), m.cols(), m.len(), *tag),
                Value::CMat(m) => (m.rows(), m.cols(), m.len(), *tag),
                other => return e(format!("cannot index-assign into `{name}` ({})", other.type_name())),
            },
            _ => return e(format!("`{name}` changed type during index-assignment")),
        };
        let matrix = rows > 0;
        // Flat column-major positions.
        let positions: Vec<usize> = match indices.len() {
            1 if matrix => sel_to_vec(self.resolve_cells(&indices[0], rows, cols)?),
            1 => sel_to_vec(self.resolve_sel(&indices[0], len)?),
            2 if matrix => {
                let rs = sel_to_vec(self.resolve_sel(&indices[0], rows)?);
                let cs = sel_to_vec(self.resolve_sel(&indices[1], cols)?);
                if rs.iter().any(|&r| r >= rows) || cs.iter().any(|&c| c >= cols) {
                    return e(format!("index out of bounds for a {rows}x{cols} matrix"));
                }
                rs.iter().flat_map(|&r| cs.iter().map(move |&c| c * rows + r)).collect()
            }
            n => return e(format!("`{name}` does not take {n} indices")),
        };
        if let Some(&p) = positions.iter().find(|&&p| p >= len) {
            return e(format!("index {p} out of bounds (len {len})"));
        }
        let (value, vtag) = split(self.eval(rhs)?);
        let unit = unit_tag_name(&tag);
        let op = if op == "=" { "" } else { op };
        let scaling = matches!(op, "*" | "/" | ".*" | "./");
        let temp = matches!(tag, UnitTag::Temp(_));
        let value = match (vtag, scaling) {
            (None, true) => value,
            (Some(v), true) => {
                return e(format!(
                    "`{name}[..] {op}=` needs a plain number -- scaling by a value in {} would change the unit of only part of `{name}`",
                    unit_tag_name(&v)
                ))
            }
            // "five degrees warmer"
            (None, false) if temp && !op.is_empty() => value,
            (None, false) => {
                return e(format!(
                    "`{name}` is in {unit}, the new value has no unit -- write it with one, for example `{name}[i] = 5 {unit}`"
                ))
            }
            (Some(v), false) if temp && !op.is_empty() => {
                // a kelvin difference
                match v {
                    UnitTag::Dim(d, _) if Some(d) == dim_for_name("K") => {
                        let k = if tag == UnitTag::Temp(TempScale::Fahrenheit) { 9.0 / 5.0 } else { 1.0 };
                        map_numbers(value, &|x| x * k)
                    }
                    _ => return e(format!("`{name}[..] {op}=` on a temperature needs a number or a kelvin difference")),
                }
            }
            (Some(v), false) => match (v, tag) {
                (UnitTag::Dim(a, _), UnitTag::Dim(b, _)) if a == b => self.convert_between(value, v, tag)?,
                (UnitTag::Temp(_), UnitTag::Temp(_)) => self.convert_between(value, v, tag)?,
                _ => {
                    return e(format!(
                        "`{name}` is in {unit}, the new value is in {} -- they are different quantities",
                        unit_tag_name(&v)
                    ))
                }
            },
        };
        if !op.is_empty() && !matches!(op, "+" | "-") && !scaling {
            return e(format!("`{op}=` is not defined on a value in {unit}"));
        }
        if temp && scaling {
            return e(format!("`{op}=` is not defined on a temperature"));
        }
        // The selected cells of a block are listed row by row, those of one
        // index down the columns, and a matrix on the right is read likewise.
        let down = indices.len() == 1;
        let many = |n: usize| -> R<()> {
            if n == positions.len() {
                Ok(())
            } else {
                e(format!("cannot assign {n} values to {} selected positions", positions.len()))
            }
        };
        let repl: Vec<Complex64> = match &value {
            Value::Num(x) => vec![Complex64::real(*x); positions.len()],
            Value::Complex(z) => vec![*z; positions.len()],
            Value::Vec(v) => {
                many(v.len())?;
                v.iter().map(|&x| Complex64::real(x)).collect()
            }
            Value::CVec(v) => {
                many(v.len())?;
                v.to_vec()
            }
            Value::Mat(m) => {
                many(m.len())?;
                let (r, c) = m.shape();
                let s = m.as_slice();
                match down {
                    true => s.iter().map(|&x| Complex64::real(x)).collect(),
                    false => (0..r).flat_map(|i| (0..c).map(move |j| Complex64::real(s[j * r + i]))).collect(),
                }
            }
            Value::CMat(m) => {
                many(m.len())?;
                let (r, c) = (m.rows(), m.cols());
                let s = m.as_slice();
                match down {
                    true => s.to_vec(),
                    false => (0..r).flat_map(|i| (0..c).map(move |j| s[j * r + i])).collect(),
                }
            }
            other => return e(format!("cannot assign a {} into `{name}`", other.type_name())),
        };
        let combine = |old: Complex64, new: Complex64| -> Complex64 {
            match op {
                "" => new,
                "+" => Complex64::new(old.re + new.re, old.im + new.im),
                "-" => Complex64::new(old.re - new.re, old.im - new.im),
                "*" | ".*" => Complex64::new(old.re * new.re - old.im * new.im, old.re * new.im + old.im * new.re),
                _ => {
                    if old.im == 0.0 && new.im == 0.0 {
                        Complex64::real(old.re / new.re)
                    } else {
                        let d = new.re * new.re + new.im * new.im;
                        Complex64::new(
                            (old.re * new.re + old.im * new.im) / d,
                            (old.im * new.re - old.re * new.im) / d,
                        )
                    }
                }
            }
        };
        let complex_repl = repl.iter().any(|z| z.im != 0.0);
        let Some(Value::Quantity(mut inner, tag)) = self.var_take(name) else {
            return e(format!("`{name}` changed type during index-assignment"));
        };
        let result: R<()> = match &mut *inner {
            Value::Vec(_) | Value::Mat(_) if complex_repl => {
                e(format!("`{name}` is real; it cannot take a complex value"))
            }
            Value::Vec(xs) => {
                let xs = Arc::make_mut(xs);
                for (&p, &z) in positions.iter().zip(&repl) {
                    xs[p] = combine(Complex64::real(xs[p]), z).re;
                }
                Ok(())
            }
            Value::CVec(xs) => {
                let xs = Arc::make_mut(xs);
                for (&p, &z) in positions.iter().zip(&repl) {
                    xs[p] = combine(xs[p], z);
                }
                Ok(())
            }
            Value::Mat(m) => {
                let mut data = m.as_slice().to_vec();
                for (&p, &z) in positions.iter().zip(&repl) {
                    data[p] = combine(Complex64::real(data[p]), z).re;
                }
                *m = Arc::new(Matrix::from_col_major(rows, cols, data));
                Ok(())
            }
            Value::CMat(m) => {
                let mut data = m.as_slice().to_vec();
                for (&p, &z) in positions.iter().zip(&repl) {
                    data[p] = combine(data[p], z);
                }
                *m = Arc::new(CMatrix::from_col_major(rows, cols, data));
                Ok(())
            }
            _ => e(format!("cannot index-assign into `{name}`")),
        };
        self.var_put(name, Value::Quantity(inner, tag));
        result
    }
}

/// A value with a unit going into an array that has none.
pub(crate) fn refuse_unit_into_plain(name: &str, v: &Value) -> R<()> {
    let tag = match v {
        Value::Unit(_, t) | Value::Quantity(_, t) => t,
        _ => return Ok(()),
    };
    let unit = unit_tag_name(tag);
    e(format!(
        "`{name}` has no unit, the new value is in {unit} -- give the array one first, for example `{name} = zeros(n) * 1 {unit}`"
    ))
}

// ---- builtins ----

/// The answer is in the unit of the first argument.
const KEEPS: &[&str] = &[
    "sum", "mean", "median", "first", "last", "abs", "cumsum", "sort", "sorted", "reverse", "take", "drop",
    "rms", "percentile", "quantile", "mode", "flip", "fliplr", "flipud", "unique", "flatten", "reshape",
    "transpose", "head", "tail", "shuffle", "roll", "repeat", "tile", "real", "imag", "conj", "round",
    "floor", "ceil", "trunc", "fix", "nansum", "nanmean", "nanmedian", "nanmin", "nanmax", "cummin",
    "cummax", "circshift", "choice", "norm", "movmean", "movmedian", "trimmean", "array", "copy",
];

/// A spread or a difference. For temperatures it is a plain number of kelvin.
const SPREAD: &[&str] = &["std", "ste", "iqr", "range", "ptp", "mad", "diff", "nanstd"];

/// Every value argument must be the same quantity.
const MERGES: &[&str] = &["union", "intersect", "setdiff", "min", "max", "append", "push", "cat", "vstack", "hstack", "clip", "clamp", "where"];

/// The answer is a count, an index, a flag, a shape or a pure ratio.
const PLAIN_RESULT: &[&str] = &[
    "corr_test",
    "length", "len", "numel", "size", "shape", "type", "typeof", "ndims", "rows", "cols", "isempty", "is_empty",
    "argmax", "argmin", "argsort", "sign", "isnan", "isinf", "isfinite", "any", "all", "nnz", "count",
    "angle", "phase", "arg", "kurtosis", "skewness", "crest_factor", "zscore", "corr", "corrcoef",
    "correlation",
];

/// Drawing: the numbers are drawn, nothing is handed back to compute with.
const DRAWING: &[&str] = &[
    "qqplot",
    "plot", "scatter", "semilogx", "semilogy", "loglog", "bar", "barh", "stem", "stair", "hist", "histogram",
    "area", "errorbar", "fill_between", "pie", "boxplot", "violinplot", "imshow", "heatmap", "surf", "mesh",
    "contour", "contourf", "polar", "line", "axhline", "axvline", "hline", "vline", "xlim", "ylim", "zlim",
    "text", "annotate", "xticks", "yticks", "plot3", "scatter3", "nyquist",
];

/// Functions whose argument must be a pure number (v0.4.48): `sin` of volts
/// has no meaning, and until now it quietly took the number and dropped the
/// unit. Angles are already plain numbers here (`30 deg` is 0.5236, `1 rad`
/// is 1), so they pass; a quantity with a physical dimension does not.
const DIMENSIONLESS_ONLY: &[&str] = &[
    "sin", "cos", "tan", "sec", "csc", "cot", "asin", "acos", "atan", "sinh", "cosh", "tanh", "coth", "sech",
    "csch", "asinh", "acosh", "atanh", "exp", "exp2", "expm1", "log", "ln", "log2", "log10", "log1p", "gamma",
    "lgamma", "erf", "erfc",
];

/// Takes the value as it is, unit and all.
const AWARE: &[&str] = &[
    "print", "println", "disp", "display", "str", "string", "repr", "info", "debug", "warn", "warning",
    "error", "assert", "contains", "indexof", "index_of", "find", "write_data", "save", "save_all",
    "checkpoint", "list", "dict", "record", "set", "tuple", "get", "has_key", "insert", "spawn", "send",
    "isequal", "enumerate", "zip", "assert_close", "assert_equal",
];

/// Reads a frequency or a time as an input, so those units are what it wants.
const READS_FREQUENCY: &[&str] = &["impedance", "multisine", "sine", "chirp", "sweep", "square", "sawtooth", "triangle", "impulse", "pwm"];

fn is_container(v: &Value) -> bool {
    matches!(
        v,
        Value::List(_)
            | Value::Dict(_)
            | Value::Record(_)
            | Value::Channel(_)
            | Value::Queue(_)
            | Value::Fifo(_)
            | Value::LinkedList(_)
            | Value::DoubleBuffer(_)
    )
}

/// A matrix, with its unit if it has one.
pub(crate) fn matrix_and_unit(v: &Value) -> Option<(Arc<Matrix>, Option<UnitTag>)> {
    match v {
        Value::Mat(m) => Some((m.clone(), None)),
        Value::Quantity(inner, tag) => match &**inner {
            Value::Mat(m) => Some((m.clone(), Some(*tag))),
            _ => None,
        },
        _ => None,
    }
}

impl Interp {
    /// The unit of a reduction's answer, given the unit of its input.
    pub(crate) fn reduction_unit(&self, f: &str, out: Value, tag: UnitTag) -> R<Value> {
        let temp = matches!(tag, UnitTag::Temp(_));
        if PLAIN_RESULT.contains(&f) || f == "argmedian" || f == "argquantile" {
            return Ok(out);
        }
        if SPREAD.contains(&f) {
            return Ok(match tag {
                UnitTag::Temp(TempScale::Fahrenheit) => map_numbers(out, &|x| x * 5.0 / 9.0),
                UnitTag::Temp(TempScale::Celsius) => out,
                _ => wrap(out, tag),
            });
        }
        if KEEPS.contains(&f) || MERGES.contains(&f) {
            if temp && matches!(f, "sum" | "cumsum" | "norm" | "abs" | "nansum") {
                return e(format!("{f}: not defined on temperatures"));
            }
            // Never double-wrap.
            return Ok(match out {
                v @ (Value::Quantity(..) | Value::Unit(..)) => v,
                v => wrap(v, tag),
            });
        }
        if f == "var" || f == "variance" {
            let UnitTag::Dim(d, _) = tag else {
                return e(format!("{f}: not defined on temperatures -- use std"));
            };
            let k = self.si_factor(&tag);
            let squared = d
                .mul(d)
                .ok_or_else(|| EvalError { msg: format!("{f}: cannot square {}", unit_tag_name(&tag)) })?;
            return Ok(wrap(map_numbers(out, &|x| x * k * k), UnitTag::Dim(squared, name_for_dim(squared))));
        }
        e(refusal(f, &tag))
    }

    /// Run a builtin that was handed a value with a unit.
    ///
    /// The builtin itself works on plain numbers. This decides what unit
    /// the answer has, and refuses where there is no correct one.
    pub(crate) fn call_builtin_with_units(
        &mut self,
        f: &str,
        args: Vec<Value>,
        seed: Option<u64>,
        style: Vec<(String, Value)>,
    ) -> R<Value> {
        if DIMENSIONLESS_ONLY.contains(&f) {
            for a in &args {
                if let Value::Unit(_, t) | Value::Quantity(_, t) = a {
                    if !matches!(t, UnitTag::Dim(d, _) if d.is_dimensionless()) {
                        return e(dimensionless_refusal(f, a, t));
                    }
                }
            }
        }
        if f == "atan2" && args.iter().any(|a| matches!(a, Value::Unit(..) | Value::Quantity(..))) {
            let tag_of = |a: &Value| match a {
                Value::Unit(_, t) | Value::Quantity(_, t) => Some(*t),
                _ => None,
            };
            let same = match (args.first().and_then(tag_of), args.get(1).and_then(tag_of)) {
                (Some(x), Some(y)) => x == y,
                _ => false,
            };
            if !same {
                let shown: Vec<String> = args.iter().map(display_value).collect();
                return e(format!(
                    "atan2 needs both arguments in the same unit (or both plain numbers), got {} -- divide both by a reference in the same unit, e.g. `atan2(y / (1 V), x / (1 V))`",
                    shown.join(" and ")
                ));
            }
        }
        if f == "hypot" && args.len() == 2 && args.iter().any(|a| matches!(a, Value::Unit(..) | Value::Quantity(..))) {
            return self.hypot_with_units(args, seed, style);
        }
        // `sqrt` of a single value keeps the unit when the result has one:
        // `sqrt(4 V*V)` is `2 V`. An odd exponent would need a half-power
        // unit, which the integer dimension system cannot hold; that case
        // stays what it always was (the plain number, see physical-units.md).
        if f == "sqrt" && args.len() == 1 {
            if let Value::Unit(n, tag @ UnitTag::Dim(..)) = &args[0] {
                let (si, tag) = self.to_si(Value::Num(*n), *tag);
                if let (Value::Num(x), UnitTag::Dim(d, _)) = (si, tag) {
                    if d.0.iter().all(|k| k % 2 == 0) {
                        let mut half = d.0;
                        for k in half.iter_mut() {
                            *k /= 2;
                        }
                        let h = Dim(half);
                        return Ok(Value::Unit(x.sqrt(), UnitTag::Dim(h, name_for_dim(h))));
                    }
                }
            }
        }
        let has_array = args.iter().any(|a| matches!(a, Value::Quantity(..)));
        if !has_array {
            // Unit scalars: only the few reductions and selections change
            // here; every other builtin reads them as it always did.
            let scalar_rule = matches!(f, "abs" | "sum" | "mean" | "median" | "min" | "max" | "append" | "push")
                && args.iter().any(|a| matches!(a, Value::Unit(..)));
            if !scalar_rule {
                return self.call_builtin(f, args, seed, style);
            }
        }
        // These hand the values with their unit to a function.
        let to_a_function = f == "bootstrap" || f == "kstest" && crate::collections::is_callable_arg(self, args.get(1));
        if AWARE.contains(&f) || to_a_function || args.first().is_some_and(is_container) {
            return self.call_builtin(f, args, seed, style);
        }
        let first_tag = args.iter().find_map(|a| match a {
            Value::Quantity(_, t) | Value::Unit(_, t) => Some(*t),
            _ => None,
        });
        let Some(tag) = first_tag else {
            return self.call_builtin(f, args, seed, style);
        };

        if MERGES.contains(&f) {
            return self.call_merging(f, args, seed, style);
        }
        // Both sides must be the same quantity, the answer is a flag or a place.
        if f == "isin" || f == "searchsorted" {
            return self.call_merging(f, args, seed, style).map(|v| split(v).0);
        }
        if crate::tally_ops::WITH_UNIT.contains(&f) {
            return self.tally_with_unit(f, args, seed, style);
        }
        if crate::hypothesis::WITH_UNIT.contains(&f) {
            return self.test_with_unit(f, args, tag, seed, style);
        }
        let strip = |args: Vec<Value>| -> Vec<Value> { args.into_iter().map(|a| split(a).0).collect() };
        if PLAIN_RESULT.contains(&f) || DRAWING.contains(&f) {
            return self.call_builtin(f, strip(args), seed, style);
        }
        if READS_FREQUENCY.contains(&f) {
            // Generators check their own scalar arguments; arrays are
            // checked here.
            for (i, a) in args.iter().enumerate() {
                if let Value::Quantity(_, t) = a {
                    let ok = matches!(t, UnitTag::Dim(d, _) if Some(*d) == dim_for_name("Hz"))
                        || (f == "pwm" && i == 0)
                        || (f == "multisine" && i == 1);
                    if !ok {
                        return e(format!("{f}: argument {} is in {}, expected a frequency", i + 1, unit_tag_name(t)));
                    }
                }
            }
            let amps = match (f, args.get(1)) {
                ("multisine", Some(Value::Quantity(_, t))) => Some(unit_tag_name(t)),
                _ => None,
            };
            let args = args
                .into_iter()
                .map(|a| match a {
                    Value::Quantity(inner, t) => self.to_si(*inner, t).0,
                    other => other,
                })
                .collect();
            let out = self.call_builtin(f, args, seed, style)?;
            return Ok(match amps {
                Some(u) => with_sample_unit(out, u),
                None => out,
            });
        }
        if f == "signal" || f == "Signal" {
            // A signal keeps the unit of its samples in its own metadata.
            let sample = match args.first() {
                Some(Value::Quantity(_, t)) => Some(unit_tag_name(t)),
                _ => None,
            };
            let out = self.call_builtin(f, strip(args), seed, style)?;
            return Ok(match sample {
                Some(u) => with_sample_unit(out, u),
                None => out,
            });
        }
        if SPREAD.contains(&f) || KEEPS.contains(&f) || f == "var" || f == "variance" {
            if matches!(tag, UnitTag::Temp(_)) && matches!(f, "sum" | "cumsum" | "norm" | "abs" | "nansum") {
                return e(format!("{f}: not defined on temperatures"));
            }
            let out = self.call_builtin(f, strip(args), seed, style)?;
            return self.reduction_unit(f, out, tag);
        }
        e(refusal(f, &tag))
    }

    /// `ttest` and the others: all values in one unit, and the means, the
    /// difference and its limits have it, too.
    fn test_with_unit(&mut self, f: &str, args: Vec<Value>, tag: UnitTag, seed: Option<u64>, mut style: Vec<(String, Value)>) -> R<Value> {
        let unit = unit_tag_name(&tag);
        let mut plain = Vec::with_capacity(args.len());
        for (i, a) in args.into_iter().enumerate() {
            let (v, t) = split(a);
            let Some(t) = t else {
                return e(format!("{f}: argument {} has no unit but the others are in {unit} -- write the unit on it", i + 1));
            };
            plain.push(self.convert_between(v, t, tag).map_err(|_| EvalError {
                msg: format!("{f}: cannot compare {unit} with {}", unit_tag_name(&t)),
            })?);
        }
        for (key, v) in style.iter_mut().filter(|(k, _)| k == "mu") {
            let (n, t) = split(v.clone());
            *v = match t {
                Some(t) => self.convert_between(n, t, tag).map_err(|_| EvalError {
                    msg: format!("{f}: {key}= is in {}, the values are in {unit}", unit_tag_name(&t)),
                })?,
                None if matches!(n, Value::Num(z) if z == 0.0) && !matches!(tag, UnitTag::Temp(_)) => n,
                None => return e(format!("{f}: {key}= has no unit, the values are in {unit} -- write the unit on it")),
            };
        }
        // A difference of temperatures is a plain number of kelvin.
        let kelvin = if let UnitTag::Temp(s) = tag { Some(kelvin_per_step(s)) } else { None };
        let fields = match self.call_builtin(f, plain, seed, style)? {
            Value::Record(fields) => fields,
            // `compare_groups`: the columns of a table are plain numbers, so
            // the unit has a column of its own.
            Value::Table(t) => {
                let mut columns: Vec<(String, Column)> = Vec::new();
                for name in t.column_names() {
                    let column = t.col(name).cloned().unwrap_or(Column::Num(Vec::new().into()));
                    columns.push((name.to_string(), match (column, kelvin) {
                        (Column::Num(v), Some(k)) if name != "p" => Column::Num(v.iter().map(|x| x * k).collect()),
                        (column, _) => column,
                    }));
                }
                let shown = if kelvin.is_some() { "K".to_string() } else { unit.to_string() };
                let p = columns.pop();
                columns.push(("unit".into(), Column::Str(vec![shown; t.nrows()])));
                columns.extend(p);
                return Ok(Value::Table(Arc::new(Table::from_columns(columns).map_err(|msg| EvalError { msg })?)));
            }
            _ => return e(refusal(f, &tag)),
        };
        let of_a_difference = fields.iter().any(|(k, _)| k == "difference");
        let named = fields.iter().map(|(k, v)| {
            let has = crate::hypothesis::UNIT_FIELDS.contains(&k.as_str());
            let gap = matches!(k.as_str(), "difference" | "spreads") || (of_a_difference && matches!(k.as_str(), "low" | "high"));
            let v = match (kelvin, v) {
                (Some(by), Value::Num(x)) if has && gap => return (k.clone(), Value::Num(x * by)),
                (Some(by), Value::Vec(x)) if has && gap => return (k.clone(), Value::Vec(Arc::new(x.iter().map(|x| x * by).collect()))),
                _ => v.clone(),
            };
            (k.clone(), if has { wrap(v, tag) } else { v })
        });
        Ok(Value::Record(Arc::new(named.collect())))
    }

    /// `min`, `max`, `append`, `clip` and friends: all values are one
    /// quantity, converted to the first one's unit.
    fn call_merging(
        &mut self,
        f: &str,
        args: Vec<Value>,
        seed: Option<u64>,
        style: Vec<(String, Value)>,
    ) -> R<Value> {
        let Some(tag) = args.iter().find_map(|a| match a {
            Value::Quantity(_, t) | Value::Unit(_, t) => Some(*t),
            _ => None,
        }) else {
            return self.call_builtin(f, args, seed, style);
        };
        let unit = unit_tag_name(&tag);
        let mut plain = Vec::with_capacity(args.len());
        for (i, a) in args.into_iter().enumerate() {
            let (v, t) = split(a);
            match t {
                Some(t) => plain.push(self.convert_between(v, t, tag).map_err(|_| EvalError {
                    msg: format!("{f}: cannot mix {unit} and {}", unit_tag_name(&t)),
                })?),
                // `append([], 1 V)` starts a unit array.
                None if is_empty_array(&v) => plain.push(v),
                // the mask of `where` and the dimension of `cat` are not values
                None if (f == "where" || f == "cat") && i == 0 => plain.push(v),
                None if matches!(v, Value::Bool(_) | Value::Str(_) | Value::Nothing) => plain.push(v),
                None => {
                    return e(format!(
                        "{f}: argument {} has no unit but the others are in {unit} -- write the unit on it",
                        i + 1
                    ))
                }
            }
        }
        let out = self.call_builtin(f, plain, seed, style)?;
        Ok(match out {
            v @ (Value::Quantity(..) | Value::Unit(..)) => v,
            v => wrap(v, tag),
        })
    }
}

fn dimensionless_refusal(f: &str, v: &Value, tag: &UnitTag) -> String {
    let unit = unit_tag_name(tag);
    let fix = match tag {
        UnitTag::Temp(_) => format!("subtract a reference, e.g. `x - 0 {unit}`"),
        _ => format!("divide by a reference, e.g. `x / (1 {unit})`"),
    };
    format!("{f} needs a dimensionless or angle value, got {}; {fix}", display_value(v))
}

pub(crate) fn refusal(f: &str, tag: &UnitTag) -> String {
    let unit = unit_tag_name(tag);
    let fix = match tag {
        UnitTag::Temp(_) => "`x - 0 degC` gives plain numbers".to_string(),
        _ => format!("`x / (1 {unit})` gives plain numbers"),
    };
    format!("{f}: not defined for an array in {unit} -- it could not keep the unit. If you want the numbers alone: {fix}")
}

/// Record `unit` as the sample unit of a signal.
pub(crate) fn with_sample_unit(v: Value, unit: String) -> Value {
    match v {
        Value::Signal(xs, fs, meta) => {
            let mut m = (*meta).clone();
            m.unit = Some(unit);
            Value::Signal(xs, fs, Arc::new(m))
        }
        other => other,
    }
}
