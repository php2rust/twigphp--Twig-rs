//! Templates that are only known when the program runs.
//!
//! [`crate::compiler`] turns a template into Rust code, which needs rustc,
//! so it works in a build script only. `createTemplate()` and
//! `template_from_string()` can get a template from a database or from a
//! user. For those, this module makes the same program from closures: an
//! [`Interpreter`] reads the parsed [`Node`] tree once and gives an
//! [`InterpretedTemplate`], which implements
//! [`CompiledTemplate`](crate::template::CompiledTemplate) like the
//! generated code. Each node class does what its compiled code does, in the
//! same order and with the same functions of [`crate::runtime`]. The
//! integration tests run each template with both.
//!
//! - [`functions`]: the Rust functions of the filters, functions and tests.
//! - [`Frame`]: what a running template has in scope.
//! - [`Expression`] and [`Statement`]: what a node becomes. An extension
//!   with node classes of its own makes them in
//!   [`crate::extension::Extension::interpret_node`] and
//!   [`crate::extension::Extension::interpret_statement`], or gives them to
//!   [`tags`].
//!
//! Upstream: none

mod expression;
mod frame;
pub mod functions;
mod module;
mod statement;
pub mod tags;

use std::collections::HashMap;

pub use frame::{Expression, Flow, Frame, Statement};
pub use module::InterpretedTemplate;
pub(crate) use module::Program;
use php2rs_compatibility_tools::value::Value;

use crate::environment::Environment;
use crate::error::Error;
use crate::node::Node;

type R<T = Value> = Result<T, Error>;

/// What the code being read has in scope.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Scope {
    /// A method of the template.
    Method,
    /// An arrow function: its calls do not change the line of the method.
    Arrow,
}

/// Reads the nodes of one template (the counterpart of
/// [`crate::compiler::Compiler`]; the fields with the same names have the
/// same meaning).
pub struct Interpreter<'a> {
    env: &'a Environment,
    var_name_salt: usize,
    /// The variables of the method, by name.
    slots: HashMap<Vec<u8>, usize>,
    /// The template line of the running statement, when it has one.
    statement_line: Option<i64>,
    /// The template line of the last debug info of the module.
    last_debug_line: i64,
    /// The template line of the last debug info of the running statement:
    /// that of the statement, or of a node of its expression.
    expression_line: i64,
    scope: Scope,
    /// How deep [`Self::expression`] is: 0 outside an expression.
    expression_depth: usize,
    /// The variables of the null-safe accesses of the outermost expression.
    null_safe_slots: Vec<usize>,
    /// How many `for` loops are around the running statement.
    loops: usize,
}

impl<'a> Interpreter<'a> {
    fn new(env: &'a Environment) -> Self {
        Self {
            env,
            var_name_salt: 0,
            slots: HashMap::new(),
            statement_line: None,
            last_debug_line: -1,
            expression_line: -1,
            scope: Scope::Method,
            expression_depth: 0,
            null_safe_slots: Vec::new(),
            loops: 0,
        }
    }

    #[must_use]
    pub const fn environment(&self) -> &Environment {
        self.env
    }

    /// `getVarName()`.
    fn variable_name(&mut self) -> Vec<u8> {
        self.var_name_salt += 1;
        format!("_v{}", self.var_name_salt).into_bytes()
    }

    /// `addDebugInfo()` at the start of a statement, before its expressions
    /// are read: the template line that the statement gives to
    /// [`Frame::set_line`] when it starts.
    #[must_use]
    pub fn debug_info(&mut self, node: &Node) -> i64 {
        let line = node.line();
        self.statement_line = Some(line);
        self.last_debug_line = line;
        self.expression_line = line;
        line
    }

    /// `addDebugInfo()` inside an expression: for a node of another
    /// template line, PHP continues the code on a new line, which it maps
    /// to that template line.
    fn expression_debug_info(&mut self, node: &Node) {
        if self.statement_line.is_some() {
            self.expression_line = node.line();
            self.last_debug_line = node.line();
        }
    }

    /// The template line of a call whose code started at the expression
    /// line `started`, as PHP runs a call at the line where its code
    /// starts. `None` when the statement and its expression are on one
    /// line.
    fn call_line(&self, started: i64) -> Option<i64> {
        let changes = self.scope == Scope::Method
            && self
                .statement_line
                .is_some_and(|line| line != started || line != self.expression_line);
        changes.then_some(started)
    }
}
