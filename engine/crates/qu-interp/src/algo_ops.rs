//! Combinatorics and functional basics (v0.4.23): `permutations`,
//! `combinations`, `powerset`, `cartesian`, `n_permutations`,
//! `combinatorics_limit`, `flat_map`, and the function-making trio
//! `compose`, `partial`, `memoize` (with `cache_clear` / `cache_info`).
//!
//! Design, per the standing rule (easy + powerful + customizable):
//!
//!  * easy: `permutations(xs)`, `combinations(xs, 2)`, `compose(f, g)`.
//!  * powerful: `k` for partial orderings, `first=n` for just the start of a
//!    huge enumeration (there is no lazy sequence type yet), `max=` to raise
//!    the explosion guard.
//!  * customizable: any function value (lambda, user function, builtin) is
//!    accepted wherever a function is; the guard's default is a visible
//!    script-level setting, `combinatorics_limit(n)`.
//!
//! Elements are chosen by POSITION, never by value: `permutations([1, 1])`
//! has two results, because the two ones are different slots. Results come
//! out in lexicographic order of input positions. A numeric vector in gives
//! numeric vector rows out (so `sum(row)` works); anything else gives list
//! rows with the elements untouched.

use crate::collections::{callable_arg, is_callable_arg};
use crate::{arg_get, collection_elems, e, style_entry, EvalError, FuncValue, Interp, Value, R};
use std::collections::HashMap;
use std::sync::Arc;

pub const NAMES: &[&str] = &[
    "cache_clear", "cache_info", "cartesian", "combinations", "combinatorics_limit", "compose",
    "flat_map", "memoize", "n_permutations", "partial", "permutations", "powerset",
];

/// Default for the explosion guard: more results than this is an error.
pub const DEFAULT_LIMIT: u128 = 10_000_000;

/// A function value with no source body.
#[derive(Clone)]
pub(crate) enum NativeFn {
    /// Right-to-left composition: the last function is applied first.
    Compose(Vec<Value>),
    /// `partial(f, a, b)`: the bound arguments go in front of the call's own.
    Partial(Value, Vec<Value>),
    /// `memoize(f)`: results cached by argument value.
    Memo { f: Value, cache: HashMap<String, Value>, hits: u64, misses: u64, uncached: u64 },
}

pub(crate) fn call(interp: &mut Interp, f: &str, args: &[Value], style: &[(String, Value)]) -> R<Value> {
    match f {
        "permutations" => permutations(interp, args, style),
        "combinations" => combinations(interp, args, style),
        "powerset" => powerset(interp, args, style),
        "cartesian" => cartesian(interp, args, style),
        "n_permutations" => n_permutations(args),
        "combinatorics_limit" => combinatorics_limit(interp, args),
        "flat_map" => flat_map(interp, args),
        "compose" => compose(interp, args),
        "partial" => partial(interp, args),
        "memoize" => memoize(interp, args),
        "cache_clear" | "cache_info" => cache_op(interp, f, args),
        _ => e(format!("{f}: not an algo builtin")),
    }
}

// ---------------------------------------------------------------- arguments

fn int_arg(f: &str, what: &str, v: &Value) -> R<u64> {
    match v {
        Value::Num(x) if x.is_finite() && x.fract() == 0.0 && *x >= 0.0 && *x <= 9.0e15 => Ok(*x as u64),
        Value::Num(x) => e(format!("{f}: {what} must be a non-negative integer, got {x}")),
        other => e(format!("{f}: {what} must be a number, found {}", other.type_name())),
    }
}

/// Elements of one collection argument, remembering whether it was numeric.
enum Src {
    Nums(Vec<f64>),
    Vals(Vec<Value>),
}

impl Src {
    fn load(f: &str, what: &str, v: &Value) -> R<Src> {
        match v {
            Value::Vec(xs) => Ok(Src::Nums(xs.to_vec())),
            other => match collection_elems(other) {
                Ok(items) => Ok(Src::Vals(items)),
                Err(err) => e(format!("{f}: {what} must be a list or vector -- {}", err.msg)),
            },
        }
    }
    fn len(&self) -> usize {
        match self {
            Src::Nums(x) => x.len(),
            Src::Vals(x) => x.len(),
        }
    }
    fn row(&self, idx: &[usize]) -> Value {
        match self {
            Src::Nums(x) => Value::Vec(Arc::new(idx.iter().map(|&i| x[i]).collect())),
            Src::Vals(x) => Value::List(Arc::new(idx.iter().map(|&i| x[i].clone()).collect())),
        }
    }
}

struct Opts {
    max: u128,
    first: Option<u128>,
}

fn opts(interp: &Interp, f: &str, style: &[(String, Value)]) -> R<Opts> {
    let max = match style_entry(style, "max") {
        None => interp.comb_limit,
        Some((_, Value::Num(x))) if *x == f64::INFINITY => u128::MAX,
        Some((_, v)) => {
            let n = int_arg(f, "max", v)?;
            if n == 0 {
                return e(format!("{f}: max must be at least 1 (use max=inf to switch the guard off)"));
            }
            n as u128
        }
    };
    let first = match style_entry(style, "first") {
        None => None,
        Some((_, v)) => Some(int_arg(f, "first", v)? as u128),
    };
    Ok(Opts { max, first })
}

fn show_count(n: u128) -> String {
    if n == u128::MAX {
        "more than 3.4e38".to_string()
    } else {
        n.to_string()
    }
}

/// The guard: refuse before generating anything when the answer is too big.
fn guard(f: &str, noun: &str, count: u128, o: &Opts, hint: &str) -> R<u128> {
    let wanted = match o.first {
        Some(k) => count.min(k),
        None => count,
    };
    if wanted > o.max {
        return e(format!(
            "{f}: this would make {} {noun}, over the limit of {}. Raise it with max=N \
             (or max=inf), set a new default with combinatorics_limit(N), take only the \
             start with first=N{hint}",
            show_count(count),
            show_count(o.max)
        ));
    }
    Ok(wanted)
}

fn collect(wanted: u128, gen: impl FnOnce(&mut dyn FnMut(&[usize]) -> bool), src: &Src) -> Value {
    let mut out: Vec<Value> = Vec::with_capacity(wanted.min(1 << 16) as usize);
    let cap = wanted;
    let mut n: u128 = 0;
    if cap > 0 {
        gen(&mut |idx| {
            out.push(src.row(idx));
            n += 1;
            n < cap
        });
    }
    Value::List(Arc::new(out))
}

// ------------------------------------------------------------------- counts

fn perm_count(n: u64, k: u64) -> u128 {
    let mut r: u128 = 1;
    for i in 0..k {
        match r.checked_mul((n - i) as u128) {
            Some(x) => r = x,
            None => return u128::MAX,
        }
    }
    r
}

fn comb_count(n: u64, k: u64) -> u128 {
    let k = k.min(n - k) as u128;
    let n = n as u128;
    let mut r: u128 = 1;
    for i in 1..=k {
        match r.checked_mul(n - k + i) {
            Some(x) => r = x / i,
            None => return u128::MAX,
        }
    }
    r
}

// -------------------------------------------------------------- generators

/// k-permutations of positions 0..n, lexicographic.
fn gen_perms(n: usize, k: usize, emit: &mut dyn FnMut(&[usize]) -> bool) {
    if k == 0 {
        emit(&[]);
        return;
    }
    let mut cur: Vec<usize> = Vec::with_capacity(k);
    let mut used = vec![false; n];
    let mut next = vec![0usize; k];
    let mut d = 0usize;
    loop {
        let mut i = next[d];
        while i < n && used[i] {
            i += 1;
        }
        if i < n {
            next[d] = i + 1;
            used[i] = true;
            cur.push(i);
            if d + 1 == k {
                if !emit(&cur) {
                    return;
                }
                cur.pop();
                used[i] = false;
            } else {
                d += 1;
                next[d] = 0;
            }
        } else {
            if d == 0 {
                return;
            }
            d -= 1;
            let last = cur.pop().expect("depth > 0");
            used[last] = false;
        }
    }
}

/// k-subsets of positions 0..n, lexicographic.
fn gen_combs(n: usize, k: usize, emit: &mut dyn FnMut(&[usize]) -> bool) {
    if k > n {
        return;
    }
    if k == 0 {
        emit(&[]);
        return;
    }
    let mut idx: Vec<usize> = (0..k).collect();
    loop {
        if !emit(&idx) {
            return;
        }
        let mut i = k;
        loop {
            if i == 0 {
                return;
            }
            i -= 1;
            if idx[i] != i + n - k {
                break;
            }
            if i == 0 {
                return;
            }
        }
        idx[i] += 1;
        for j in i + 1..k {
            idx[j] = idx[j - 1] + 1;
        }
    }
}

// ---------------------------------------------------------------- builtins

fn pick_k(f: &str, args: &[Value], style: &[(String, Value)], n: usize, required: bool) -> R<usize> {
    let given = match (arg_get(args, 1), style_entry(style, "k")) {
        (Some(_), Some(_)) => return e(format!("{f}: k was given twice (positionally and as k=)")),
        (Some(v), None) => Some(v),
        (None, Some((_, v))) => Some(v),
        (None, None) => None,
    };
    match given {
        None if required => e(format!("{f}(xs, k) needs k, the size of each combination")),
        None => Ok(n),
        Some(v) => {
            let k = int_arg(f, "k", v)?;
            if k > n as u64 {
                return e(format!(
                    "{f}: k = {k} is larger than the number of elements ({n})"
                ));
            }
            Ok(k as usize)
        }
    }
}

fn need_xs<'a>(f: &str, sig: &str, args: &'a [Value]) -> R<&'a Value> {
    match arg_get(args, 0) {
        Some(v) => Ok(v),
        None => e(format!("{f}: missing argument 1 of {sig}")),
    }
}

fn permutations(interp: &mut Interp, args: &[Value], style: &[(String, Value)]) -> R<Value> {
    let f = "permutations";
    let src = Src::load(f, "xs", need_xs(f, "permutations(xs, [k])", args)?)?;
    let o = opts(interp, f, style)?;
    let n = src.len();
    let k = pick_k(f, args, style, n, false)?;
    let count = perm_count(n as u64, k as u64);
    let hint = format!(", or count them with n_permutations({n}, {k})");
    let wanted = guard(f, "orderings", count, &o, &hint)?;
    Ok(collect(wanted, |emit| gen_perms(n, k, emit), &src))
}

fn combinations(interp: &mut Interp, args: &[Value], style: &[(String, Value)]) -> R<Value> {
    let f = "combinations";
    let src = Src::load(f, "xs", need_xs(f, "combinations(xs, k)", args)?)?;
    let o = opts(interp, f, style)?;
    let n = src.len();
    let k = pick_k(f, args, style, n, true)?;
    let count = comb_count(n as u64, k as u64);
    let hint = format!(", or count them with nchoosek({n}, {k})");
    let wanted = guard(f, "combinations", count, &o, &hint)?;
    Ok(collect(wanted, |emit| gen_combs(n, k, emit), &src))
}

fn powerset(interp: &mut Interp, args: &[Value], style: &[(String, Value)]) -> R<Value> {
    let f = "powerset";
    let src = Src::load(f, "xs", need_xs(f, "powerset(xs)", args)?)?;
    let o = opts(interp, f, style)?;
    let n = src.len();
    let count = if n >= 127 { u128::MAX } else { 1u128 << n };
    let wanted = guard(f, "subsets", count, &o, ", or count them as 2^n")?;
    Ok(collect(
        wanted,
        |emit| {
            for size in 0..=n {
                let mut go = true;
                gen_combs(n, size, &mut |idx| {
                    go = emit(idx);
                    go
                });
                if !go {
                    return;
                }
            }
        },
        &src,
    ))
}

fn cartesian(interp: &mut Interp, args: &[Value], style: &[(String, Value)]) -> R<Value> {
    let f = "cartesian";
    if args.is_empty() {
        return e("cartesian(a, b, ...) needs at least one list or vector");
    }
    let mut cols: Vec<Src> = Vec::with_capacity(args.len());
    for (i, a) in args.iter().enumerate() {
        let _ = arg_get(args, i);
        cols.push(Src::load(f, &format!("argument {}", i + 1), a)?);
    }
    let o = opts(interp, f, style)?;
    let count = cols.iter().fold(1u128, |acc, c| acc.checked_mul(c.len() as u128).unwrap_or(u128::MAX));
    let count = if cols.iter().any(|c| c.len() == 0) { 0 } else { count };
    let wanted = guard(f, "combinations", count, &o, "")?;
    let all_num = cols.iter().all(|c| matches!(c, Src::Nums(_)));
    let mut out: Vec<Value> = Vec::with_capacity(wanted.min(1 << 16) as usize);
    if wanted > 0 {
        let lens: Vec<usize> = cols.iter().map(Src::len).collect();
        let mut idx = vec![0usize; cols.len()];
        let mut made: u128 = 0;
        loop {
            if all_num {
                out.push(Value::Vec(Arc::new(
                    idx.iter()
                        .zip(&cols)
                        .map(|(&i, c)| match c {
                            Src::Nums(x) => x[i],
                            Src::Vals(_) => unreachable!(),
                        })
                        .collect(),
                )));
            } else {
                out.push(Value::List(Arc::new(
                    idx.iter()
                        .zip(&cols)
                        .map(|(&i, c)| match c {
                            Src::Nums(x) => Value::Num(x[i]),
                            Src::Vals(x) => x[i].clone(),
                        })
                        .collect(),
                )));
            }
            made += 1;
            if made >= wanted {
                break;
            }
            // odometer: the last argument varies fastest
            let mut d = idx.len();
            loop {
                if d == 0 {
                    break;
                }
                d -= 1;
                idx[d] += 1;
                if idx[d] < lens[d] {
                    break;
                }
                idx[d] = 0;
            }
        }
    }
    Ok(Value::List(Arc::new(out)))
}

fn n_permutations(args: &[Value]) -> R<Value> {
    let f = "n_permutations";
    let n = int_arg(f, "n", need_xs(f, "n_permutations(n, [k])", args)?)?;
    let k = match arg_get(args, 1) {
        Some(v) => int_arg(f, "k", v)?,
        None => n,
    };
    if k > n {
        return e(format!("{f}: k = {k} is larger than n = {n}"));
    }
    let c = perm_count(n, k);
    if c > (1u128 << 53) {
        return e(format!(
            "{f}: P({n}, {k}) is beyond 2^53 and not exactly representable"
        ));
    }
    Ok(Value::Num(c as f64))
}

fn combinatorics_limit(interp: &mut Interp, args: &[Value]) -> R<Value> {
    let f = "combinatorics_limit";
    let old = interp.comb_limit;
    let show = |n: u128| if n == u128::MAX { f64::INFINITY } else { n as f64 };
    if let Some(v) = arg_get(args, 0) {
        interp.comb_limit = match v {
            Value::Num(x) if *x == f64::INFINITY => u128::MAX,
            other => {
                let n = int_arg(f, "limit", other)?;
                if n == 0 {
                    return e(format!("{f}: the limit must be at least 1 (inf switches the guard off)"));
                }
                n as u128
            }
        };
    }
    Ok(Value::Num(show(old)))
}

// --------------------------------------------------------- function values

/// Which of two arguments is the function. `(xs, f)` is canonical; `(f, xs)`
/// is accepted too, since a function is never a collection.
fn split_fn_data(interp: &Interp, f: &str, args: &[Value]) -> R<(usize, usize)> {
    if args.len() != 2 {
        return e(format!("{f}(xs, f) needs a collection and a function"));
    }
    let _ = (arg_get(args, 0), arg_get(args, 1));
    if is_callable_arg(interp, args.get(1)) {
        Ok((0, 1))
    } else if is_callable_arg(interp, args.get(0)) {
        Ok((1, 0))
    } else {
        // not callable either way: let callable_arg word the complaint
        let blamed = if matches!(args.get(0), Some(Value::Str(_))) { 0 } else { 1 };
        callable_arg(interp, args, blamed, f, "used")?;
        e(format!("{f}(xs, f) needs a function"))
    }
}

fn flat_map(interp: &mut Interp, args: &[Value]) -> R<Value> {
    let f = "flat_map";
    let (di, fi) = split_fn_data(interp, f, args)?;
    let fname = callable_arg(interp, args, fi, f, "used")?;
    let elems = collection_elems(&args[di]).map_err(|err| EvalError { msg: format!("{f}: {}", err.msg) })?;
    let mut out: Vec<Value> = Vec::new();
    for (i, x) in elems.into_iter().enumerate() {
        let r = interp.apply(&fname, vec![x], Vec::new())?;
        match &r {
            Value::List(_) | Value::Vec(_) | Value::CVec(_) => {
                out.extend(collection_elems(&r)?);
            }
            other => {
                return e(format!(
                    "{f}: the function must return a list or vector for every element, but element {} gave {} \
                     (use map for one result per element, or wrap it as a list)",
                    i + 1,
                    other.type_name()
                ))
            }
        }
    }
    Ok(Value::List(Arc::new(out)))
}

/// Turn a "function-ish" argument into a callable `Value::Func`, or complain.
fn func_arg(interp: &mut Interp, f: &str, args: &[Value], idx: usize) -> R<Value> {
    let _ = arg_get(args, idx);
    if !is_callable_arg(interp, args.get(idx)) {
        // reuse the standard wording (names the type, or the quoted-builtin trap)
        callable_arg(interp, args, idx, f, "used")?;
        return e(format!("{f}: argument {} must be a function", idx + 1));
    }
    match &args[idx] {
        Value::Func(_) => Ok(args[idx].clone()),
        other => {
            let name = callable_arg(interp, std::slice::from_ref(other), 0, f, "used")?;
            Ok(named_func(name))
        }
    }
}

fn named_func(name: String) -> Value {
    Value::Func(Arc::new(FuncValue { name: Some(name), params: Vec::new(), body: None, captured: Vec::new() }))
}

fn register(interp: &mut Interp, kind: &str, nf: NativeFn) -> Value {
    interp.lambda_seq += 1;
    let name = format!("<{kind} {}>", interp.lambda_seq);
    interp.native_fns.insert(name.clone(), nf);
    named_func(name)
}

fn call_value(interp: &mut Interp, f: &Value, argv: Vec<Value>) -> R<Value> {
    match f {
        Value::Func(fv) => interp.call_func_value(fv, argv),
        other => e(format!("internal: {} is not a function", other.type_name())),
    }
}

fn compose(interp: &mut Interp, args: &[Value]) -> R<Value> {
    if args.is_empty() {
        return e("compose(f, g, ...) needs at least one function");
    }
    let mut fs = Vec::with_capacity(args.len());
    for i in 0..args.len() {
        fs.push(func_arg(interp, "compose", args, i)?);
    }
    Ok(register(interp, "compose", NativeFn::Compose(fs)))
}

fn partial(interp: &mut Interp, args: &[Value]) -> R<Value> {
    if args.is_empty() {
        return e("partial(f, a, ...) needs a function");
    }
    let f = func_arg(interp, "partial", args, 0)?;
    let mut bound = Vec::with_capacity(args.len() - 1);
    for i in 1..args.len() {
        bound.push(arg_get(args, i).cloned().unwrap_or(Value::Nothing));
    }
    Ok(register(interp, "partial", NativeFn::Partial(f, bound)))
}

fn memoize(interp: &mut Interp, args: &[Value]) -> R<Value> {
    if args.len() != 1 {
        return e("memoize(f) takes exactly one function");
    }
    let f = func_arg(interp, "memoize", args, 0)?;
    Ok(register(
        interp,
        "memoize",
        NativeFn::Memo { f, cache: HashMap::new(), hits: 0, misses: 0, uncached: 0 },
    ))
}

/// A cache key for an argument list, or `None` if some argument has no
/// by-value identity here (then the call runs uncached and is counted).
fn key_of(v: &Value, out: &mut String) -> bool {
    use std::fmt::Write;
    match v {
        Value::Num(x) => {
            let _ = write!(out, "n{:x};", x.to_bits());
        }
        Value::Bool(b) => {
            let _ = write!(out, "b{};", *b as u8);
        }
        Value::Str(s) => {
            let _ = write!(out, "s{}:{};", s.len(), s);
        }
        Value::Vec(xs) => {
            out.push_str("v[");
            for x in xs.iter() {
                let _ = write!(out, "{:x},", x.to_bits());
            }
            out.push_str("];");
        }
        Value::List(xs) => {
            out.push_str("l[");
            for x in xs.iter() {
                if !key_of(x, out) {
                    return false;
                }
            }
            out.push_str("];");
        }
        _ => return false,
    }
    true
}

/// Run a function made by `compose`/`partial`/`memoize`.
pub(crate) fn run_native(interp: &mut Interp, name: &str, argv: Vec<Value>) -> R<Value> {
    enum Plan {
        Compose(Vec<Value>),
        Partial(Value, Vec<Value>),
        Memo(Value),
    }
    let plan = match interp.native_fns.get(name) {
        Some(NativeFn::Compose(fs)) => Plan::Compose(fs.clone()),
        Some(NativeFn::Partial(f, b)) => Plan::Partial(f.clone(), b.clone()),
        Some(NativeFn::Memo { f, .. }) => Plan::Memo(f.clone()),
        None => return e(format!("`{name}` is not a callable function")),
    };
    match plan {
        Plan::Compose(fs) => {
            let mut it = fs.iter().rev();
            let first = it.next().expect("compose has at least one function");
            let mut v = call_value(interp, first, argv)?;
            for g in it {
                v = call_value(interp, g, vec![v])?;
            }
            Ok(v)
        }
        Plan::Partial(f, mut bound) => {
            bound.extend(argv);
            call_value(interp, &f, bound)
        }
        Plan::Memo(f) => {
            let mut key = String::new();
            let keyed = argv.iter().all(|a| key_of(a, &mut key));
            if keyed {
                if let Some(NativeFn::Memo { cache, hits, .. }) = interp.native_fns.get_mut(name) {
                    if let Some(v) = cache.get(&key) {
                        let v = v.clone();
                        *hits += 1;
                        return Ok(v);
                    }
                }
            }
            let r = call_value(interp, &f, argv)?;
            if let Some(NativeFn::Memo { cache, misses, uncached, .. }) = interp.native_fns.get_mut(name) {
                if keyed {
                    cache.insert(key, r.clone());
                    *misses += 1;
                } else {
                    *uncached += 1;
                }
            }
            Ok(r)
        }
    }
}

fn cache_op(interp: &mut Interp, f: &str, args: &[Value]) -> R<Value> {
    let name = match arg_get(args, 0) {
        Some(Value::Func(fv)) => fv.call_name().map(str::to_string),
        Some(other) => {
            return e(format!("{f}(g) needs a function made by memoize(f), found {}", other.type_name()))
        }
        None => return e(format!("{f}(g) needs a function made by memoize(f)")),
    };
    let Some(name) = name else {
        return e(format!("{f}(g) needs a function made by memoize(f)"));
    };
    match interp.native_fns.get_mut(&name) {
        Some(NativeFn::Memo { cache, hits, misses, uncached, .. }) => {
            if f == "cache_clear" {
                let n = cache.len();
                cache.clear();
                *hits = 0;
                *misses = 0;
                *uncached = 0;
                Ok(Value::Num(n as f64))
            } else {
                Ok(Value::Record(Arc::new(vec![
                    ("hits".to_string(), Value::Num(*hits as f64)),
                    ("misses".to_string(), Value::Num(*misses as f64)),
                    ("uncached".to_string(), Value::Num(*uncached as f64)),
                    ("size".to_string(), Value::Num(cache.len() as f64)),
                ])))
            }
        }
        _ => e(format!("{f}(g) needs a function made by memoize(f); this one was not")),
    }
}
