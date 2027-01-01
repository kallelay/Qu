//! `const` (§11): a name declared `const` cannot be written again in the
//! scope that holds it. Enforced since v0.4.40; before, `const` was a plain
//! assignment.

use super::*;

/// One live constant: its name, the call depth it lives at (0 is the module
/// level) and the line that declared it.
pub(crate) struct ConstDecl {
    pub(crate) depth: usize,
    pub(crate) name: String,
    pub(crate) line: u32,
}

impl Interp {
    /// The depth a write to `name` would land in -- the rule `var_put` follows.
    fn write_depth(&self, name: &str) -> usize {
        match self.frames.last() {
            None => 0,
            Some(frame) if frame.contains_key(name) => self.frames.len(),
            Some(_) if self.writes_to_global(name) => 0,
            Some(_) => self.frames.len(),
        }
    }

    /// The line of the constant a write to `name` would hit, if any. A name
    /// whose variable is gone (cleared) is no longer a constant.
    fn const_line(&self, name: &str) -> Option<u32> {
        let depth = self.write_depth(name);
        let decl = self.consts.iter().find(|c| c.depth == depth && c.name == name)?;
        self.var_get(name).map(|_| decl.line)
    }

    fn refuse_const(&self, name: &str) -> R<()> {
        match self.const_line(name) {
            None => Ok(()),
            Some(line) => e(format!(
                "`{name}` is a constant (declared with `const` on line {line}) and cannot be assigned -- use another name, or declare it without `const`"
            )),
        }
    }

    pub(crate) fn declare_const(&mut self, name: &str, v: Value) -> R<()> {
        let line = self.current_line;
        // The same statement running again (a loop, a re-run) is fine; a
        // second declaration elsewhere is an assignment under another name.
        if self.const_line(name).is_some_and(|l| l != line) {
            self.refuse_const(name)?;
        }
        self.var_set(name, v)?;
        let depth = self.write_depth(name);
        self.consts.retain(|c| !(c.depth == depth && c.name == name));
        self.consts.push(ConstDecl { depth, name: name.to_string(), line });
        Ok(())
    }

    /// Refuse the statement if it would write a constant. Called only when
    /// some constant exists.
    pub(crate) fn check_const_writes(&self, s: &Stmt) -> R<()> {
        match s {
            Stmt::Assign { name, .. }
            | Stmt::FieldAssign { name, .. }
            | Stmt::IndexAssign { name, .. }
            | Stmt::PathAssign { name, .. }
            | Stmt::Deferred { name, .. }
            | Stmt::LazyAssign { name, .. }
            | Stmt::Declare { name, .. }
            | Stmt::Contract { name, .. }
            | Stmt::UnitDecl { name, .. } => self.refuse_const(name),
            // A `ref` would be a second name through which it could change.
            Stmt::RefAssign { name, rhs } => {
                self.refuse_const(name)?;
                match rhs {
                    Expr::Name(target) => self.refuse_const(target),
                    _ => Ok(()),
                }
            }
            Stmt::For { var, .. } | Stmt::ParallelFor { var, .. } => self.refuse_const(var),
            _ => Ok(()),
        }
    }

    /// Does this loop body assign a constant? The fast loop paths do not go
    /// through `exec`, so a loop that does must take the ordinary path, where
    /// it is refused.
    pub(crate) fn body_writes_const(&self, body: &[Stmt]) -> bool {
        !self.consts.is_empty()
            && body.iter().any(|s| {
                self.check_const_writes(s).is_err()
                    || match s {
                        Stmt::If { then, else_, .. } => self.body_writes_const(then) || self.body_writes_const(else_),
                        _ => false,
                    }
            })
    }
}
