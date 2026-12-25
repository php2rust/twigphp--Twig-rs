//! `FilterTest::testCompile` at twig/twig
//! 8e37d923b298a6a82023b741ec49db46bf443689. PHP compares the PHP source
//! each provider node compiles to; here templates that build the same
//! nodes render as real Twig renders them (the `FilterTest/` templates of the
//! `node_compile_callables*` sets of `tests/data/findings_templates.json`).
//!
//! The filters describe the arguments they receive (`src/node_compile.rs`,
//! the recorder's `NodeCompileExtension`). In Rust a filter reads the
//! environment, context, charset and sandbox state from its `Call`; a PHP
//! static method, extension method, closure or `__callStatic` is a Rust
//! function.
//!
//! `testConstructor` checks the nodes and attributes the constructor
//! keeps.
//!
//! Upstream: twig/twig tests/Node/Expression/FilterTest.php

use std::rc::Rc;

use twig::node::expression::{constant, filter};
use twig::{Node, NodeClass, TwigCallable};
#[test]
fn testCompile() {
    super::assert_renders_as_in_php("FilterTest/");
}

#[test]
fn testCompileWithWrongNamedArgumentName() {
    super::assert_renders_as_in_php("FilterTest/wrong_named");
}

#[test]
fn testCompileWithMissingNamedArgument() {
    super::assert_renders_as_in_php("FilterTest/missing_named");
}

#[test]
fn testConstructor() {
    let expr = constant("foo", 1);
    let args = Node::empty(0);
    let node = filter(
        NodeClass::FilterExpression,
        expr.clone(),
        Rc::new(TwigCallable::filter("upper", None)),
        args.clone(),
        1,
    )
    .expect("a node");

    super::assert_child(&node, "node", &expr);
    assert_eq!(super::str_attr(&node, "name"), b"upper");
    super::assert_child(&node, "arguments", &args);
}
