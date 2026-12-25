//! `FunctionTest::testCompile` at twig/twig
//! 8e37d923b298a6a82023b741ec49db46bf443689. PHP compares the PHP source
//! each provider node compiles to; here templates that build the same
//! nodes render as real Twig renders them (the `FunctionTest/` templates of the
//! `node_compile_callables*` sets of `tests/data/findings_templates.json`).
//!
//! The functions describe the arguments they receive
//! (`src/node_compile.rs`, the recorder's `NodeCompileExtension`). Injected
//! values come from the `Call` in Rust.
//!
//! `testConstructor` checks the nodes and attributes the constructor
//! keeps.
//!
//! Upstream: twig/twig tests/Node/Expression/FunctionTest.php

use std::rc::Rc;

use twig::node::expression::function;
use twig::{Node, NodeClass, TwigCallable};
#[test]
fn testCompile() {
    super::assert_renders_as_in_php("FunctionTest/");
}

#[test]
fn testConstructor() {
    let args = Node::empty(0);
    let node = function(
        NodeClass::FunctionExpression,
        Rc::new(TwigCallable::function("function", None)),
        args.clone(),
        1,
    );

    assert_eq!(super::str_attr(&node, "name"), b"function");
    super::assert_child(&node, "arguments", &args);
}
