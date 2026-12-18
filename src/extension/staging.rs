//! Port of Twig\Extension\StagingExtension.php.
//!
//! The filters, functions, tests, tags and node visitors added to the
//! environment itself
//! ([`crate::Environment::add_filter`] and the other `add_*` methods).
//! The extension set reads it after the other extensions, so what it holds
//! replaces their callables and tags of the same name.
//!
//! A node visitor is added as a function that makes it: each parse gets
//! a set of its own (see [`Extension::node_visitors`]).
//!
//! Upstream: twig/twig src/Extension/StagingExtension.php

use std::rc::Rc;

use crate::callable::TwigCallable;
use crate::error::Error;
use crate::extension::Extension;
use crate::node_visitor::NodeVisitor;
use crate::token_parser::TokenParser;

/// Makes a node visitor for one parse.
pub type NodeVisitorFactory = Rc<dyn Fn() -> Box<dyn NodeVisitor>>;

/// `StagingExtension`.
#[derive(Clone, Default)]
pub struct StagingExtension {
    functions: Vec<TwigCallable>,
    filters: Vec<TwigCallable>,
    visitors: Vec<NodeVisitorFactory>,
    token_parsers: Vec<Rc<dyn TokenParser>>,
    tests: Vec<TwigCallable>,
}

/// Adds the callable; a second one with its name is a `LogicException`.
fn add(items: &mut Vec<TwigCallable>, callable: TwigCallable, kind: &str) -> Result<(), Error> {
    if items.iter().any(|c| c.name() == callable.name()) {
        return Err(Error::logic(format!(
            "{kind} \"{}\" is already registered.",
            String::from_utf8_lossy(callable.name())
        )));
    }
    items.push(callable);
    Ok(())
}

impl StagingExtension {
    /// `addFunction()`.
    ///
    /// # Errors
    ///
    /// A `LogicException` when a function with this name is already
    /// registered.
    pub fn add_function(&mut self, function: TwigCallable) -> Result<(), Error> {
        add(&mut self.functions, function, "Function")
    }

    /// `addFilter()`.
    ///
    /// # Errors
    ///
    /// A `LogicException` when a filter with this name is already
    /// registered.
    pub fn add_filter(&mut self, filter: TwigCallable) -> Result<(), Error> {
        add(&mut self.filters, filter, "Filter")
    }

    /// `addNodeVisitor()`.
    pub fn add_node_visitor(&mut self, visitor: NodeVisitorFactory) {
        self.visitors.push(visitor);
    }

    /// `addTokenParser()`.
    ///
    /// # Errors
    ///
    /// A `LogicException` when a parser for this tag is already
    /// registered.
    pub fn add_token_parser(&mut self, parser: Rc<dyn TokenParser>) -> Result<(), Error> {
        if self.token_parsers.iter().any(|p| p.tag() == parser.tag()) {
            return Err(Error::logic(format!(
                "Tag \"{}\" is already registered.",
                parser.tag()
            )));
        }
        self.token_parsers.push(parser);
        Ok(())
    }

    /// `addTest()`.
    ///
    /// # Errors
    ///
    /// A `LogicException` when a test with this name is already
    /// registered.
    pub fn add_test(&mut self, test: TwigCallable) -> Result<(), Error> {
        add(&mut self.tests, test, "Test")
    }
}

impl Extension for StagingExtension {
    fn name(&self) -> &'static str {
        "Twig\\Extension\\StagingExtension"
    }

    fn token_parsers(&self) -> Vec<Rc<dyn TokenParser>> {
        self.token_parsers.clone()
    }

    fn filters(&self) -> Vec<TwigCallable> {
        self.filters.clone()
    }

    fn functions(&self) -> Vec<TwigCallable> {
        self.functions.clone()
    }

    fn tests(&self) -> Vec<TwigCallable> {
        self.tests.clone()
    }

    fn node_visitors(&self) -> Vec<Box<dyn NodeVisitor>> {
        self.visitors.iter().map(|make| make()).collect()
    }
}
