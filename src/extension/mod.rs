//! Port of Twig\Extension\ExtensionInterface.php and Twig\ExtensionSet.php.
//!
//! The extensions an environment holds and the registry of their filters,
//! functions, tests, tag parsers, expression parsers and node visitors.
//!
//! `getOperators()` (deprecated since 3.21) is not ported; the
//! undefined-callable callbacks are the environment's. The runtime part of an extension's callables
//! is the Rust function each callable names (see [`TwigCallable`]).
//!
//! Upstream: twig/twig src/Extension/ExtensionInterface.php src/Extension/AbstractExtension.php src/ExtensionSet.php src/Extension/GlobalsInterface.php

pub mod attribute;
pub mod core;
pub mod debug;
pub mod escaper;
pub mod optimizer;
pub mod profiler;
pub mod runtime_extension;
pub mod sandbox;
pub mod sandbox_bridge;
pub mod staging;
pub mod string_loader;

use std::any::Any;
use std::cell::OnceCell;
use std::collections::HashMap;
use std::rc::Rc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_deprecation_contracts::trigger_deprecation;

use crate::callable::TwigCallable;
use crate::compiler::Compiler;
use crate::environment::Environment;
use crate::error::Error;
use crate::expression_parser::{ExpressionParser, ExpressionParsers};
use crate::interpreter::functions::{self, NamedFunction};
use crate::interpreter::{Expression, Interpreter, Statement, tags};
use crate::node::Node;
use crate::node_visitor::NodeVisitor;
use crate::token_parser::TokenParser;

/// `ExtensionInterface`: what an extension adds to the template language.
pub trait Extension: Any {
    /// The PHP class name (`Twig\Extension\CoreExtension`).
    fn name(&self) -> &str;

    /// The error the getters of PHP's extension throw when it is
    /// initialized (`AttributeExtension`'s `LogicException`); the
    /// environment gives it when it is made.
    fn check(&self) -> Result<(), Error> {
        Ok(())
    }

    fn token_parsers(&self) -> Vec<Rc<dyn TokenParser>> {
        Vec::new()
    }

    fn filters(&self) -> Vec<TwigCallable> {
        Vec::new()
    }

    fn functions(&self) -> Vec<TwigCallable> {
        Vec::new()
    }

    fn tests(&self) -> Vec<TwigCallable> {
        Vec::new()
    }

    fn expression_parsers(&self) -> Vec<ExpressionParser> {
        Vec::new()
    }

    /// `getNodeVisitors()`: new visitors (one set for each parser).
    fn node_visitors(&self) -> Vec<Box<dyn NodeVisitor>> {
        Vec::new()
    }

    /// `GlobalsInterface::getGlobals()`.
    fn globals(&self) -> PhpArray {
        PhpArray::new()
    }

    /// The extension as a [`sandbox::SandboxExtension`]
    /// (`getExtension(SandboxExtension::class)`).
    fn sandbox(&self) -> Option<&sandbox::SandboxExtension> {
        None
    }

    /// The extension's profile hooks (`enter()` and `leave()`), which a
    /// template compiled with its profile nodes calls
    /// ([`profiler::ProfilerExtension`] and its subclasses).
    fn profiler(&self) -> Option<&dyn profiler::ProfilerHooks> {
        None
    }

    /// `getStringCoercedChildNames()` of an expression node class of the
    /// extension ([`crate::node::expression::extension_expression`]) that
    /// implements `CoercesChildrenToStringInterface`: the children the
    /// sandbox checks as strings.
    fn string_coerced_child_names(&self, node: &Node) -> Vec<&'static str> {
        let _ = node;
        Vec::new()
    }

    /// `compile()` of an expression node class of the extension
    /// ([`crate::node::expression::extension_expression`]): the Rust
    /// expression of type `rt::Value` the node becomes. The code runs in
    /// a compiled template method, with `env`, `this`, `context`,
    /// `macros`, `blocks` and `__line` in scope (see
    /// [`Compiler::expr`] and [`Compiler::capture`] for its children).
    fn compile_node(&self, compiler: &mut Compiler<'_>, node: &Node) -> Result<String, Error> {
        let _ = compiler;
        Err(Error::logic(format!(
            "The extension \"{}\" does not compile the node \"{}\".",
            self.name(),
            String::from_utf8_lossy(
                &node
                    .attr("class")
                    .and_then(|a| a.to_php_string())
                    .unwrap_or_default()
            )
        )))
    }

    /// `compile()` of a statement node class of the extension
    /// ([`crate::node::statement::extension_node`] and
    /// [`crate::node::statement::extension_output_node`]): writes the
    /// node's Rust statements with [`Compiler::write_line`]. The code runs
    /// in a compiled template method, with `env`, `this` (the
    /// `rt::Rc<rt::Template>`), `context` (mutable), `macros`, `blocks`
    /// (`&rt::Blocks`), `out` (the `&mut Vec<u8>` output) and `__line`
    /// in scope; errors leave with `?`. [`Compiler::add_debug_info`],
    /// [`Compiler::expr`], [`Compiler::capture`] and
    /// [`Compiler::subcompile`] compile the node's children.
    fn compile_statement(&self, compiler: &mut Compiler<'_>, node: &Node) -> Result<(), Error> {
        let _ = compiler;
        Err(Error::logic(format!(
            "The extension \"{}\" does not compile the node \"{}\".",
            self.name(),
            String::from_utf8_lossy(
                &node
                    .attr("class")
                    .and_then(|a| a.to_php_string())
                    .unwrap_or_default()
            )
        )))
    }

    /// [`Self::compile_node`] for a template that is read at run time
    /// ([`crate::interpreter`]): the expression that does what the compiled
    /// code does. The default is an error, so a template with the node
    /// cannot be read at run time.
    fn interpret_node(
        &self,
        interpreter: &mut Interpreter<'_>,
        node: &Node,
    ) -> Result<Expression, Error> {
        let _ = interpreter;
        Err(not_interpreted(self.name(), node))
    }

    /// The Rust functions behind [`Self::filters`], [`Self::functions`] and
    /// [`Self::tests`], for a template that is read at run time
    /// ([`crate::interpreter`]). [`crate::named_functions`] writes the
    /// list. The default has none: the program then gives them to
    /// [`crate::interpreter::functions::add`].
    fn named_functions(&self) -> &'static [NamedFunction] {
        &[]
    }

    /// [`Self::compile_statement`] for a template that is read at run time
    /// ([`crate::interpreter`]). [`Interpreter::debug_info`],
    /// [`Interpreter::expression`], [`Interpreter::capture`] and
    /// [`Interpreter::statement`] read the node's children, in the order in
    /// which `compile_statement` compiles them. The default uses the
    /// function that the program gave to [`tags::add`].
    fn interpret_statement(
        &self,
        interpreter: &mut Interpreter<'_>,
        node: &Node,
    ) -> Result<Statement, Error> {
        let class = node.attr_bytes("class").unwrap_or_default();
        str::from_utf8(&class)
            .ok()
            .and_then(tags::find)
            .map_or_else(
                || Err(not_interpreted(self.name(), node)),
                |read| read(interpreter, node),
            )
    }

    /// `$object->$method(...$arguments)` of a template, for a method that
    /// calls a `\Closure` it is given: a template's arrow function needs its
    /// environment ([`crate::runtime::call_arrow`]), which
    /// [`php2rs_compatibility_tools::value::PhpObject::call_method`] does not have. Asked only when
    /// one of the arguments is a `\Closure`; `None` for the methods that the
    /// extension does not answer for.
    fn call_method(
        &self,
        env: &Environment,
        object: &Value,
        method: &str,
        arguments: &[Value],
    ) -> Option<Result<Value, Error>> {
        let _ = (env, object, method, arguments);
        None
    }

    /// The extension as its Rust type, for a callable on the extension
    /// object (`[$this, 'method']`) that reads the object's state: the
    /// callable finds it with [`crate::Environment::extension`], then
    /// `as_any()?.downcast_ref()`.
    fn as_any(&self) -> Option<&dyn Any> {
        None
    }
}

/// The error for a node class that works in compiled templates only.
fn not_interpreted(extension: &str, node: &Node) -> Error {
    let class = node
        .attr("class")
        .and_then(|a| a.to_php_string())
        .unwrap_or_default();
    Error::syntax(
        format!(
            "The extension \"{extension}\" does not support the node \"{}\" in a template that is read at run time.",
            String::from_utf8_lossy(&class)
        ),
        node.line(),
        node.source_context(),
    )
}

/// `$array = array_merge($array, $other)`: integer keys are numbered
/// again.
pub(crate) fn array_merge(array: &mut PhpArray, other: &PhpArray) {
    for (key, value) in other.iter() {
        match key {
            Key::Int(_) => {
                let _ = array.push(value.clone());
            }
            Key::Str(_) => array.insert(key.clone(), value.clone()),
        }
    }
}

/// Callables by name, in PHP array order: a later definition with the
/// same name replaces the earlier one in its place.
#[derive(Default)]
pub(crate) struct CallableMap {
    items: Vec<Rc<TwigCallable>>,
    by_name: HashMap<Vec<u8>, usize>,
    /// Names with `*`: the pattern parts and the callable.
    dynamic: Vec<(Vec<Vec<u8>>, Rc<TwigCallable>)>,
}

impl CallableMap {
    fn add(&mut self, callable: TwigCallable) {
        let name = callable.name().to_vec();
        let callable = Rc::new(callable);
        if name.contains(&b'*') {
            let parts: Vec<Vec<u8>> = name.split(|&b| b == b'*').map(<[u8]>::to_vec).collect();
            if let Some(slot) = self.dynamic.iter_mut().find(|(p, _)| *p == parts) {
                slot.1 = callable.clone();
            } else {
                self.dynamic.push((parts, callable.clone()));
            }
        }
        if let Some(&i) = self.by_name.get(&name) {
            self.items[i] = callable;
        } else {
            self.by_name.insert(name, self.items.len());
            self.items.push(callable);
        }
    }

    /// `getFilter()` / `getFunction()` / `getTest()`.
    pub(crate) fn get(&self, name: &[u8]) -> Option<Rc<TwigCallable>> {
        if let Some(&i) = self.by_name.get(name) {
            return Some(self.items[i].clone());
        }
        for (parts, callable) in &self.dynamic {
            if let Some(matches) = match_dynamic(parts, name) {
                return Some(Rc::new(callable.with_dynamic_arguments(
                    name,
                    callable.name(),
                    matches,
                )));
            }
        }
        None
    }

    /// The callables, in order.
    pub(crate) fn callables(&self) -> impl Iterator<Item = &TwigCallable> {
        self.items.iter().map(Rc::as_ref)
    }

    /// The names, in order (`array_keys()`).
    pub(crate) fn names(&self) -> Vec<Vec<u8>> {
        self.items.iter().map(|c| c.name().to_vec()).collect()
    }
}

/// `preg_match('#^a(.*?)b(.*?)c$#', $name)`: the captures, or `None`.
fn match_dynamic(parts: &[Vec<u8>], name: &[u8]) -> Option<Vec<Vec<u8>>> {
    let (first, rest) = parts.split_first()?;
    let tail = name.strip_prefix(first.as_slice())?;
    let mut captures = Vec::new();
    if match_rest(rest, tail, &mut captures) {
        Some(captures)
    } else {
        None
    }
}

/// Lazy `(.*?)` matching, with backtracking, as PCRE does it.
fn match_rest(parts: &[Vec<u8>], text: &[u8], captures: &mut Vec<Vec<u8>>) -> bool {
    let Some((literal, rest)) = parts.split_first() else {
        return text.is_empty();
    };
    for len in 0..=text.len() {
        if text[len..].starts_with(literal) {
            captures.push(text[..len].to_vec());
            if match_rest(rest, &text[len + literal.len()..], captures) {
                return true;
            }
            captures.pop();
        }
    }
    false
}

/// What the extensions define: `ExtensionSet`'s properties that
/// `initExtensions()` fills.
#[derive(Default)]
pub(crate) struct Definitions {
    pub(crate) filters: CallableMap,
    pub(crate) functions: CallableMap,
    pub(crate) tests: CallableMap,
    token_parsers: Vec<(String, Rc<dyn TokenParser>)>,
    expression_parsers: ExpressionParsers,
}

impl Definitions {
    /// `initExtension()` for each of these extensions, in order.
    fn of<'a>(extensions: impl Iterator<Item = &'a dyn Extension>) -> Self {
        let mut definitions = Self::default();
        for extension in extensions {
            functions::add(extension.named_functions());
            for filter in extension.filters() {
                definitions.filters.add(filter);
            }
            for function in extension.functions() {
                definitions.functions.add(function);
            }
            for test in extension.tests() {
                definitions.tests.add(test);
            }
            for parser in extension.token_parsers() {
                let tag = parser.tag().to_owned();
                let mut parsers = definitions.token_parsers.iter_mut();
                if let Some(slot) = parsers.find(|(t, _)| *t == tag) {
                    slot.1 = parser;
                } else {
                    definitions.token_parsers.push((tag, parser));
                }
            }
            definitions
                .expression_parsers
                .add(extension.expression_parsers());
        }
        definitions
    }
}

/// `ExtensionSet`: the extensions, and everything they define.
///
/// The definitions are read from the extensions at their first use, as PHP
/// does: an environment that only renders compiled templates never needs
/// them.
pub struct ExtensionSet {
    extensions: Vec<Rc<dyn Extension>>,
    definitions: OnceCell<Definitions>,
    /// The first error of [`Extension::check`].
    init_error: Option<Error>,
    /// `$staging`: what was added to the environment itself, read after
    /// the extensions.
    staging: Option<Rc<staging::StagingExtension>>,
}

impl ExtensionSet {
    /// The set of these extensions, in order.
    #[must_use]
    pub fn new(extensions: Vec<Rc<dyn Extension>>) -> Self {
        Self::with_staging(extensions, None)
    }

    /// The set of these extensions, then of the staging extension, which
    /// [`Self::extensions`] does not list.
    #[must_use]
    pub fn with_staging(
        extensions: Vec<Rc<dyn Extension>>,
        staging: Option<Rc<staging::StagingExtension>>,
    ) -> Self {
        let init_error = extensions
            .iter()
            .find_map(|extension| extension.check().err());
        Self {
            extensions,
            definitions: OnceCell::new(),
            init_error,
            staging,
        }
    }

    /// The definitions, read from the extensions at the first call
    /// (`initExtensions()`).
    pub(crate) fn definitions(&self) -> &Definitions {
        self.definitions.get_or_init(|| {
            let staging = self.staging.iter().map(|s| &**s as &dyn Extension);
            Definitions::of(self.extensions.iter().map(|e| &**e).chain(staging))
        })
    }

    /// The error an extension gave when it was initialized.
    #[must_use]
    pub const fn init_error(&self) -> Option<&Error> {
        self.init_error.as_ref()
    }

    /// `hasExtension()`, by class name.
    pub fn has_extension(&self, name: &str) -> bool {
        self.extensions.iter().any(|e| e.name() == name)
    }

    /// `getExtension($class)`, when there is one.
    pub fn extension(&self, name: &str) -> Option<Rc<dyn Extension>> {
        self.extensions.iter().find(|e| e.name() == name).cloned()
    }

    /// `getExtension($class)`: the extension registered under this class
    /// (a leading `\` is ignored), else upstream's `RuntimeError`.
    ///
    /// # Errors
    ///
    /// When no extension has this class.
    pub fn get_extension(&self, class: &str) -> Result<Rc<dyn Extension>, Error> {
        let class = class.trim_start_matches('\\');
        self.extension(class).ok_or_else(|| {
            Error::runtime(
                format!("The \"{class}\" extension is not enabled."),
                -1,
                None,
            )
        })
    }

    /// `getExtensions()`.
    #[must_use]
    pub fn extensions(&self) -> &[Rc<dyn Extension>] {
        &self.extensions
    }

    /// `getExtension(SandboxExtension::class)`, when there is one.
    pub fn sandbox(&self) -> Option<&sandbox::SandboxExtension> {
        self.extensions.iter().find_map(|e| e.sandbox())
    }

    pub fn filter(&self, name: &[u8]) -> Option<Rc<TwigCallable>> {
        self.definitions().filters.get(name)
    }

    pub fn function(&self, name: &[u8]) -> Option<Rc<TwigCallable>> {
        self.definitions().functions.get(name)
    }

    pub fn test(&self, name: &[u8]) -> Option<Rc<TwigCallable>> {
        self.definitions().tests.get(name)
    }

    /// `getTokenParser()`.
    pub fn token_parser(&self, tag: &[u8]) -> Option<Rc<dyn TokenParser>> {
        self.definitions()
            .token_parsers
            .iter()
            .find(|(t, _)| t.as_bytes() == tag)
            .map(|(_, p)| p.clone())
    }

    /// The tags, in order.
    pub fn token_parser_tags(&self) -> Vec<Vec<u8>> {
        self.definitions()
            .token_parsers
            .iter()
            .map(|(t, _)| t.as_bytes().to_vec())
            .collect()
    }

    /// `getExpressionParsers()`.
    pub fn expression_parsers(&self) -> &ExpressionParsers {
        &self.definitions().expression_parsers
    }

    /// `getGlobals()`: the extensions' globals merged in order.
    pub fn globals(&self) -> PhpArray {
        let mut globals = PhpArray::new();
        for extension in &self.extensions {
            let extension_globals = extension.globals();
            for key in extension_globals.keys() {
                if let Key::Int(name) = key {
                    trigger_deprecation(
                        b"twig/twig",
                        b"3.32",
                        format!(
                            "Using the integer name \"{name}\" for a global in extension \"{}\" is deprecated as Twig might reindex it; Twig 4.0 will preserve it. Use a non-integer name instead.",
                            extension.name()
                        )
                        .as_bytes(),
                    );
                }
            }
            array_merge(&mut globals, &extension_globals);
        }
        globals
    }

    /// `getNodeVisitors()`: new visitors, in extension order.
    pub fn node_visitors(&self) -> Vec<Box<dyn NodeVisitor>> {
        self.extensions
            .iter()
            .flat_map(|e| e.node_visitors())
            .chain(self.staging.iter().flat_map(|s| s.node_visitors()))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parts(pattern: &str) -> Vec<Vec<u8>> {
        pattern.split('*').map(|p| p.as_bytes().to_vec()).collect()
    }

    #[test]
    fn dynamic_names_match_lazily() {
        assert_eq!(
            match_dynamic(&parts("foo_*_bar"), b"foo_a_b_bar"),
            Some(vec![b"a_b".to_vec()])
        );
        assert_eq!(
            match_dynamic(&parts("*_*"), b"a_b_c"),
            Some(vec![b"a".to_vec(), b"b_c".to_vec()])
        );
        assert_eq!(match_dynamic(&parts("foo_*"), b"bar_x"), None);
        assert_eq!(match_dynamic(&parts("*"), b""), Some(vec![Vec::new()]));
    }
}
