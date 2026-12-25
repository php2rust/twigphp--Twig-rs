//! `TestTest::testCompile` at twig/twig
//! 8e37d923b298a6a82023b741ec49db46bf443689. PHP compares the PHP source
//! each provider node compiles to; here templates that build the same
//! nodes render as real Twig renders them (the `TestTest/` templates of the
//! `node_compile_callables*` sets of `tests/data/findings_templates.json`).
//!
//! The tests log the arguments they receive; `nc_test_log()` prints the
//! log.
//!
//! `testConstructor` checks the nodes and attributes the constructor
//! keeps.
//!
//! Upstream: twig/twig tests/Node/Expression/TestTest.php

use std::rc::Rc;

use twig::node::expression::{constant, test};
use twig::{Node, NodeClass, TwigCallable};
#[test]
fn testCompile() {
    super::assert_renders_as_in_php("TestTest/");
}

#[test]
fn testConstructor() {
    let expr = constant("foo", 1);
    let args = Node::empty(0);
    let node = test(
        NodeClass::TestExpression,
        expr.clone(),
        Rc::new(TwigCallable::test("test_name", None)),
        Some(args.clone()),
        1,
    )
    .expect("a node");

    super::assert_child(&node, "node", &expr);
    super::assert_child(&node, "arguments", &args);
    assert_eq!(super::str_attr(&node, "name"), b"test_name");
}
