//! `DoTest::testCompile` at twig/twig
//! 8e37d923b298a6a82023b741ec49db46bf443689. PHP compares the PHP source
//! each provider node compiles to; here templates that build the same
//! nodes render as real Twig renders them (the `DoTest/` templates of the
//! `node_compile*` sets of `tests/data/findings_templates.json`).
//!
//! `testConstructor` checks the nodes and attributes the constructor
//! keeps.
//!
//! Upstream: twig/twig tests/Node/DoTest.php

use twig::node::expression::constant;
use twig::node::statement::do_node;
#[test]
fn testCompile() {
    super::assert_renders_as_in_php("DoTest/");
}

#[test]
fn testConstructor() {
    let expr = constant("foo", 1);
    let node = do_node(expr.clone(), 1);

    super::assert_child(&node, "expr", &expr);
}
