//! `SetTest::testCompile` at twig/twig
//! 8e37d923b298a6a82023b741ec49db46bf443689. PHP compares the PHP source
//! each provider node compiles to; here templates that build the same
//! nodes render as real Twig renders them (the `SetTest/` templates of the
//! `node_compile*` sets of `tests/data/findings_templates.json`).
//!
//! Case 2 (`use_yield = false`) is the `node_compile_no_yield` set: the
//! Rust port always collects output. The safe-capture cases also render
//! under HTML auto-escaping (`node_compile_html`).
//!
//! `testConstructor` checks the nodes and attributes the constructor
//! keeps.
//!
//! Upstream: twig/twig tests/Node/SetTest.php

use twig::Node;
use twig::node::expression::{assign_context_variable, constant};
use twig::node::statement::set;
#[test]
fn testCompile() {
    super::assert_renders_as_in_php("SetTest/");
}

#[test]
fn testConstructor() {
    let names = Node::list(
        vec![assign_context_variable(b"foo", 1).expect("a variable")],
        1,
    );
    let values = Node::list(vec![constant("foo", 1)], 1);
    let node = set(false, names.clone(), values.clone(), 1).expect("a node");

    super::assert_child(&node, "names", &names);
    super::assert_child(&node, "values", &values);
    assert!(!super::bool_attr(&node, "capture"));
}
