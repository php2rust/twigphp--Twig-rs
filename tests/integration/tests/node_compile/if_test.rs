//! `IfTest::testCompile` at twig/twig
//! 8e37d923b298a6a82023b741ec49db46bf443689. PHP compares the PHP source
//! each provider node compiles to; here templates that build the same
//! nodes render as real Twig renders them (the `IfTest/` templates of the
//! `node_compile*` sets of `tests/data/findings_templates.json`).
//!
//! `testConstructor` checks the nodes and attributes the constructor
//! keeps.
//!
//! Upstream: twig/twig tests/Node/IfTest.php

use twig::Node;
use twig::node::expression::{constant, context_variable};
use twig::node::statement::{if_node, print};
#[test]
fn testCompile() {
    super::assert_renders_as_in_php("IfTest/");
}

#[test]
fn testConstructor() {
    let t = Node::list(
        vec![constant(true, 1), print(context_variable(b"foo", 1), 1)],
        1,
    );
    let node = if_node(t.clone(), None, 1).expect("a node");

    super::assert_child(&node, "tests", &t);
    assert!(!node.has_node("else"));

    let else_node = print(context_variable(b"bar", 1), 1);
    let node = if_node(t, Some(else_node.clone()), 1).expect("a node");
    super::assert_child(&node, "else", &else_node);
}
