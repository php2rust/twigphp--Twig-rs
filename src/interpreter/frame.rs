//! What a method of an interpreted template has in scope, and the
//! expressions and statements that run in it.
//!
//! Upstream: none

use std::rc::Rc;
use std::{fmt, mem};

use php2rs_compatibility_tools::value::Value;

use crate::call_stack::with_room;
use crate::environment::Environment;
use crate::error::Error;
use crate::runtime as rt;
use crate::runtime::profiler::Entered;
use crate::template::{Blocks, Context, Macros, Template};

type R<T = Value> = Result<T, Error>;

/// The variables of a running method of an interpreted template: those
/// that the code of a compiled template has in scope.
pub struct Frame<'a> {
    pub env: &'a Environment,
    /// The template whose method runs.
    pub this: &'a Rc<Template>,
    pub context: Context,
    pub blocks: &'a Blocks,
    pub macros: Macros,
    /// The output.
    pub out: &'a mut Vec<u8>,
    /// The template line of the statement that runs (`__line`).
    line: i64,
    /// The PHP variables that are not in the context, by their slot.
    locals: Vec<Value>,
    /// The profiles that are not left yet, by the name of their variable.
    profiles: Vec<(Vec<u8>, Entered)>,
}

impl<'a> Frame<'a> {
    pub(super) fn new(
        env: &'a Environment,
        this: &'a Rc<Template>,
        context: Context,
        blocks: &'a Blocks,
        out: &'a mut Vec<u8>,
    ) -> Self {
        Self {
            env,
            this,
            context,
            blocks,
            macros: this.macros(),
            out,
            line: -1,
            locals: Vec::new(),
            profiles: Vec::new(),
        }
    }

    /// The frame of an arrow function, with what it keeps of the frame that
    /// made it.
    pub(super) const fn of_arrow(
        env: &'a Environment,
        this: &'a Rc<Template>,
        context: Context,
        blocks: &'a Blocks,
        macros: Macros,
        locals: Vec<Value>,
        out: &'a mut Vec<u8>,
    ) -> Self {
        Self {
            env,
            this,
            context,
            blocks,
            macros,
            out,
            line: -1,
            locals,
            profiles: Vec::new(),
        }
    }

    /// The template line of the statement that runs, for the error that
    /// leaves the method.
    pub(super) const fn line(&self) -> i64 {
        self.line
    }

    /// The statement of this template line starts
    /// ([`super::Interpreter::debug_info`]).
    pub fn set_line(&mut self, line: i64) {
        self.line = rt::line(line);
    }

    pub(super) fn locals(&self) -> &[Value] {
        &self.locals
    }

    pub(super) fn local(&self, slot: usize) -> Value {
        self.locals.get(slot).cloned().unwrap_or_default()
    }

    pub(super) fn take_local(&mut self, slot: usize) -> Value {
        self.locals.get_mut(slot).map_or(Value::Null, mem::take)
    }

    pub(super) fn set_local(&mut self, slot: usize, value: Value) {
        if self.locals.len() <= slot {
            self.locals.resize(slot + 1, Value::Null);
        }
        if let Some(local) = self.locals.get_mut(slot) {
            *local = value;
        }
    }

    pub(super) fn enter_profile(&mut self, variable: &[u8], entered: Entered) {
        self.profiles.push((variable.to_vec(), entered));
    }

    pub(super) fn leave_profile(&mut self, variable: &[u8]) -> Option<Entered> {
        let position = self.profiles.iter().rposition(|(n, _)| n == variable)?;
        Some(self.profiles.remove(position).1)
    }

    /// What `body` writes, in place of writing it to the output.
    pub fn captured(&mut self, body: &Statement) -> R<Vec<u8>> {
        let outer = mem::take(self.out);
        let result = body.run(self);
        let captured = mem::replace(self.out, outer);
        result.map(|_| captured)
    }
}

/// How a statement ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flow {
    /// The next statement runs.
    Next,
    /// PHP's `break $levels;`.
    Break(usize),
    /// PHP's `continue $levels;`.
    Continue(usize),
}

type EvalFn = dyn Fn(&mut Frame<'_>) -> R + Send + Sync;
type RunFn = dyn Fn(&mut Frame<'_>) -> R<Flow> + Send + Sync;

/// An expression of an interpreted template.
pub struct Expression(Box<EvalFn>);

impl Expression {
    /// The expression with the value that `eval` gives.
    pub fn new(eval: impl Fn(&mut Frame<'_>) -> R + Send + Sync + 'static) -> Self {
        Self(Box::new(eval))
    }

    /// A constant.
    pub fn constant(value: Value) -> Self {
        Self::new(move |_| Ok(value.clone()))
    }

    /// The value in this frame.
    pub fn eval(&self, frame: &mut Frame<'_>) -> R {
        with_room(|| (self.0)(frame))
    }
}

impl fmt::Debug for Expression {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Expression").finish_non_exhaustive()
    }
}

/// The expressions inside go one level deeper each.
impl Drop for Expression {
    fn drop(&mut self) {
        let eval = mem::replace(&mut self.0, Box::new(|_| Ok(Value::Null)));
        with_room(|| drop(eval));
    }
}

/// A statement of an interpreted template.
pub struct Statement(Box<RunFn>);

impl Statement {
    /// The statement that does what `run` does.
    pub fn new(run: impl Fn(&mut Frame<'_>) -> R<()> + Send + Sync + 'static) -> Self {
        Self::with_flow(move |frame| run(frame).map(|()| Flow::Next))
    }

    /// A statement that can leave a loop around it: one with other
    /// statements inside gives their [`Flow`].
    pub fn with_flow(run: impl Fn(&mut Frame<'_>) -> R<Flow> + Send + Sync + 'static) -> Self {
        Self(Box::new(run))
    }

    /// A statement that does nothing.
    pub fn nothing() -> Self {
        Self::with_flow(|_| Ok(Flow::Next))
    }

    /// These statements in their order, until one leaves a loop.
    pub fn sequence(mut statements: Vec<Self>) -> Self {
        if statements.len() == 1
            && let Some(only) = statements.pop()
        {
            return only;
        }
        Self::with_flow(move |frame| {
            for statement in &statements {
                let flow = statement.run(frame)?;
                if flow != Flow::Next {
                    return Ok(flow);
                }
            }
            Ok(Flow::Next)
        })
    }

    /// Runs the statement in this frame.
    pub fn run(&self, frame: &mut Frame<'_>) -> R<Flow> {
        with_room(|| (self.0)(frame))
    }
}

impl fmt::Debug for Statement {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Statement").finish_non_exhaustive()
    }
}

/// The statements inside go one level deeper each.
impl Drop for Statement {
    fn drop(&mut self) {
        let run = mem::replace(&mut self.0, Box::new(|_| Ok(Flow::Next)));
        with_room(|| drop(run));
    }
}
