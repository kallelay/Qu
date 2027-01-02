//! Qu lexer.
//!
//! Turns Qu source text into a flat token stream, following the "Lexical
//! classes" section of `docs/qu-grammar.ebnf`. Design notes:
//!
//! * Statements are newline-terminated (spec §5). We emit an explicit
//!   [`Tok::Newline`] token, but *suppress* it when a line clearly continues:
//!   the previous significant token is a binary operator, an opening bracket,
//!   or a comma (so `f(a,\n b)` and `x = a +\n b` are single statements).
//! * `#` starts a line comment.
//! * Numbers cover Integer, Float (with `e`/`E` exponent) and Imaginary
//!   (`2i`). A number *immediately* followed by a known unit name becomes a
//!   [`Tok::UnitLit`] (e.g. `5 kHz`, `35 mOhm`); see [`is_unit`].
//! * Strings keep their raw inner text (interpolation `{...}` is resolved by
//!   the interpreter, not the lexer).
//! * Operators are matched longest-first so `:=`, `.*`, `<=`, `|>`, `->`,
//!   `+=` win over their single-char prefixes.
//!
//! The lexer is dependency-free (std only) and never panics on bad input: an
//! unrecognized character becomes [`Tok::Unknown`] and lexing continues, so a
//! caller can report every problem in one pass.

use std::fmt;

/// A source span as a half-open byte range `[start, end)`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub start: usize,
    pub end: usize,
    pub line: u32,
    pub col: u32,
}

impl fmt::Debug for Span {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.line, self.col)
    }
}

/// Token kinds. `String` payloads keep the source spelling where it matters
/// (identifiers, raw string bodies); numbers are pre-parsed for convenience.
#[derive(Clone, Debug, PartialEq)]
pub enum Tok {
    // literals
    Int(i64),
    Float(f64),
    Imag(f64),
    /// value + unit name, e.g. `5 kHz` -> `UnitLit(5.0, "kHz")`.
    UnitLit(f64, String),
    /// raw inner text of a string literal (no surrounding quotes, unescaped
    /// lazily by the interpreter).
    Str(String),
    /// Body of an `r"..."` literal — reaches the interpreter verbatim, with
    /// neither escape decoding nor `{}` interpolation applied.
    ///
    /// A separate token rather than a flag on `Str` because the two are not
    /// one literal seen twice: `Str` is a template the interpreter still has
    /// to process, `RawStr` is finished text.
    RawStr(String),

    Ident(String),
    /// A name with a type suffix written against it: `count%`, `text$`,
    /// `gain!` (v0.4.29). A separate kind from `Ident` so that every place
    /// that does not handle a suffix refuses it instead of reading a name.
    Suffixed(String, Sigil),
    Keyword(&'static str),

    // punctuation / operators (see `OPERATORS`)
    Op(&'static str),

    Newline,
    Eof,

    /// An unrecognized character; carries it for diagnostics.
    Unknown(char),
}

impl Tok {
    /// The token as a reader would name it, for "expected ..., found ...".
    pub fn describe(&self) -> String {
        match self {
            Tok::Int(n) => format!("`{n}`"),
            Tok::Float(x) => format!("`{x}`"),
            Tok::Imag(x) => format!("`{x}i`"),
            Tok::UnitLit(x, unit) => format!("`{x} {unit}`"),
            Tok::Str(s) | Tok::RawStr(s) => {
                let line = s.lines().next().unwrap_or("");
                let short: String = line.chars().take(30).collect();
                let more = if short.len() < s.len() { "..." } else { "" };
                format!("the text \"{short}{more}\"")
            }
            Tok::Ident(s) => format!("`{s}`"),
            Tok::Suffixed(s, sigil) => format!("`{s}{}`", sigil.symbol()),
            Tok::Keyword(k) => format!("`{k}`"),
            Tok::Op(o) => format!("`{o}`"),
            Tok::Newline => "the end of the line".into(),
            Tok::Eof => "the end of the file".into(),
            Tok::Unknown(c) => format!("`{c}`"),
        }
    }
}

/// The type a suffix on a name asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sigil {
    /// `$`
    Text,
    /// `%`
    Whole,
    /// `!`
    Decimal,
}

impl Sigil {
    pub fn symbol(self) -> char {
        match self {
            Sigil::Text => '$',
            Sigil::Whole => '%',
            Sigil::Decimal => '!',
        }
    }

    /// What a variable fixed by this suffix holds.
    pub fn describe(self) -> &'static str {
        match self {
            Sigil::Text => "text",
            Sigil::Whole => "a whole number",
            Sigil::Decimal => "a decimal number",
        }
    }
}

/// A token together with its source span.
#[derive(Clone, Debug)]
pub struct Token {
    pub tok: Tok,
    pub span: Span,
}

impl Token {
    /// True for an identifier written with backticks (`` `end` ``, v0.4.46).
    /// An unescaped identifier's span is exactly as long as its name, so the
    /// two extra backtick bytes are what give an escaped one away.
    pub fn is_escaped(&self) -> bool {
        matches!(&self.tok, Tok::Ident(n) if self.span.end - self.span.start != n.len())
    }
}

/// Words the parser treats as keywords only in statement-head position
/// (they lex as plain identifiers). A backtick escape (v0.4.46) opts out of
/// that reading; `qu fmt` keeps the backticks on exactly these and on the
/// hard [`KEYWORDS`].
pub const SOFT_WORDS: &[&str] = &[
    "after", "at", "every", "on", "watch", "parallel", "means", "ignore", "type",
    "enum", "table", "record", "pool", "queue", "timer", "mutex", "semaphore",
    "case", "loop", "where", "async", "await", "lazy", "memoize", "finally",
    "once", "print", "disp", "writeline", "echo", "printtex", "grid", "box", "hold",
    "show", "close", "legend", "clear", "axis", "colorbar", "next", "pan", "zoom",
    "yyaxis", "xxaxis", "split", "xor", "break", "continue", "redo", "select",
    "unit", "def", "fn", "assert",
];

/// Does `name` have to be written `` `name` `` to stay a plain name?
pub fn needs_escape(name: &str) -> bool {
    KEYWORDS.contains(&name) || SOFT_WORDS.contains(&name)
}

/// Reserved words that are keywords in *any* position. Per the grammar's
/// austerity rule most domain vocabulary is *contextual* (plain idents that
/// only act as keywords in statement/clause-head position), so this list is
/// deliberately small — the parser promotes contextual words itself.
pub const KEYWORDS: &[&str] = &[
    "and", "or", "not", "mod", "in", "as", "to", "step", "skip", "by",
    "if", "then", "else", "elseif", "end", "for", "while", "do", "repeat",
    "until", "return", "function", "sub", "class", "new", "true", "false",
    "none", "backend", "with", "import", "const", "constant", "try", "catch",
    "unsafe", "global",
];

/// Multi-character and single-character operators, **longest first** so the
/// scanner takes the maximal munch (`:=` before `:`, `.*` before `.`,
/// `.*=` before `.*`). `match_operator` below checks up to 3 characters,
/// so any 3-char operator (`.*=`, `./=`) MUST be listed before whichever
/// shorter operator shares its prefix, or the shorter one would win.
pub const OPERATORS: &[&str] = &[
    // 3-char
    ".*=", "./=",
    // 2-char
    ":=", "==", "!=", "<=", ">=", "<<", ">>", "||", "&&", "+=", "-=", "*=", "/=", ".=", "^=", "=>",
    ".*", "./", ".\\", ".^", "|>", "->", "**", ".'", "??",
    // 1-char
    "+", "-", "*", "/", "\\", "^", "=", "<", ">", "|", "&",
    "(", ")", "[", "]", "{", "}", ",", ";", ":", ".", "'", "~", "@", "?",
];

/// Known unit names (grammar `UnitName`). A number immediately followed by one
/// of these becomes a [`Tok::UnitLit`]. We intentionally restrict to the known
/// set (not arbitrary idents) to avoid swallowing `2 x`-style adjacency.
pub const UNITS: &[&str] = &[
    "Hz", "kHz", "MHz", "GHz", "s", "ms", "us", "ns", "V", "mV", "kV",
    "A", "mA", "uA", "Ohm", "mOhm", "kOhm", "MOhm", "ohm", "kohm", "Mohm", "F", "uF", "nF", "pF",
    "H", "mH", "uH", "W", "mW", "kW", "dB", "dBm", "degC", "degF", "rad", "deg",
    "cycles", "samples", "MiB", "GiB", "KiB",
    // Length, SI base metre. Bare `m` is NOT here as a length: it is the
    // milli prefix below and has been since before lengths existed, so
    // `5 m` cannot silently change meaning under anyone's feet. See
    // `Interp::meter_mode` for how a script says which it wants.
    "km", "cm", "mm", "um", "nm",
    // bare SI magnitude prefixes (no base unit): pure numeric scaling, e.g.
    // `f = 50m` == `f = 0.05`, `n = 2k` == `n = 2000`.
    "k", "M", "G", "m", "u", "p", "a",
    // Derived units, nameable now that phase 3 (design doc §8) lets `*`/`/`
    // derive a dimension instead of erroring: energy (`J`, `Ws`, `kWh`) and
    // charge (`C`, `As`). `As` is safe as a unit spelling even though `as`
    // is a keyword: the lexer only ever emits a unit as a plain `Ident`
    // (case-sensitive), so `As` and `as` never collide.
    "J", "Ws", "kWh", "C", "As",
];

pub fn is_unit(s: &str) -> bool {
    UNITS.contains(&s)
}

/// The unit that `s` spells with its sign: `µm` is `um`, `kΩ` is `kOhm`.
/// The micro sign and the Greek letter look the same, and so do the ohm sign
/// and omega. `None` for a name without such a sign, or for no unit.
pub fn unit_of_sign(s: &str) -> Option<String> {
    if s.is_ascii() {
        return None;
    }
    let plain = s.replace(['\u{b5}', '\u{3bc}'], "u").replace(['\u{3a9}', '\u{2126}'], "Ohm");
    (is_unit(&plain) || is_domain_unit(&plain)).then_some(plain)
}

/// Unit spellings that exist only while a `units("...")` domain is active
/// (v0.4.19; the interpreter's `UNIT_DOMAINS` owns what they mean, and a
/// test there keeps this list in step with it). They are NOT in `UNITS`: a
/// number followed by one is parsed as a unit literal either way, and
/// whether it resolves is a run-time question. This list only lets the
/// parser accept `x in kN`, where it would otherwise have to guess whether
/// an identifier after `in` is a unit. `x in N` was a parse error before
/// (nothing else consumes an `in` after an expression), so accepting it
/// moves no program that used to parse.
pub const DOMAIN_UNITS: &[&str] = &["kg", "N", "kN", "mN", "Pa", "kPa", "MPa", "GPa", "K", "T", "mT", "uT"];

pub fn is_domain_unit(s: &str) -> bool {
    DOMAIN_UNITS.contains(&s)
}

fn keyword(s: &str) -> Option<&'static str> {
    KEYWORDS.iter().find(|k| **k == s).copied()
}

struct Lexer<'a> {
    src: &'a [u8],
    chars: Vec<(usize, char)>,
    i: usize,
    line: u32,
    col: u32,
    line_start: usize,
    /// Set by a string lexer that ran off the end of the input without
    /// finding its closing quote; read (and cleared) by `lex_checked`.
    unterminated: bool,
}

/// A lexical problem that does not stop tokenising (see [`lex_checked`]).
#[derive(Clone, Debug, PartialEq)]
pub struct LexError {
    pub msg: String,
    /// Where the offending token STARTS (line/col are the opening position).
    pub span: Span,
}

impl<'a> Lexer<'a> {
    fn new(src: &'a str) -> Self {
        Lexer {
            src: src.as_bytes(),
            chars: src.char_indices().collect(),
            i: 0,
            line: 1,
            col: 1,
            line_start: 0,
            unterminated: false,
        }
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.i).map(|&(_, c)| c)
    }
    fn peek2(&self) -> Option<char> {
        self.chars.get(self.i + 1).map(|&(_, c)| c)
    }
    fn peek3(&self) -> Option<char> {
        self.chars.get(self.i + 2).map(|&(_, c)| c)
    }
    fn byte_pos(&self) -> usize {
        self.chars
            .get(self.i)
            .map(|&(b, _)| b)
            .unwrap_or(self.src.len())
    }
    fn bump(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.i += 1;
        if c == '\n' {
            self.line += 1;
            self.col = 1;
            self.line_start = self.byte_pos();
        } else {
            self.col += 1;
        }
        Some(c)
    }

    fn span(&self, start_byte: usize, start_line: u32, start_col: u32) -> Span {
        Span {
            start: start_byte,
            end: self.byte_pos(),
            line: start_line,
            col: start_col,
        }
    }

    fn rest_str(&self, from: usize, to: usize) -> String {
        String::from_utf8_lossy(&self.src[from..to]).into_owned()
    }
}

fn is_ident_start(c: char) -> bool {
    c == '_' || c.is_alphabetic()
}
fn is_ident_continue(c: char) -> bool {
    c == '_' || c.is_alphanumeric()
}

/// `end do` closes a block: the `do` there does not continue onto the next line.
fn ends_in_end_do(out: &[Token]) -> bool {
    matches!(out, [.., a, b] if a.tok == Tok::Keyword("end") && b.tok == Tok::Keyword("do"))
}

/// `request.by` ends its line: after a dot, a keyword is the name of a field.
fn ends_in_field(out: &[Token]) -> bool {
    matches!(out, [.., a, b] if a.tok == Tok::Op(".") && matches!(b.tok, Tok::Keyword(_)))
}

/// Should a newline be suppressed (treated as continuation) given the last
/// significant token emitted?
fn suppress_newline_after(t: &Tok) -> bool {
    match t {
        Tok::Op(op) => matches!(
            *op,
            "+" | "-" | "*" | "/" | "\\" | "^" | "=" | "<" | ">" | "|" | "&"
                | ":=" | "==" | "!=" | "<=" | ">=" | "+=" | "-=" | "*=" | "/=" | ".=" | "^=" | "=>"
                | ".*" | "./" | ".\\" | ".^" | ".*=" | "./=" | "|>" | "->" | "**" | "..." | "," | "(" | "[" | "{" | ":"
                | "||" | "&&" | "<<" | ">>"
        ),
        Tok::Keyword(k) => matches!(
            *k, "and" | "or" | "not" | "to" | "step" | "in" | "as" | "by" | "then" | "do"
        ),
        _ => false,
    }
}

/// Tokenize `src` into a vector ending in [`Tok::Eof`]. Never fails; lexical
/// problems surface as [`Tok::Unknown`] tokens.
pub fn lex(src: &str) -> Vec<Token> {
    lex_checked(src).0
}

/// Like [`lex`], but also reports lexical errors (currently: strings that
/// are never closed). The token stream is identical to `lex`'s, so tools
/// that must round-trip source (the formatter) are unaffected.
pub fn lex_checked(src: &str) -> (Vec<Token>, Vec<LexError>) {
    let mut lx = Lexer::new(src);
    let mut out: Vec<Token> = Vec::new();
    let mut errors: Vec<LexError> = Vec::new();

    // Track the last non-newline token to decide on continuations.
    let mut last_significant: Option<Tok> = None;

    loop {
        // skip spaces/tabs and carriage returns (not newlines)
        while matches!(lx.peek(), Some(' ') | Some('\t') | Some('\r')) {
            lx.bump();
        }

        let Some(c) = lx.peek() else { break };
        let (sb, sl, sc) = (lx.byte_pos(), lx.line, lx.col);

        // line comment
        if c == '#' {
            while let Some(ch) = lx.peek() {
                if ch == '\n' {
                    break;
                }
                lx.bump();
            }
            continue;
        }

        // newline
        if c == '\n' {
            lx.bump();
            let suppress = last_significant
                .as_ref()
                .map(suppress_newline_after)
                .unwrap_or(true) // suppress leading blank lines
                && !ends_in_end_do(&out)
                && !ends_in_field(&out)
                || ends_in_infix_xor(&out);
            if !suppress {
                out.push(Token {
                    tok: Tok::Newline,
                    span: lx.span(sb, sl, sc),
                });
                last_significant = Some(Tok::Newline);
            }
            continue;
        }

        // number
        if c.is_ascii_digit() || (c == '.' && lx.peek2().is_some_and(|d| d.is_ascii_digit())) {
            let tok = lex_number(&mut lx);
            let span = lx.span(sb, sl, sc);
            last_significant = Some(tok.clone());
            out.push(Token { tok, span });
            continue;
        }

        // ellipsis (comma-ellipsis ranges, `1, 2, ..., 50`): three dots.
        if c == '.' && lx.peek2() == Some('.') && lx.peek3() == Some('.') {
            lx.bump();
            lx.bump();
            lx.bump();
            let tok = Tok::Op("...");
            let span = lx.span(sb, sl, sc);
            last_significant = Some(tok.clone());
            out.push(Token { tok, span });
            continue;
        }

        // raw string: `r"..."`, verbatim to the interpreter.
        //
        // Double quote only. `r'` is already the ctranspose of a variable
        // named `r`, which is an ordinary thing to have in a language with
        // `A'` — not worth breaking to buy a second spelling of the same
        // literal.
        //
        // Only fires at a token boundary and only with the quote directly
        // after the `r`, so `rate` and `r = 1` still reach the identifier
        // branch below.
        // `r"""..."""` -- a raw string that CAN contain `"` (and `{...}`, and
        // backslashes): JSON, CSS and JS text, which `r"..."` cannot hold
        // because it ends at the first `"`. Only fires on three quotes right
        // after the `r`, so `r""` (empty raw string) is unchanged.
        if c == 'r'
            && lx.peek2() == Some('"')
            && lx.peek3() == Some('"')
            && lx.chars.get(lx.i + 3).map(|&(_, ch)| ch) == Some('"')
        {
            lx.bump(); // the `r`
            lx.bump();
            lx.bump();
            lx.bump(); // the three opening quotes
            let start = lx.byte_pos();
            let mut end = start;
            let mut closed = false;
            while let Some(ch) = lx.peek() {
                if ch == '"' && lx.peek2() == Some('"') && lx.peek3() == Some('"') {
                    // Longest match, as in Python: in a run of n >= 3
                    // quotes the first n-3 belong to the content, so
                    // `r"""say "hi""""` ends in a literal `"`.
                    let mut run = 3;
                    while lx.chars.get(lx.i + run).map(|&(_, c)| c) == Some('"') {
                        run += 1;
                    }
                    for _ in 0..run - 3 {
                        lx.bump();
                    }
                    end = lx.byte_pos();
                    lx.bump();
                    lx.bump();
                    lx.bump();
                    closed = true;
                    break;
                }
                lx.bump();
                end = lx.byte_pos();
            }
            let tok = Tok::RawStr(lx.rest_str(start, end));
            let span = lx.span(sb, sl, sc);
            if !closed {
                errors.push(LexError {
                    msg: format!("unterminated raw string starting at line {sl}:{sc} (missing closing \"\"\")"),
                    span,
                });
            }
            last_significant = Some(tok.clone());
            out.push(Token { tok, span });
            continue;
        }

        if c == 'r' && lx.peek2() == Some('"') {
            lx.bump(); // the `r`
            let tok = lex_raw_string(&mut lx);
            let span = lx.span(sb, sl, sc);
            if std::mem::take(&mut lx.unterminated) {
                errors.push(LexError {
                    msg: format!("unterminated raw string starting at line {sl}:{sc} (missing closing \")"),
                    span,
                });
            }
            last_significant = Some(tok.clone());
            out.push(Token { tok, span });
            continue;
        }

        // string
        if c == '"' || c == '\'' {
            // a lone `'` after a value is ctranspose, not a string. Decide by
            // the previous token: if it could end an expression, treat `'` as op.
            if c == '\'' && ends_expr(last_significant.as_ref()) {
                lx.bump();
                let tok = Tok::Op("'");
                let span = lx.span(sb, sl, sc);
                last_significant = Some(tok.clone());
                out.push(Token { tok, span });
                continue;
            }
            let tok = lex_string(&mut lx, c);
            let span = lx.span(sb, sl, sc);
            if std::mem::take(&mut lx.unterminated) {
                errors.push(LexError {
                    msg: format!("unterminated string starting at line {sl}:{sc} (missing closing {c})"),
                    span,
                });
            }
            last_significant = Some(tok.clone());
            out.push(Token { tok, span });
            continue;
        }

        // backtick-escaped name (v0.4.46): `` `end` `` is always a plain
        // identifier, never a keyword, so a reserved word can be a name.
        if c == '`' {
            lx.bump();
            let mut body = String::new();
            let mut closed = false;
            while let Some(ch) = lx.peek() {
                if ch == '\n' {
                    break;
                }
                lx.bump();
                if ch == '`' {
                    closed = true;
                    break;
                }
                body.push(ch);
            }
            let span = lx.span(sb, sl, sc);
            let shape_ok = {
                let mut it = body.chars();
                it.next().is_some_and(is_ident_start) && it.all(is_ident_continue)
            };
            let tok = if closed && shape_ok {
                Tok::Ident(body)
            } else {
                let msg = if !closed {
                    format!("unterminated backtick name starting at line {sl}:{sc} (missing closing `)")
                } else if body.is_empty() {
                    "empty backtick name: write the name between the backticks, as in `end`".to_string()
                } else {
                    format!(
                        "`{body}` is not a valid name: backticks may wrap only a plain identifier \
                         (letters, digits and underscore, not starting with a digit)"
                    )
                };
                errors.push(LexError { msg, span });
                Tok::Unknown('`')
            };
            last_significant = Some(tok.clone());
            out.push(Token { tok, span });
            continue;
        }

        // identifier / keyword
        if is_ident_start(c) {
            let start = lx.i;
            while lx.peek().is_some_and(is_ident_continue) {
                lx.bump();
            }
            let text = lx.rest_str(sb, lx.byte_pos());
            let _ = start;
            let tok = match keyword(&text) {
                Some(k) => Tok::Keyword(k),
                None => {
                    // A suffix touches the name. `!` directly before `=` is
                    // always `!=`, so `a!=b` stays not-equal; assign through
                    // the suffix with a space: `a! = 1`.
                    let sigil = match lx.peek() {
                        Some('$') => Some(Sigil::Text),
                        Some('%') => Some(Sigil::Whole),
                        Some('!') if lx.peek2() != Some('=') => Some(Sigil::Decimal),
                        _ => None,
                    };
                    match sigil {
                        Some(s) => {
                            lx.bump();
                            Tok::Suffixed(text, s)
                        }
                        None => Tok::Ident(text),
                    }
                }
            };
            let span = lx.span(sb, sl, sc);
            last_significant = Some(tok.clone());
            out.push(Token { tok, span });
            continue;
        }

        // operator (longest match)
        // `x .< 2`, `x .== y` as in Julia: every comparison of Qu already goes
        // element by element. Say so, and read on as if the dot were not there.
        if c == '.' {
            let op = match (lx.peek2(), lx.peek3()) {
                (Some('<'), Some('=')) => "<=",
                (Some('>'), Some('=')) => ">=",
                (Some('<'), _) => "<",
                (Some('>'), _) => ">",
                (Some('='), Some('=')) => "==",
                (Some('!' | '~'), Some('=')) => "!=",
                _ => "",
            };
            if !op.is_empty() {
                lx.bump();
                let msg = format!("write `{op}` without the dot: comparisons work element by element");
                errors.push(LexError { msg, span: lx.span(sb, sl, sc) });
                continue;
            }
        }

        if let Some(op) = match_operator(&lx) {
            for _ in 0..op.chars().count() {
                lx.bump();
            }
            let tok = Tok::Op(op);
            let span = lx.span(sb, sl, sc);
            last_significant = Some(tok.clone());
            out.push(Token { tok, span });
            continue;
        }

        // unknown
        lx.bump();
        // `25 °C` and `90°`, behind a number or the `in` of a conversion
        if c == '\u{b0}' && matches!(last_significant, Some(Tok::Int(_) | Tok::Float(_) | Tok::Keyword("in"))) {
            let scale = lx.peek().filter(|c| matches!(c, 'C' | 'F') && !lx.peek2().is_some_and(is_ident_continue));
            if scale.is_some() {
                lx.bump();
            }
            let tok = Tok::Ident(match scale {
                Some('C') => "degC",
                Some(_) => "degF",
                None => "deg",
            }.to_string());
            let span = lx.span(sb, sl, sc);
            last_significant = Some(tok.clone());
            out.push(Token { tok, span });
            continue;
        }
        let tok = Tok::Unknown(c);
        let span = lx.span(sb, sl, sc);
        last_significant = Some(tok.clone());
        out.push(Token { tok, span });
    }

    out.push(Token {
        tok: Tok::Eof,
        span: lx.span(lx.byte_pos(), lx.line, lx.col),
    });
    (out, errors)
}

/// `a xor` at the end of a line continues, like `a or`. `xor` is a plain
/// name elsewhere (`f = xor` ends its line), so it counts only when an
/// operand stands before it.
fn ends_in_infix_xor(out: &[Token]) -> bool {
    match out {
        [.., before, last] => {
            matches!(&last.tok, Tok::Ident(w) if w == "xor")
                && (ends_expr(Some(&before.tok)) || matches!(before.tok, Tok::Keyword("true" | "false")))
        }
        _ => false,
    }
}

/// Does the last token end an expression (so a following `'` is transpose)?
fn ends_expr(t: Option<&Tok>) -> bool {
    match t {
        Some(Tok::Int(_)) | Some(Tok::Float(_)) | Some(Tok::Imag(_))
        | Some(Tok::UnitLit(_, _)) | Some(Tok::Ident(_)) | Some(Tok::Suffixed(..)) | Some(Tok::Str(_))
        | Some(Tok::RawStr(_)) => true,
        Some(Tok::Op(op)) => matches!(*op, ")" | "]" | "}" | "'"),
        _ => false,
    }
}

fn match_operator(lx: &Lexer) -> Option<&'static str> {
    let a = lx.peek()?;
    let b = lx.peek2();
    let c = lx.peek3();
    for op in OPERATORS {
        let mut it = op.chars();
        let o0 = it.next().unwrap();
        if o0 != a {
            continue;
        }
        let o1 = match it.next() {
            None => return Some(op),
            Some(o1) => o1,
        };
        if Some(o1) != b {
            continue;
        }
        match it.next() {
            None => return Some(op),
            // A genuine 3-char operator (`.*=`, `./=`): only matches if the
            // third character is present too — without this arm, `match_operator`
            // used to only ever compare the first two characters of ANY
            // operator, so a 3-char op would incorrectly fire on just its
            // first two (e.g. `.*` alone would have matched `.*=`'s slot).
            Some(o2) => {
                if Some(o2) == c {
                    return Some(op);
                }
            }
        }
    }
    None
}

fn lex_number(lx: &mut Lexer) -> Tok {
    let start = lx.byte_pos();
    let mut is_float = false;

    // hex literal: `0x`/`0X` followed by at least one hex digit. Checked
    // before the decimal path below so a bare `0` isn't consumed first.
    if lx.peek() == Some('0')
        && matches!(lx.peek2(), Some('x') | Some('X'))
        && lx.peek3().is_some_and(|c| c.is_ascii_hexdigit())
    {
        lx.bump(); // 0
        lx.bump(); // x/X
        while lx.peek().is_some_and(|c| c.is_ascii_hexdigit() || c == '_') {
            lx.bump();
        }
        let digits = lx.rest_str(start + 2, lx.byte_pos()).replace('_', "");
        return match i64::from_str_radix(&digits, 16) {
            Ok(n) => Tok::Int(n),
            Err(_) => Tok::Unknown('x'),
        };
    }

    // integer part
    while lx.peek().is_some_and(|c| c.is_ascii_digit() || c == '_') {
        lx.bump();
    }
    // fraction
    if lx.peek() == Some('.') && lx.peek2().is_some_and(|c| c.is_ascii_digit()) {
        is_float = true;
        lx.bump(); // .
        while lx.peek().is_some_and(|c| c.is_ascii_digit() || c == '_') {
            lx.bump();
        }
    } else if lx.peek() == Some('.') && !lx.peek2().is_some_and(is_ident_start) {
        // trailing dot like `2.` (but not `2.field` / `2.method`)
        if lx.peek2() != Some('.') {
            is_float = true;
            lx.bump();
            while lx.peek().is_some_and(|c| c.is_ascii_digit() || c == '_') {
                lx.bump();
            }
        }
    }
    // exponent
    if matches!(lx.peek(), Some('e') | Some('E')) {
        let save = lx.i;
        lx.bump();
        if matches!(lx.peek(), Some('+') | Some('-')) {
            lx.bump();
        }
        if lx.peek().is_some_and(|c| c.is_ascii_digit()) {
            is_float = true;
            while lx.peek().is_some_and(|c| c.is_ascii_digit() || c == '_') {
                lx.bump();
            }
        } else {
            // not an exponent after all (e.g. `2eq`), roll back
            lx.i = save;
        }
    }

    let raw = lx.rest_str(start, lx.byte_pos()).replace('_', "");

    // imaginary suffix: `i` (math) or `j` (engineering/Python) are both accepted
    if matches!(lx.peek(), Some('i') | Some('j')) && !lx.peek2().is_some_and(is_ident_continue) {
        lx.bump();
        let v = raw.parse::<f64>().unwrap_or(f64::NAN);
        return Tok::Imag(v);
    }

    // Note: unit suffixes (`5 kHz`, `35 mOhm`) are recognized by the *parser*
    // from a numeric literal followed by a known unit name (see qu-syntax),
    // so that spacing is irrelevant and `2 x` is never mis-read as a unit.

    if is_float {
        Tok::Float(raw.parse::<f64>().unwrap_or(f64::NAN))
    } else {
        match raw.parse::<i64>() {
            Ok(n) => Tok::Int(n),
            Err(_) => Tok::Float(raw.parse::<f64>().unwrap_or(f64::NAN)),
        }
    }
}

fn lex_string(lx: &mut Lexer, quote: char) -> Tok {
    lx.bump(); // opening quote
    let start = lx.byte_pos();
    let mut end = start;
    let mut closed = false;
    while let Some(c) = lx.peek() {
        if c == '\\' {
            lx.bump();
            lx.bump();
            end = lx.byte_pos();
            continue;
        }
        if c == quote {
            end = lx.byte_pos();
            lx.bump();
            closed = true;
            break;
        }
        lx.bump();
        end = lx.byte_pos();
    }
    lx.unterminated = !closed;
    Tok::Str(lx.rest_str(start, end))
}

/// `r"..."` — everything up to the next `"`, with no escape handling at all.
///
/// Note the missing `if c == '\\'` arm that `lex_string` has: that arm is
/// the entire difference, and skipping it is what lets `r"C:\temp\new"`
/// arrive as a path rather than as a tab and a newline. It also means a raw
/// string cannot contain a double quote, and that a trailing backslash is
/// just a character — `r"C:\dir\"` is a path ending in a separator, where
/// Rust and Python both make that spelling a syntax error.
fn lex_raw_string(lx: &mut Lexer) -> Tok {
    lx.bump(); // opening quote
    let start = lx.byte_pos();
    let mut end = start;
    let mut closed = false;
    while let Some(c) = lx.peek() {
        if c == '"' {
            end = lx.byte_pos();
            lx.bump();
            closed = true;
            break;
        }
        lx.bump();
        end = lx.byte_pos();
    }
    lx.unterminated = !closed;
    Tok::RawStr(lx.rest_str(start, end))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(src: &str) -> Vec<Tok> {
        lex(src).into_iter().map(|t| t.tok).collect()
    }

    #[test]
    fn a_sign_spells_its_unit() {
        for (sign, plain) in [("µm", "um"), ("μs", "us"), ("µ", "u"), ("kΩ", "kOhm"), ("\u{2126}", "Ohm"), ("µT", "uT")] {
            assert_eq!(unit_of_sign(sign).as_deref(), Some(plain), "{sign}");
        }
        for other in ["um", "µx", "λ", "x"] {
            assert_eq!(unit_of_sign(other), None, "{other}");
        }
        let words = |src: &str| -> Vec<String> {
            lex(src).iter().filter_map(|t| if let Tok::Ident(w) = &t.tok { Some(w.clone()) } else { None }).collect()
        };
        assert_eq!(words("25 °C + 77°F + 90° + 3 °Cx + t in °C"), ["degC", "degF", "deg", "deg", "Cx", "t", "degC"]);
        assert!(lex("x°").iter().any(|t| t.tok == Tok::Unknown('°')));
    }

    #[test]
    fn arithmetic() {
        let k = kinds("x = 2 + 3*4");
        assert_eq!(
            k,
            vec![
                Tok::Ident("x".into()),
                Tok::Op("="),
                Tok::Int(2),
                Tok::Op("+"),
                Tok::Int(3),
                Tok::Op("*"),
                Tok::Int(4),
                Tok::Eof,
            ]
        );
    }

    #[test]
    fn floats_and_exponent() {
        assert_eq!(kinds("5e3")[0], Tok::Float(5000.0));
        assert_eq!(kinds("1.5")[0], Tok::Float(1.5));
        assert_eq!(kinds(".25")[0], Tok::Float(0.25));
        assert_eq!(kinds("42")[0], Tok::Int(42));
    }

    #[test]
    fn hex_literals() {
        assert_eq!(kinds("0xFF")[0], Tok::Int(255));
        assert_eq!(kinds("0xff")[0], Tok::Int(255));
        assert_eq!(kinds("0X1a")[0], Tok::Int(26));
        assert_eq!(kinds("0x00")[0], Tok::Int(0));
        assert_eq!(kinds("0xDEAD_BEEF")[0], Tok::Int(0xDEADBEEFu32 as i64));
        // a bare `0` followed by an identifier starting with `x` is NOT a hex
        // literal without a hex digit right after the `x` (e.g. `0 xhat`-style
        // adjacency stays two tokens, matching the unit-suffix precedent).
        let k = kinds("0xhat");
        assert_eq!(k[0], Tok::Int(0));
        assert_eq!(k[1], Tok::Ident("xhat".into()));
    }

    #[test]
    fn number_then_unit_word_are_separate_tokens() {
        // The lexer keeps them separate; the parser fuses number + unit name.
        let k = kinds("5 kHz");
        assert_eq!(k[0], Tok::Int(5));
        assert_eq!(k[1], Tok::Ident("kHz".into()));
        // adjacency without a space tokenizes the same way
        let k2 = kinds("200ms");
        assert_eq!(k2[0], Tok::Int(200));
        assert_eq!(k2[1], Tok::Ident("ms".into()));
        assert!(is_unit("kHz") && is_unit("mOhm") && !is_unit("x"));
    }

    #[test]
    fn raw_strings_keep_backslashes_and_braces_as_written() {
        assert_eq!(kinds(r#"r"C:\temp\new""#)[0], Tok::RawStr(r"C:\temp\new".into()));
        assert_eq!(kinds(r#"r"{a}""#)[0], Tok::RawStr("{a}".into()));
        // A trailing backslash cannot escape the closing quote, because no
        // escape handling runs inside a raw string at all.
        assert_eq!(kinds(r#"r"C:\dir\""#)[0], Tok::RawStr(r"C:\dir\".into()));
    }

    #[test]
    fn an_identifier_starting_with_r_is_not_a_raw_string() {
        // The raw-string branch fires only at a token boundary and only
        // with the quote directly after the `r`.
        assert_eq!(kinds("rate")[0], Tok::Ident("rate".into()));
        assert_eq!(kinds("r = 1")[0], Tok::Ident("r".into()));
        // `r'` stays transpose: raw strings are double-quote only.
        assert_eq!(kinds("r'")[1], Tok::Op("'"));
    }

    #[test]
    fn multichar_operators() {
        assert_eq!(kinds("a := b")[1], Tok::Op(":="));
        assert_eq!(kinds("a .* b")[1], Tok::Op(".*"));
        assert_eq!(kinds("a |> b")[1], Tok::Op("|>"));
        assert_eq!(kinds("a <= b")[1], Tok::Op("<="));
    }

    #[test]
    fn elementwise_and_power_compound_assign_operators() {
        // `.*=`/`./=` are genuine 3-char tokens — `match_operator` used to
        // only ever compare the first two characters of any candidate
        // operator, so before its fix these would have matched the
        // shorter `.*`/`./` slot instead (see `match_operator`'s own
        // doc comment). Checking these lex as ONE token (not `.*` then a
        // separate `=`) is the real regression coverage.
        assert_eq!(kinds("a .*= b")[1], Tok::Op(".*="));
        assert_eq!(kinds("a ./= b")[1], Tok::Op("./="));
        assert_eq!(kinds("a ^= b")[1], Tok::Op("^="));
        // and the plain (non-assign) elementwise/power operators are
        // still unaffected, still exactly 1 token each.
        assert_eq!(kinds("a .* b")[1], Tok::Op(".*"));
        assert_eq!(kinds("a ./ b")[1], Tok::Op("./"));
        assert_eq!(kinds("a ^ b")[1], Tok::Op("^"));
    }

    #[test]
    fn newline_continuation() {
        // binary operator at end of line suppresses the newline
        let k = kinds("a = 1 +\n2");
        assert!(!k.contains(&Tok::Newline));
        // a complete statement keeps its newline
        let k2 = kinds("a = 1\nb = 2");
        assert!(k2.contains(&Tok::Newline));
        // a keyword continues its line, a field named like one does not
        assert!(!kinds("for i in 1 to 9 by\n2").contains(&Tok::Newline));
        assert!(kinds("a = r.by\nb = 2").contains(&Tok::Newline));
        assert!(kinds("a = r.to\nb = 2").contains(&Tok::Newline));
    }

    #[test]
    fn string_and_transpose() {
        assert_eq!(kinds("\"hi {x}\"")[0], Tok::Str("hi {x}".into()));
        // trailing quote after an identifier is transpose, not a string
        let k = kinds("M'");
        assert_eq!(k[0], Tok::Ident("M".into()));
        assert_eq!(k[1], Tok::Op("'"));
    }

    #[test]
    fn comments_skipped() {
        let k = kinds("x = 1 # trailing\ny = 2");
        assert!(k.contains(&Tok::Ident("y".into())));
    }

    #[test]
    fn comma_ellipsis_range_tokens() {
        // ported from the retired root `qu-parser` scaffold's `test_ellipsis`
        // (see IMPL.md C1 gate item 4) — the one scenario it covered that
        // this crate's own suite didn't yet have a dedicated lexer-level test
        // for.
        let k = kinds("1, 2, ..., 50");
        assert_eq!(
            k,
            vec![
                Tok::Int(1),
                Tok::Op(","),
                Tok::Int(2),
                Tok::Op(","),
                Tok::Op("..."),
                Tok::Op(","),
                Tok::Int(50),
                Tok::Eof,
            ]
        );
    }
}

#[cfg(test)]
mod triple_raw_tests {
    use super::*;

    #[test]
    fn triple_quoted_raw_string_holds_quotes_and_braces() {
        let toks: Vec<Tok> = lex("r\"\"\"{\"a\":1}\"\"\"").into_iter().map(|t| t.tok).collect();
        assert_eq!(toks[0], Tok::RawStr("{\"a\":1}".into()));
    }

    #[test]
    fn unterminated_raw_triple_string_is_reported_at_its_opening() {
        let (_, errs) = lex_checked("x = 1\ny = r\"\"\"abc\nmore\n");
        assert_eq!(errs.len(), 1, "{errs:?}");
        assert!(errs[0].msg.contains("unterminated raw string starting at line 2:5"), "{:?}", errs[0]);
        assert_eq!((errs[0].span.line, errs[0].span.col), (2, 5));
    }

    #[test]
    fn unterminated_ordinary_and_single_raw_strings_are_reported() {
        let (_, e1) = lex_checked("s = \"abc\n");
        assert!(e1[0].msg.contains("unterminated string starting at line 1:5"), "{e1:?}");
        let (_, e2) = lex_checked("s = r\"abc\n");
        assert!(e2[0].msg.contains("unterminated raw string starting at line 1:5"), "{e2:?}");
        let (_, ok) = lex_checked("s = \"abc\"\nt = r\"x\"\nu = r\"\"\"y\"\"\"\n");
        assert!(ok.is_empty(), "{ok:?}");
    }

    #[test]
    fn triple_raw_string_may_end_in_a_quote_longest_match() {
        let (toks, errs) = lex_checked("r\"\"\"say \"hi\"\"\"\"");
        assert!(errs.is_empty(), "{errs:?}");
        assert_eq!(toks[0].tok, Tok::RawStr("say \"hi\"".into()));
    }

    #[test]
    fn a_dot_before_a_comparison_is_explained() {
        for (src, op) in [("x .< 2", "<"), ("x .>= 2", ">="), ("x .== y", "=="), ("x .!= y", "!="), ("x.~=y", "!=")] {
            let (_, errs) = lex_checked(src);
            assert_eq!(errs.len(), 1, "{src}: {errs:?}");
            assert!(errs[0].msg.contains(&format!("write `{op}` without the dot")), "{src}: {errs:?}");
        }
        for src in ["1.<2", "x .* y", "x.^2", "x.a > 2", "x .= 3", "x.' * y"] {
            assert!(lex_checked(src).1.is_empty(), "{src}");
        }
    }

    #[test]
    fn an_empty_raw_string_is_unchanged() {
        let toks: Vec<Tok> = lex("r\"\"").into_iter().map(|t| t.tok).collect();
        assert_eq!(toks[0], Tok::RawStr(String::new()));
    }
}
