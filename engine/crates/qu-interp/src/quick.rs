//! Quick sums: the value of a short expression, for a host that shows the
//! answer while it is still being typed (Qu Studio's prompt and palette).
//!
//! It runs at every key, on the variables of a session. So only what can
//! neither change anything nor take long is computed: numbers, units, small
//! variables, operators and the functions in [`PURE`]. Everything else has no
//! quick value; Enter runs it as before.

use crate::{display_value, e, value_len, Interp, Value, R};
use qu_syntax::{parse, Arg, Expr, Idx, Stmt};

/// Most numbers a variable may hold to take part.
const SMALL: usize = 1000;

/// Functions that only compute, quickly, on the values given.
const PURE: &[&str] = &[
    "sqrt", "cbrt", "exp", "log", "ln", "log2", "log10", "sin", "cos", "tan", "asin", "acos", "atan", "atan2", "sinh",
    "cosh", "tanh", "asinh", "acosh", "atanh", "abs", "sign", "floor", "ceil", "round", "fix", "min", "max", "sum",
    "prod", "mean", "median", "std", "var", "norm", "hypot", "mod", "rem", "gcd", "lcm", "real",
    "imag", "conj", "angle", "erf", "gamma", "len", "length",
];

#[derive(Debug, Clone, PartialEq)]
pub struct Quick {
    /// As Qu prints it.
    pub text: String,
    /// For the clipboard: a plain number with up to 15 digits, where printing
    /// stops after six decimals.
    pub copy: String,
}

impl Interp {
    /// `None` for anything that is not a finished sum. Leaves no trace: no
    /// `ans`, no output, no error.
    pub fn quick_value(&mut self, src: &str) -> Option<Quick> {
        let e = one_expression(src)?;
        let mut plain = &e; // `5` or `-5`: nothing to work out
        while let Expr::Unary { rhs, .. } = plain {
            plain = rhs;
        }
        if matches!(plain, Expr::Int(_) | Expr::Float(_) | Expr::Unit(..)) {
            return None;
        }
        self.hushed = Some(false);
        let v = self.sum_value(&e);
        // What needs a warning (`5 m`: milli or metres?) is not shown as if it
        // were certain; Enter gives the value and the warning.
        if self.hushed.take() == Some(true) {
            return None;
        }
        let v = v?.ok()?;
        let text = display_value(&v);
        let copy = match v {
            Value::Num(n) => digits(n),
            _ => text.clone(),
        };
        Some(Quick { text, copy })
    }

    /// `calculate(text)`: the value of a sum given as text, by the same rules.
    pub(crate) fn calculate(&mut self, src: &str) -> R<Value> {
        let no = |why: &str| e(format!("calculate: `{}` {why}", src.trim()));
        match one_expression(src).map(|e| self.sum_value(&e)) {
            None => no("is not a finished sum"),
            Some(None) => no("has something other than numbers, units, operators and simple functions in it"),
            Some(Some(v)) => v,
        }
    }

    /// `None` for an expression that is not harmless, or has another result
    /// than a few numbers.
    fn sum_value(&mut self, e: &Expr) -> Option<R<Value>> {
        if !self.harmless(e) {
            return None;
        }
        let site = self.last_error_site.take();
        let v = if self.done_at_once(e) { self.eval(e) } else { self.last_error_site = site; return None };
        self.last_error_site = site;
        match v {
            Ok(v) if !small_number(&v) => None,
            v => Some(v),
        }
    }

    /// Whether working out a harmless expression takes no time to speak of.
    /// Small variables can still make large values on the way (a row times a
    /// column, then times itself), and a matrix to a large power is one
    /// multiplication after the other: every operand stays small, and such a
    /// power has no quick value.
    fn done_at_once(&mut self, e: &Expr) -> bool {
        match e {
            Expr::Binary { op, lhs, rhs, .. } => {
                if !self.done_at_once(lhs) || !self.done_at_once(rhs) {
                    return false;
                }
                // An operand that is an error costs nothing: `eval` says it.
                let (Ok(a), Ok(b)) = (self.eval(lhs), self.eval(rhs)) else { return true };
                if value_len(&a) > SMALL || value_len(&b) > SMALL {
                    return false;
                }
                let matrix = matches!(a, Value::Mat(_) | Value::CMat(_));
                !(matrix && matches!(&op[..], "^" | "**") && b.as_num().is_ok_and(|k| k.abs() > 1000.0))
            }
            Expr::Unary { rhs, .. } => self.done_at_once(rhs),
            Expr::Chain { first, links } => self.done_at_once(first) && links.iter().all(|(_, e)| self.done_at_once(e)),
            Expr::Ternary { cond, then, else_ } => [cond, then, else_].into_iter().all(|e| self.done_at_once(e)),
            Expr::InUnit { value, .. } | Expr::Transpose { value, .. } => self.done_at_once(value),
            Expr::Matrix(rows) => rows.iter().flatten().all(|e| self.done_at_once(e)),
            Expr::Index { value, indices } => {
                self.done_at_once(value) && indices.iter().all(|i| matches!(i, Idx::Expr(e) if self.done_at_once(e)))
            }
            Expr::Call { args, .. } => args.iter().all(|a| matches!(a, Arg::Pos(e) if self.done_at_once(e))),
            _ => true,
        }
    }

    fn harmless(&self, e: &Expr) -> bool {
        let ok = |e: &Expr| self.harmless(e);
        match e {
            Expr::Int(_) | Expr::Float(_) | Expr::Imag(_) | Expr::Unit(..) | Expr::Bool(_) => true,
            Expr::Name(n) => self.var_get(n).is_some_and(small_number),
            Expr::Unary { rhs, .. } => ok(rhs),
            Expr::Binary { lhs, rhs, .. } => ok(lhs) && ok(rhs),
            Expr::Chain { first, links } => ok(first) && links.iter().all(|(_, e)| ok(e)),
            Expr::Ternary { cond, then, else_ } => ok(cond) && ok(then) && ok(else_),
            Expr::InUnit { value, .. } | Expr::Transpose { value, .. } => ok(value),
            Expr::Matrix(rows) => rows.iter().flatten().all(ok),
            Expr::Index { value, indices } => ok(value) && indices.iter().all(|i| matches!(i, Idx::Expr(e) if ok(e))),
            // A function of the user's with the same name may do anything.
            Expr::Call { callee, args } => {
                matches!(callee.as_ref(), Expr::Name(f) if PURE.contains(&f.as_str()) && !self.has_user_fn(f) && self.var_get(f).is_none())
                    && args.iter().all(|a| matches!(a, Arg::Pos(e) if ok(e)))
            }
            _ => false,
        }
    }
}

fn one_expression(src: &str) -> Option<Expr> {
    let mut stmts = parse(src).ok()?.stmts.into_iter().filter(|s| !matches!(s, Stmt::SourceLine(_)));
    match (stmts.next(), stmts.next()) {
        (Some(Stmt::Expr(e)), None) => Some(e),
        _ => None,
    }
}

fn small_number(v: &Value) -> bool {
    match v {
        Value::Quantity(inner, _) => small_number(inner),
        Value::Num(_) | Value::Unit(..) | Value::Bool(_) | Value::Complex(_) => true,
        Value::Vec(_) | Value::CVec(_) | Value::Mat(_) => value_len(v) <= SMALL,
        _ => false,
    }
}

/// Up to 15 digits: all that are certain, so `0.1 + 0.2` is `0.3`.
fn digits(n: f64) -> String {
    if n == 0.0 {
        return "0".into(); // also for -0.0
    }
    // A whole number is exact up to 2^53: the copy is the number shown.
    if n.fract() == 0.0 && n.abs() <= 9007199254740992.0 {
        return format!("{n}");
    }
    let n = format!("{n:.14e}").parse().unwrap_or(n);
    if (1e-5..1e15).contains(&n.abs()) { format!("{n}") } else { format!("{n:e}") }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quick(it: &mut Interp, src: &str) -> Option<(String, String)> {
        it.quick_value(src).map(|q| (q.text, q.copy))
    }
    fn text(src: &str) -> Option<String> {
        Interp::new().quick_value(src).map(|q| q.text)
    }

    #[test]
    fn sums_have_a_value() {
        assert_eq!(text("0.93*43").as_deref(), Some("39.99"));
        assert_eq!(text(" 2*(3+4) ").as_deref(), Some("14"));
        assert_eq!(text("-3+5").as_deref(), Some("2"));
        assert_eq!(text("4.7 kohm * 2 mA").as_deref(), Some("9.4 V"));
        assert_eq!(text("sqrt(2)^2").as_deref(), Some("2"));
        assert_eq!(text("mean([1, 2, 6])").as_deref(), Some("3"));
        assert_eq!(text("2 > 1").as_deref(), Some("true"));
    }

    #[test]
    fn the_copy_has_all_digits() {
        let mut it = Interp::new();
        assert_eq!(quick(&mut it, "1/3"), Some(("0.333333".into(), "0.333333333333333".into())));
        assert_eq!(quick(&mut it, "0.1+0.2"), Some(("0.3".into(), "0.3".into())));
        assert_eq!(quick(&mut it, "10^20*3").unwrap().1, "3e20");
        assert_eq!(quick(&mut it, "1/8000000").unwrap().1, "1.25e-7");
        assert_eq!(quick(&mut it, "7-7").unwrap().1, "0");
    }

    #[test]
    fn a_large_whole_number_is_copied_as_it_is_shown() {
        let mut it = Interp::new();
        assert_eq!(quick(&mut it, "1e15+1"), Some(("1000000000000001".into(), "1000000000000001".into())));
        assert_eq!(quick(&mut it, "-0.0*1").unwrap().1, "0");
    }

    #[test]
    fn what_would_take_long_has_no_quick_value() {
        let mut it = Interp::new();
        it.run("m = [2, 1; 1, 2]\nv = linspace(0, 1, 1000)").unwrap();
        for s in ["m^1000000000", "[2,1;1,2]^100000000000", "sum(([v; v]'*[v; v])*([v; v]'*[v; v]))"] {
            let t = std::time::Instant::now();
            assert_eq!(quick(&mut it, s), None, "{s}");
            assert!(t.elapsed().as_secs() < 5, "{s}");
        }
        assert_eq!(quick(&mut it, "m^2").unwrap().0, "[5, 4; 4, 5]");
        assert_eq!(quick(&mut it, "2^100000").unwrap().0, "inf");
    }

    #[test]
    fn unfinished_or_not_a_sum() {
        for s in ["", "0.93*", "2*(3+4", "5", "-5", "5 V", "x = 3", "\"a\"", "nothere*2", "print(1)", "1; 2", "for", "sin", "3 +* 4"] {
            assert_eq!(text(s), None, "{s}");
        }
    }

    #[test]
    fn nothing_that_may_change_something_or_take_long() {
        for s in ["randn(3)", "zeros(9, 9)", "write_text(\"a\", \"b\")", "exec(\"x\")", "sum(1 to 100000000)", "sum([k for k in 1 to 9])"] {
            assert_eq!(text(s), None, "{s}");
        }
        let mut it = Interp::new();
        it.run("function sin(x)\n  global n\n  n = n + 1\n  return 1\nend\nn = 0\nbig = zeros(2000, 1)\nsmall = [1, 2, 3]").unwrap();
        assert_eq!(quick(&mut it, "sin(1)+1"), None);
        assert_eq!(quick(&mut it, "sum(big)"), None);
        assert_eq!(quick(&mut it, "sum(small)*2").unwrap().0, "12");
        assert_eq!(quick(&mut it, "small[1]*2").unwrap().0, "4");
    }

    #[test]
    fn it_leaves_no_trace() {
        let mut it = Interp::new();
        it.run_repl_line("ans = 7").unwrap();
        let printed = it.out.len();
        assert_eq!(quick(&mut it, "ans*2").unwrap().0, "14");
        assert_eq!(quick(&mut it, "[1, 2] * [1, 2, 3]"), None);
        assert_eq!(quick(&mut it, "sqrt(-1)*0").map(|_| ()), Some(()));
        // Milli or metres: not certain, so no answer, until it has been said.
        assert_eq!(quick(&mut it, "5 m * 2"), None);
        assert_eq!(quick(&mut it, "5 mm * 2").unwrap().0, "1 cm");
        assert_eq!(it.out.len(), printed);
        it.run_repl_line("5 m * 2").unwrap();
        assert!(it.out[printed..].contains("MILLI"), "Enter still warns");
        assert_eq!(quick(&mut it, "5 m * 2").unwrap().0, "0.01");
        it.run_repl_line("m means meter").unwrap();
        assert_eq!(quick(&mut it, "5 m * 2").unwrap().0, "10 m");
        it.run_repl_line("ans = 7").unwrap();
        assert_eq!(quick(&mut it, "ans+0").unwrap().0, "7");
    }

    #[test]
    fn calculate_gives_the_value_or_says_why_not() {
        let run = |src: &str| {
            let mut it = Interp::new();
            it.run(src).map(|_| it.out.clone()).map_err(|e| e.msg)
        };
        assert_eq!(run("a = 4\nprint(calculate(\"0.93*43 + a\"))").unwrap(), "43.99\n");
        assert_eq!(run("print(calculate(\"5 V\") / 2)").unwrap(), "2.5 V\n");
        assert_eq!(run("print(calculate(\"2*\", default=none))").unwrap(), "none\n");
        assert!(run("calculate(\"2*\")").unwrap_err().contains("is not a finished sum"));
        assert!(run("calculate(\"exec(\\\"x\\\")\")").unwrap_err().contains("other than numbers"));
        assert!(run("calculate(\"nothere*2\")").unwrap_err().contains("other than numbers"));
        assert_eq!(run("print(calculate(5))").unwrap(), "5\n", "a number is its own value");
    }

    #[test]
    fn every_function_exists() {
        for f in PURE {
            assert!(crate::BUILTIN_NAMES.contains(f), "{f}");
        }
    }
}
