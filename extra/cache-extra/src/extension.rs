//! Port of `CacheExtension`: the `cache` tag's token parser, and the
//! compiler of its node (PHP's `CacheNode::compile()`).
//!
//! The build script includes this file, `node.rs` and `token_parser.rs`
//! to compile the test templates, with an `interpreted` of its own.
//!
//! Upstream: twig/cache-extra extra/cache-extra/CacheExtension.php

use std::rc::Rc;

use twig::compiler::Compiler;
use twig::extension::Extension;
use twig::interpreter::{Expression, Interpreter};
use twig::token_parser::TokenParser;
use twig::{Error, Node};

use crate::token_parser::CacheTokenParser;
use crate::{interpreted, node};

/// The extension's class.
pub const EXTENSION: &str = "Twig\\Extra\\Cache\\CacheExtension";

/// `CacheExtension`.
#[derive(Debug, Default)]
pub struct CacheExtension;

impl CacheExtension {
    /// `new CacheExtension()`.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

impl Extension for CacheExtension {
    fn name(&self) -> &'static str {
        EXTENSION
    }

    /// `getTokenParsers()`.
    fn token_parsers(&self) -> Vec<Rc<dyn TokenParser>> {
        vec![Rc::new(CacheTokenParser)]
    }

    fn string_coerced_child_names(&self, node: &Node) -> Vec<&'static str> {
        node::string_coerced_child_names(node)
    }

    fn compile_node(&self, compiler: &mut Compiler<'_>, node: &Node) -> Result<String, Error> {
        node::compile(compiler, node)
    }

    fn interpret_node(
        &self,
        interpreter: &mut Interpreter<'_>,
        node: &Node,
    ) -> Result<Expression, Error> {
        interpreted::node(interpreter, node)
    }
}
