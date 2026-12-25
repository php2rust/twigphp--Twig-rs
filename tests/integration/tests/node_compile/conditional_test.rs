//! `ConditionalTest::testCompile` at twig/twig
//! 8e37d923b298a6a82023b741ec49db46bf443689. PHP compares the PHP source
//! each provider node compiles to; here templates that build the same
//! nodes render as real Twig renders them (the `ConditionalTest/` templates of the
//! `node_compile*` sets of `tests/data/findings_templates.json`).
//!
//! `testConstructor` checks the nodes and attributes the constructor
//! keeps.
//!
//! Upstream: twig/twig tests/Node/Expression/ConditionalTest.php

use symfony_deprecation_contracts::collect;
use twig::node::expression::{conditional_expression, constant};
#[test]
fn testCompile() {
    super::assert_renders_as_in_php("ConditionalTest/");
}

#[test]
fn testConstructor() {
    let expr1 = constant(1, 1);
    let expr2 = constant(2, 1);
    let expr3 = constant(3, 1);
    // `@group legacy`: the class is deprecated
    let (node, _) =
        collect(|| conditional_expression(expr1.clone(), expr2.clone(), expr3.clone(), 1));

    super::assert_child(&node, "expr1", &expr1);
    super::assert_child(&node, "expr2", &expr2);
    super::assert_child(&node, "expr3", &expr3);
}
