//! What can be said about a script without running it: does it parse, and does
//! it use a function, a name or an option that does not exist?
//!
//! `qu check`, the language server, and the AI features of Qu Studio share
//! this one answer. It must not cry wolf, so a name counts as known when the
//! script binds it ANYWHERE (order and scope are not followed), and when an
//! imported file cannot be read, names are not judged at all.

use crate::{builtin_docs::BUILTIN_DOCS, name_hints, nearest_name, param_names, similar_builtins, Interp, BUILTIN_NAMES, MODULE_EXPORTS};
use qu_lexer::{Tok, Token};
use qu_syntax::{Arg, Expr, FnBody, Idx, ImportSource, OnCount, OnTrigger, Param, PathStep, Stmt, WatchKind};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Syntax,
    Function,
    Name,
    Option,
    /// A call that changes nothing: its result is not kept.
    Lost,
}

impl Kind {
    pub fn word(self) -> &'static str {
        match self {
            Kind::Syntax => "syntax",
            Kind::Function => "unknown-function",
            Kind::Name => "unknown-name",
            Kind::Option => "unknown-option",
            Kind::Lost => "lost-result",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Finding {
    pub kind: Kind,
    /// The name in question; empty for a syntax error.
    pub name: String,
    pub message: String,
    /// 1-based, the column in characters, as in every message of Qu.
    pub line: u32,
    pub col: u32,
    /// Byte range in the source.
    pub start: usize,
    pub end: usize,
}

/// Functions that give back a changed copy and do nothing else. Python and
/// MATLAB users write `append(result, x)` on its own line, and it did nothing
/// without a word.
pub(crate) const GIVES_A_COPY: &[&str] = &[
    "append", "prepend", "insert", "sort", "sort_by", "reverse", "unique", "shuffle", "drop", "select", "rename", "fillna", "dropna", "replace", "upper",
    "lower", "trim", "flip", "roll",
];

/// Those of them that no document, form or queue has as a method of its own.
const ALWAYS_A_COPY: &[&str] = &["append", "prepend", "sort", "reverse", "unique", "shuffle", "upper", "lower", "trim"];

/// `f(v, ...)`, or `v.f(...)` when `method`, whose result nobody keeps.
pub(crate) fn lost_result(f: &str, v: &str, method: bool) -> String {
    let (call, keep) = if method { (format!("{v}.{f}(...)"), format!("{v} = {v}.{f}(...)")) } else { (format!("{f}({v}, ...)"), format!("{v} = {f}({v}, ...)")) };
    format!("`{call}` computes a new value and discards it -- did you mean `@{v}.{f}(...)` to update `{v}` in place, or `{keep}`?")
}

/// Functions whose option names are the caller's own (`table(age=[...])`).
const FREE_OPTIONS: &[&str] = &["DataFrame", "table", "record", "dict", "struct", "Frame", "search_space"];

/// Functions the interpreter has and `BUILTIN_NAMES` leaves out.
const UNLISTED: &[&str] =
    &["report", "h1", "h2", "h3", "p", "span", "element_at", "flush", "Signal", "array", "Array"];

/// What a form, a widget or a canvas can do (`gui_call`).
const FORM_METHODS: &[&str] = &["add", "set", "show", "remove", "clear", "draw", "on"];

/// Every option name a builtin reads. A test compares this list with the
/// source (`QU_UPDATE_OPTIONS=1` writes it anew).
const OPTIONS: &str = include_str!("option_names.txt");

fn options() -> &'static HashSet<&'static str> {
    static SET: OnceLock<HashSet<&'static str>> = OnceLock::new();
    SET.get_or_init(|| {
        let mut set: HashSet<&str> = OPTIONS.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
        // `name=` in a documented call form.
        for d in BUILTIN_DOCS {
            for (i, _) in d.signature.match_indices('=') {
                let head = &d.signature[..i];
                let from = head.rfind(|c: char| !(c.is_alphanumeric() || c == '_')).map_or(0, |p| p + 1);
                if from < i {
                    set.insert(&head[from..]);
                }
            }
        }
        set
    })
}

/// `pi`, `inf`, `none` and the others every script starts with.
fn predefined() -> &'static HashSet<String> {
    static SET: OnceLock<HashSet<String>> = OnceLock::new();
    SET.get_or_init(|| Interp::new().env.keys().map(|k| k.to_string()).collect())
}

fn is_builtin(name: &str) -> bool {
    static SET: OnceLock<HashSet<&'static str>> = OnceLock::new();
    SET.get_or_init(|| BUILTIN_NAMES.iter().copied().chain(BUILTIN_DOCS.iter().map(|d| d.name)).collect()).contains(name)
}

/// What the interpreter says about a function that does not exist.
pub(crate) fn unknown_function(name: &str) -> String {
    // A SciPy / scikit-learn name gets the Qu equivalent and its call form,
    // which beats any near-spelling guess (see `name_hints.rs`).
    if let Some(h) = name_hints::hint_for(name) {
        return format!("unknown function `{}` -- in Qu: {}", h.name, h.text);
    }
    let hints = similar_builtins(name);
    if hints.is_empty() {
        format!("unknown function `{name}` -- `apropos(\"word\")` searches the builtin names, `builtins()` lists them all")
    } else {
        format!("unknown function `{name}` -- did you mean {}?", hints.join(", "))
    }
}

/// What the interpreter says about a name that has no value. `known` are the
/// names that do.
pub(crate) fn unknown_name<'a>(name: &str, known: impl Iterator<Item = &'a str> + Clone) -> String {
    if let Some(text) = name_hints::word_hint(name) {
        return format!("`{name}` is not defined -- {text}");
    }
    let lower = name.to_lowercase();
    let near = known
        .clone()
        .filter(|n| n.to_lowercase() == lower)
        .min()
        .or_else(|| (name.chars().count() > 2).then(|| nearest_name(name, known)).flatten());
    match near {
        Some(n) => format!("`{name}` is not defined -- did you mean `{n}`?"),
        None => format!("`{name}` is not defined"),
    }
}

/// Everything wrong with `src` that shows without running it. `dir` is the
/// folder its imports are looked for in.
pub fn check(src: &str, dir: Option<&Path>) -> Vec<Finding> {
    let (tokens, errors) = qu_lexer::lex_checked(src);
    let syntax = |span: qu_lexer::Span, msg: &str| Finding {
        kind: Kind::Syntax,
        name: String::new(),
        message: msg.to_string(),
        line: span.line,
        col: span.col,
        start: span.start,
        end: span.end,
    };
    if !errors.is_empty() {
        return errors.iter().map(|e| syntax(e.span, &e.msg)).collect();
    }
    let program = match qu_syntax::parse(src) {
        Ok(p) => p,
        Err(e) => return vec![syntax(e.span, &e.msg)],
    };

    let mut seen = Names { complete: true, ..Names::default() };
    let mut read = HashSet::new();
    seen.bind_block(&program.stmts, dir, &mut read);
    let mut uses = Uses { line: 1, found: Vec::new() };
    uses.block(&program.stmts);

    let mut taken = HashSet::new();
    let mut out = Vec::new();
    for u in uses.found {
        let Some(message) = seen.judge(&u) else { continue };
        let Some(i) = place(&tokens, &u, &mut taken) else { continue };
        let span = tokens[i].span;
        out.push(Finding {
            kind: u.kind,
            name: u.name,
            message,
            line: span.line,
            col: span.col,
            start: span.start,
            end: span.end,
        });
    }
    out.sort_by_key(|f| f.start);
    out
}

/// The token a use was written as: the syntax tree knows lines only.
fn place(tokens: &[Token], u: &Use, taken: &mut HashSet<usize>) -> Option<usize> {
    let found = tokens.iter().enumerate().position(|(i, t)| {
        if t.span.line < u.line || taken.contains(&i) || !matches!(&t.tok, Tok::Ident(n) if *n == u.name) {
            return false;
        }
        let next = tokens.get(i + 1).map(|t| &t.tok);
        let after_dot = i > 0 && matches!(tokens[i - 1].tok, Tok::Op("."));
        match u.kind {
            Kind::Option => matches!(next, Some(Tok::Op("="))),
            Kind::Function | Kind::Lost => after_dot == u.on.is_some(),
            _ => !after_dot,
        }
    })?;
    taken.insert(found);
    Some(found)
}

/// One use of a name.
struct Use {
    kind: Kind,
    name: String,
    /// The statement's line.
    line: u32,
    /// `x.name(...)`: `x` when it is a plain name, else empty.
    on: Option<String>,
    /// The function an option is given to.
    of: String,
}

// ---------------------------------------------------------------- the names

#[derive(Default)]
struct Names {
    /// Variables, parameters, functions: whatever the script binds.
    bound: HashSet<String>,
    functions: HashSet<String>,
    /// Record fields, which can hold functions (`ops.scale(3)`).
    fields: HashSet<String>,
    /// `import xlsx as x`: x -> xlsx. A file's alias maps to "".
    modules: HashMap<String, String>,
    /// Members usable without a prefix after `import xlsx`.
    open: HashSet<&'static str>,
    /// All imported files were read, so an unknown name is really unknown.
    complete: bool,
}

impl Names {
    fn judge(&self, u: &Use) -> Option<String> {
        let name = u.name.as_str();
        let callable = |n: &str| {
            is_builtin(n) || self.bound.contains(n) || self.functions.contains(n) || self.open.contains(n) || UNLISTED.contains(&n)
        };
        match u.kind {
            Kind::Option => {
                let builtin = is_builtin(&u.of) && !self.functions.contains(&u.of) && !self.bound.contains(&u.of);
                let known = || param_names::takes(&u.of, name).unwrap_or_else(|| options().contains(name));
                if !builtin || FREE_OPTIONS.contains(&u.of.as_str()) || known() {
                    return None;
                }
                let own = param_names::names(&u.of).filter(|n| n.len() > 2);
                let near = nearest_name(name, own.chain(options().iter().copied().filter(|o| self.documented(&u.of, o))));
                Some(match near {
                    Some(n) => format!("`{}` has no option `{name}=` -- did you mean `{n}=`?", u.of),
                    None => format!("`{}` has no option `{name}=`", u.of),
                })
            }
            Kind::Function => {
                if let Some(on) = &u.on {
                    if let Some(module) = self.modules.get(on) {
                        let members = MODULE_EXPORTS.iter().find(|(m, _)| m == module).map(|(_, names)| *names)?;
                        if members.contains(&name) {
                            return None;
                        }
                        let near = nearest_name(name, members.iter().copied());
                        return Some(match near {
                            Some(n) => format!("module `{module}` has no function `{name}` -- did you mean `{n}`?"),
                            None => format!("module `{module}` has no function `{name}`"),
                        });
                    }
                    if qu_syntax::namespace_method_alias(on, name).is_some()
                        || self.fields.contains(name)
                        || FORM_METHODS.contains(&name)
                        // The receiver is unknown itself: one message is enough.
                        || (!on.is_empty() && !self.known(on))
                    {
                        return None;
                    }
                }
                (self.complete && !callable(name)).then(|| unknown_function(name))
            }
            Kind::Name => {
                if !self.complete || self.known(name) {
                    return None;
                }
                if MODULE_EXPORTS.iter().any(|(m, _)| *m == name) {
                    return Some(format!("`{name}` is a module and is not imported -- write `import {name}` first"));
                }
                Some(unknown_name(name, self.bound.iter().chain(predefined()).map(String::as_str)))
            }
            Kind::Lost => {
                let own = self.functions.contains(name) || u.on.is_none() && self.bound.contains(name);
                (!own && !self.modules.contains_key(&u.of) && self.known(&u.of)).then(|| lost_result(name, &u.of, u.on.is_some()))
            }
            Kind::Syntax => None,
        }
    }

    fn known(&self, name: &str) -> bool {
        self.bound.contains(name)
            || self.functions.contains(name)
            || self.modules.contains_key(name)
            || self.open.contains(name)
            || predefined().contains(name)
            || is_builtin(name)
            || UNLISTED.contains(&name)
            || matches!(name, "first" | "last" | "end" | "middle")
    }

    fn documented(&self, function: &str, option: &str) -> bool {
        crate::builtin_docs::builtin_doc(function).is_some_and(|d| {
            d.signature.match_indices(option).any(|(i, _)| {
                d.signature[i + option.len()..].starts_with('=')
                    && !d.signature[..i].ends_with(|c: char| c.is_alphanumeric() || c == '_')
            })
        })
    }

    fn bind(&mut self, name: &str) {
        self.bound.insert(name.to_string());
    }

    fn bind_params(&mut self, params: &[Param]) {
        for p in params {
            self.bind(&p.name);
            if let Some(d) = &p.default {
                self.bind_expr(d);
            }
        }
    }

    fn bind_block(&mut self, stmts: &[Stmt], dir: Option<&Path>, read: &mut HashSet<PathBuf>) {
        for s in stmts {
            match s {
                // `with image` imports it.
                Stmt::With { module, .. } => {
                    if let Some((_, members)) = MODULE_EXPORTS.iter().find(|(m, _)| m == module) {
                        self.open.extend(members.iter().copied());
                        self.modules.insert(module.clone(), module.clone());
                    }
                }
                Stmt::Import { source: ImportSource::Native(name), alias } => {
                    if let Some(src) = Interp::stdlib_source(name) {
                        match qu_syntax::parse(&src) {
                            Ok(p) => self.bind_block(&p.stmts, None, read),
                            Err(_) => self.complete = false,
                        }
                    } else if let Some((module, members)) = MODULE_EXPORTS.iter().find(|(m, _)| m == name) {
                        self.open.extend(members.iter().copied());
                        self.modules.insert(alias.clone().unwrap_or_else(|| name.clone()), module.to_string());
                    } else {
                        self.complete = false;
                    }
                }
                Stmt::Import { source: ImportSource::File(path), alias } => {
                    if let Some(a) = alias {
                        self.modules.insert(a.clone(), String::new());
                    }
                    let asked = Path::new(path);
                    let full = match dir {
                        _ if asked.is_absolute() => asked.to_path_buf(),
                        Some(d) => d.join(asked),
                        None => {
                            self.complete = false;
                            continue;
                        }
                    };
                    if !read.insert(full.clone()) {
                        continue;
                    }
                    match std::fs::read_to_string(&full).ok().and_then(|src| qu_syntax::parse(&src).ok()) {
                        Some(p) => self.bind_block(&p.stmts, full.parent(), read),
                        None => self.complete = false,
                    }
                }
                // `with image` ... `.sobel()`: the members of the module, as
                // after `import image`.
                Stmt::With { module, .. } => {
                    if MODULE_EXPORTS.iter().any(|(m, _)| m == module) {
                        self.modules.insert(module.clone(), module.clone());
                    }
                }
                Stmt::Function { name, params, body, .. } => {
                    self.functions.insert(name.clone());
                    self.bind_params(params);
                    self.bind_block(body, dir, read);
                }
                Stmt::DefFn { name, params, .. } => {
                    self.functions.insert(name.clone());
                    self.bind_params(params);
                }
                Stmt::FieldAssign { name, field, .. } => {
                    self.bind(name);
                    self.fields.insert(field.clone());
                }
                Stmt::Global(names) => names.iter().for_each(|n| self.bind(n)),
                Stmt::Assign { name, .. }
                | Stmt::IndexAssign { name, .. }
                | Stmt::PathAssign { name, .. }
                | Stmt::Deferred { name, .. }
                | Stmt::LazyAssign { name, .. }
                | Stmt::RefAssign { name, .. }
                | Stmt::Contract { name, .. }
                | Stmt::Declare { name, .. }
                | Stmt::Const { name, .. }
                | Stmt::UnitDecl { name, .. }
                | Stmt::Pool { name, .. }
                | Stmt::For { var: name, .. }
                | Stmt::ParallelFor { var: name, .. } => self.bind(name),
                Stmt::EnumDef { name, variants } => {
                    self.bind(name);
                    variants.iter().for_each(|v| self.bind(v));
                }
                Stmt::Try { catch_var: name, .. } | Stmt::Unsafe { report_var: name, .. } => {
                    name.iter().for_each(|n| self.bind(n));
                }
                Stmt::Timer { name, .. } | Stmt::OnElapsed { name, .. } => name.iter().for_each(|n| self.bind(n)),
                Stmt::On { param, name, trigger, .. } => {
                    param.iter().chain(name).for_each(|n| self.bind(n));
                    if let OnTrigger::Error(n) = trigger {
                        self.bind(n);
                    }
                }
                _ => {}
            }
            each_expr(s, &mut |e| self.bind_expr(e));
            each_block(s, &mut |b| {
                // A function's body was read above, with its folder.
                if !matches!(s, Stmt::Function { .. }) {
                    self.bind_block(b, dir, read)
                }
            });
        }
    }

    fn bind_expr(&mut self, e: &Expr) {
        match e {
            Expr::Lambda { params, body } => {
                self.bind_params(params);
                if let FnBody::Block(b) = body {
                    self.bind_block(b, None, &mut HashSet::new());
                }
            }
            Expr::Comp { var, .. } => self.bind(var),
            Expr::Record(fields) => fields.iter().for_each(|(k, _)| {
                self.fields.insert(k.clone());
            }),
            Expr::Call { args, .. } => {
                for a in args {
                    if let Arg::Named(k, _) = a {
                        self.fields.insert(k.clone());
                    }
                }
            }
            _ => {}
        }
        each_part(e, &mut |p| self.bind_expr(p));
    }
}

// ----------------------------------------------------------------- the uses

struct Uses {
    line: u32,
    found: Vec<Use>,
}

impl Uses {
    fn add(&mut self, kind: Kind, name: &str, on: Option<String>, of: &str) {
        self.found.push(Use { kind, name: name.to_string(), line: self.line, on, of: of.to_string() });
    }

    fn block(&mut self, stmts: &[Stmt]) {
        for s in stmts {
            if let Stmt::SourceLine(l) = s {
                self.line = l & ((1 << qu_syntax::LINE_BITS) - 1);
                continue;
            }
            if let Stmt::Expr(Expr::Call { callee, args }) = s {
                match (&**callee, args.first()) {
                    (Expr::Name(f), Some(Arg::Pos(Expr::Name(v)))) if ALWAYS_A_COPY.contains(&f.as_str()) => self.add(Kind::Lost, f, None, v),
                    (Expr::Field { value, name }, _) if ALWAYS_A_COPY.contains(&name.as_str()) => {
                        if let Expr::Name(v) = &**value {
                            self.add(Kind::Lost, name, Some(v.clone()), v);
                        }
                    }
                    _ => {}
                }
            }
            each_expr(s, &mut |e| self.expr(e));
            each_block(s, &mut |b| self.block(b));
        }
    }

    fn expr(&mut self, e: &Expr) {
        match e {
            Expr::Name(n) => self.add(Kind::Name, n, None, ""),
            Expr::Lambda { params, body } => {
                params.iter().filter_map(|p| p.default.as_ref()).for_each(|d| self.expr(d));
                match body {
                    FnBody::Expr(e) => self.expr(e),
                    FnBody::Block(b) => {
                        let line = self.line;
                        self.block(b);
                        self.line = line;
                    }
                }
            }
            Expr::Call { callee, args } => {
                let mut of = String::new();
                match &**callee {
                    Expr::Name(f) => {
                        self.add(Kind::Function, f, None, "");
                        of.clone_from(f);
                    }
                    Expr::Field { value, name } => {
                        let on = match &**value {
                            Expr::Name(n) => n.clone(),
                            _ => String::new(),
                        };
                        if on.is_empty() || qu_syntax::namespace_method_alias(&on, name).is_none() {
                            self.expr(value);
                        }
                        self.add(Kind::Function, name, Some(on), "");
                    }
                    other => self.expr(other),
                }
                for a in args {
                    match a {
                        Arg::Pos(e) => self.expr(e),
                        Arg::Named(k, e) => {
                            if !of.is_empty() {
                                self.add(Kind::Option, k, None, &of);
                            }
                            self.expr(e);
                        }
                    }
                }
            }
            // `x |> sqrt` calls it.
            Expr::Pipe { value, stage } => {
                self.expr(value);
                match &**stage {
                    Expr::Name(f) => self.add(Kind::Function, f, None, ""),
                    other => self.expr(other),
                }
            }
            _ => each_part(e, &mut |p| self.expr(p)),
        }
    }
}

// ------------------------------------------------------------ walking the tree

/// The expressions of a statement itself, not those of the blocks inside it.
/// Contracts (`x as vec`) are types, not values, and are left out.
fn each_expr(s: &Stmt, f: &mut dyn FnMut(&Expr)) {
    match s {
        Stmt::Assign { rhs, .. }
        | Stmt::FieldAssign { rhs, .. }
        | Stmt::Deferred { rhs, .. }
        | Stmt::LazyAssign { rhs, .. }
        | Stmt::RefAssign { rhs, .. }
        | Stmt::Declare { rhs, .. }
        | Stmt::Const { rhs, .. }
        | Stmt::UnitDecl { rhs, .. } => f(rhs),
        Stmt::IndexAssign { indices, rhs, .. } => {
            indices.iter().for_each(|i| each_index(i, f));
            f(rhs);
        }
        Stmt::PathAssign { path, rhs, .. } => {
            for step in path {
                if let PathStep::Index(indices) = step {
                    indices.iter().for_each(|i| each_index(i, f));
                }
            }
            f(rhs);
        }
        Stmt::Assert { cond, msg, .. } => {
            f(cond);
            msg.iter().for_each(f);
        }
        Stmt::For { range, .. } | Stmt::ParallelFor { range, .. } => f(range),
        Stmt::While { cond, .. } | Stmt::If { cond, .. } | Stmt::DoLoop { cond, .. } => f(cond),
        Stmt::Select { subject, arms, .. } => {
            f(subject);
            arms.iter().flat_map(|(values, _)| values).for_each(f);
        }
        Stmt::Timer { interval, .. } => f(interval),
        Stmt::OnElapsed { timer, count, .. } => {
            f(timer);
            if let Some(OnCount::Repeat(e)) = count {
                f(e);
            }
        }
        Stmt::On { trigger, now, count, .. } => {
            match trigger {
                OnTrigger::Change(e)
                | OnTrigger::Condition(e)
                | OnTrigger::EveryChange(e)
                | OnTrigger::EveryCondition(e) => f(e),
                // `on timeout(rx, 0.5)`: the word is not a function, only what
                // it is given counts.
                OnTrigger::Source(Expr::Call { args, .. }) => args.iter().for_each(|a| match a {
                    Arg::Pos(e) | Arg::Named(_, e) => f(e),
                }),
                OnTrigger::Source(e) => f(e),
                OnTrigger::Error(_) => {}
            }
            now.iter().for_each(&mut *f);
            if let Some(OnCount::Repeat(e)) = count {
                f(e);
            }
        }
        Stmt::WaitUntil { cond, timeout } => {
            f(cond);
            timeout.iter().for_each(f);
        }
        Stmt::Watch { kind: WatchKind::File(e), .. } => f(e),
        Stmt::Watch { kind: WatchKind::Url(e, every), .. } => {
            f(e);
            every.iter().for_each(f);
        }
        Stmt::DefFn { params, body, .. } => {
            params.iter().filter_map(|p| p.default.as_ref()).for_each(&mut *f);
            f(body);
        }
        Stmt::Function { params, .. } => params.iter().filter_map(|p| p.default.as_ref()).for_each(f),
        Stmt::Return(e) | Stmt::Expr(e) => f(e),
        _ => {}
    }
}

fn each_block(s: &Stmt, f: &mut dyn FnMut(&[Stmt])) {
    match s {
        Stmt::For { body, else_, .. } => {
            f(body);
            f(else_);
        }
        Stmt::If { then, else_, .. } => {
            f(then);
            f(else_);
        }
        Stmt::Select { arms, else_, .. } => {
            arms.iter().for_each(|(_, b)| f(b));
            f(else_);
        }
        Stmt::Try { body, handler, else_, finally, .. } => [body, handler, else_, finally].into_iter().for_each(|b| f(b)),
        Stmt::While { body, .. }
        | Stmt::DoLoop { body, .. }
        | Stmt::Unsafe { body, .. }
        | Stmt::With { body, .. }
        | Stmt::ParallelFor { body, .. }
        | Stmt::Timer { body, .. }
        | Stmt::OnElapsed { body, .. }
        | Stmt::On { body, .. }
        | Stmt::Watch { body, .. }
        | Stmt::Function { body, .. } => f(body),
        _ => {}
    }
}

fn each_index(i: &Idx, f: &mut dyn FnMut(&Expr)) {
    match i {
        Idx::Expr(e) => f(e),
        Idx::Slice { lo, hi, step } => [lo, hi, step].into_iter().flatten().for_each(f),
    }
}

/// The parts of an expression, one level down.
pub(crate) fn each_part(e: &Expr, f: &mut dyn FnMut(&Expr)) {
    match e {
        Expr::Lambda { params, body } => {
            params.iter().filter_map(|p| p.default.as_ref()).for_each(&mut *f);
            match body {
                FnBody::Expr(e) => f(e),
                FnBody::Block(_) => {}
            }
        }
        Expr::Suffixed { value, .. }
        | Expr::InUnit { value, .. }
        | Expr::As { value, .. }
        | Expr::Field { value, .. }
        | Expr::Transpose { value, .. } => f(value),
        Expr::Unary { rhs, .. } => f(rhs),
        Expr::Binary { lhs, rhs, .. } | Expr::Coalesce { lhs, rhs } => {
            f(lhs);
            f(rhs);
        }
        Expr::Range { start, end, step } => {
            f(start);
            f(end);
            step.iter().for_each(|s| f(s));
        }
        Expr::Pipe { value, stage } => {
            f(value);
            f(stage);
        }
        Expr::Ternary { cond, then, else_ } => {
            f(cond);
            f(then);
            f(else_);
        }
        Expr::Chain { first, links } => {
            f(first);
            links.iter().for_each(|(_, e)| f(e));
        }
        Expr::Comp { expr, iter, cond, .. } => {
            f(expr);
            f(iter);
            cond.iter().for_each(|c| f(c));
        }
        Expr::Call { callee, args } => {
            f(callee);
            args.iter().for_each(|a| match a {
                Arg::Pos(e) | Arg::Named(_, e) => f(e),
            });
        }
        Expr::Index { value, indices } => {
            f(value);
            indices.iter().for_each(|i| each_index(i, f));
        }
        Expr::Matrix(rows) => rows.iter().flatten().for_each(f),
        Expr::Record(fields) => fields.iter().for_each(|(_, e)| f(e)),
        Expr::Tuple(items) => items.iter().for_each(f),
        Expr::Run { queue, .. } => f(queue),
        Expr::Int(_)
        | Expr::Float(_)
        | Expr::Imag(_)
        | Expr::Str(_)
        | Expr::RawStr(_)
        | Expr::Unit(..)
        | Expr::Bool(_)
        | Expr::None
        | Expr::Name(_) => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn told(src: &str) -> Vec<String> {
        check(src, None).iter().map(|f| format!("{}:{} {}", f.line, f.col, f.message)).collect()
    }

    #[test]
    fn unknown_functions_names_and_options_are_named_with_their_place() {
        let t = told("x = linspace(0, 2*PI, 10)\ny = sinn(x)\nplot(x, y, x_axis=\"t\")\nz = x |> sqrtt\n");
        assert_eq!(t.len(), 4, "{t:#?}");
        assert!(t[0].starts_with("1:19 `PI` is not defined -- did you mean `pi`?"), "{}", t[0]);
        assert!(t[1].starts_with("2:5 unknown function `sinn` -- did you mean"), "{}", t[1]);
        assert!(t[2].starts_with("3:12 `plot` has no option `x_axis=`"), "{}", t[2]);
        assert!(t[3].starts_with("4:10 unknown function `sqrtt`"), "{}", t[3]);
    }

    #[test]
    fn a_result_that_nobody_keeps_is_named() {
        let lost = told("r = []\nfor i in 1 to 3\n  append(r, i)\nend\nr.append(4)\nsort(r)");
        assert_eq!(lost.len(), 3, "{lost:?}");
        assert!(lost[0].contains("r = append(r, ...)") && lost[0].contains("@r.append(...)"), "{lost:?}");
        for fine in [
            "r = []\nr = append(r, 1)\n@r.append(2)\nprint(sort(r))",
            "function append(a, b)\n  print(a, b)\nend\nr = 1\nappend(r, 2)",
            "g = x => append(x, 2)\nprint(g([1]))",
        ] {
            assert_eq!(told(fine), Vec::<String>::new(), "{fine}");
        }
    }

    #[test]
    fn a_syntax_error_is_the_only_thing_said() {
        let f = check("if x > 0\n  y = sinn(2)\n", None);
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].kind, Kind::Syntax);
    }

    #[test]
    fn each_use_has_its_own_place() {
        let f = check("a = foo(1) + foo(2)\nb = foo(3)\n", None);
        assert_eq!(f.iter().map(|f| (f.line, f.col)).collect::<Vec<_>>(), [(1, 5), (1, 14), (2, 5)]);
    }

    #[test]
    fn what_a_script_binds_is_known_wherever_it_stands() {
        let quiet = "\
function area(r, scale=1)
  return pi * r^2 * scale
end
double = x => 2 * x
ops = {twice = double, half = v => v / 2}
print(double(3) + ops.half(4) + area(2, 3))
for k in 0 to 3
  print k
end
sq = [m^2 for m in 0 to 4]
try
  error(\"no\")
catch why
  print why
end
f = sqrt
print(f(9) + later(1))
function later(q)
  return q
end
r.count = 1
t = table(age=[1, 2], anything_at_all=[3, 4])
p = report(\"T\")
p.h1(\"Title\")
flush()
";
        assert_eq!(told(quiet), Vec::<String>::new());
    }

    #[test]
    fn modules_are_checked_by_their_members() {
        assert_eq!(told("import xlsx\nb = xlsx.open(\"a.xlsx\")\n"), Vec::<String>::new());
        let t = told("import xlsx as x\nb = x.opne(\"a.xlsx\")\n");
        assert!(t.len() == 1 && t[0].contains("module `xlsx` has no function `opne` -- did you mean `open`?"), "{t:?}");
        let t = told("n = pdf.page_count(\"a.pdf\")\n");
        assert!(t.len() == 1 && t[0].contains("write `import pdf` first"), "{t:?}");
    }

    #[test]
    fn the_sources_of_on_and_the_module_of_with_are_known() {
        let port = "p = serial_pair()\nrx = p[0]\n";
        assert!(told(&format!("{port}on frame(rx, \"i16\", sync=170) do f\n    print(f)\nend on\n")).is_empty());
        assert!(told(&format!("{port}on timeout(rx, 0.5) do quiet\n    print(quiet)\nend on\n")).is_empty());
        assert_eq!(told("on timeout(rxx, 0.5) do quiet\n    print(quiet)\nend on\n").len(), 1);
        assert!(told("g = image_from_matrix(ones(4, 4))\nwith image\n    h = g |> .blur |> .sobel(direction=\"x\")\nend\nprint(h)\n").is_empty());
    }

    #[test]
    fn words_of_an_event_source_and_members_in_with_are_known() {
        let quiet = "\
ends = serial_pair()
on timeout(ends[1], 0.5) do t
  print t
end on
on frame(ends[1], \"i16\", sync=0xAA) do f
  print f
end on
with image
  img = .load(\"a.png\") |> .blur |> .sobel(direction=\"x\")
  e = .canny(img)
end
";
        assert_eq!(told(quiet), Vec::<String>::new());
        let t = told("with image\n  a = .blurr(1)\nend\non timeout(prot, 0.5) do t\nend on\n");
        assert!(t.len() == 2 && t[0].contains("module `image` has no function `blurr`") && t[1].contains("`prot`"), "{t:?}");
    }

    #[test]
    fn an_import_that_cannot_be_read_stops_the_judging_of_names() {
        assert_eq!(told("import \"lib.qu\"\nprint from_lib(2) + THERE\n"), Vec::<String>::new());
        let dir = std::env::temp_dir().join(format!("qu_check_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("lib.qu"), "function from_lib(a)\n  return a\nend\nTHERE = 2\n").unwrap();
        let f = check("import \"lib.qu\"\nprint from_lib(2) + THERE + HERE\n", Some(&dir));
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(f.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["HERE"]);
    }

    /// Option names are read all over the source with `style_num(style, "bins")`
    /// and its relatives; the list must hold each of them.
    #[test]
    fn the_list_of_options_is_complete() {
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let call = regex::Regex::new(r#"(?s)\b[a-z_0-9]+\(\s*(?:[a-z_&.]+,\s*)?&?(?:mut )?(?:self\.)?(?:style|st|opts|kw|kwargs|named|kv)\s*,\s*((?:&?\[?\s*"[A-Za-z_0-9]+"\s*,?\s*)+)"#).unwrap();
        let word = regex::Regex::new(r#""([A-Za-z_][A-Za-z_0-9]*)""#).unwrap();
        let mut names: std::collections::BTreeSet<String> = ["seed", "axis", "dim"].map(String::from).into();
        let mut folders = vec![src.clone()];
        while let Some(d) = folders.pop() {
            for entry in std::fs::read_dir(d).unwrap().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    folders.push(path);
                } else if path.extension().is_some_and(|x| x == "rs") {
                    let text = std::fs::read_to_string(&path).unwrap();
                    for c in call.captures_iter(&text) {
                        names.extend(word.captures_iter(&c[1]).map(|w| w[1].to_string()));
                    }
                }
            }
        }
        let list = src.join("option_names.txt");
        if std::env::var_os("QU_UPDATE_OPTIONS").is_some() {
            let text: String = names.iter().map(|n| format!("{n}\n")).collect();
            std::fs::write(&list, text).unwrap();
            return;
        }
        let missing: Vec<_> = names.iter().filter(|n| !options().contains(n.as_str())).collect();
        assert!(missing.is_empty(), "not in option_names.txt: {missing:?} -- run this test with QU_UPDATE_OPTIONS=1");
    }
}
