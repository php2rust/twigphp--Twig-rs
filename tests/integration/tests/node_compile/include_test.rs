//! `IncludeTest::testCompile` at twig/twig
//! 8e37d923b298a6a82023b741ec49db46bf443689. PHP compares the PHP source
//! each provider node compiles to; here templates that build the same
//! nodes render as real Twig renders them (the `IncludeTest/` templates of the
//! `node_compile*` sets of `tests/data/findings_templates.json`).
//!
//! `testConstructor` checks the nodes and attributes the constructor
//! keeps.
//!
//! Upstream: twig/twig tests/Node/IncludeTest.php

use twig::node::expression::{array, constant};
use twig::node::statement::include;
#[test]
fn testCompile() {
    super::assert_renders_as_in_php("IncludeTest/");
}

#[test]
fn testConstructor() {
    let expr = constant("foo.twig", 1);
    let node = include(expr.clone(), None, false, false, 1);

    assert!(!node.has_node("variables"));
    super::assert_child(&node, "expr", &expr);
    assert!(!super::bool_attr(&node, "only"));

    let vars = array(vec![constant("foo", 1), constant(true, 1)], 1);
    let node = include(expr, Some(vars.clone()), true, false, 1);
    super::assert_child(&node, "variables", &vars);
    assert!(super::bool_attr(&node, "only"));
}
