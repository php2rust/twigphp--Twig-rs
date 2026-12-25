//! `ConditionalTernaryTest::testCompile` at twig/twig
//! 8e37d923b298a6a82023b741ec49db46bf443689. PHP compares the PHP source
//! each provider node compiles to; here templates that build the same
//! nodes render as real Twig renders them (the `ConditionalTernaryTest/` templates of the
//! `node_compile*` sets of `tests/data/findings_templates.json`).
//!
//! `testConstructor` checks the nodes and attributes the constructor
//! keeps.
//!
//! Upstream: twig/twig tests/Node/Expression/Ternary/ConditionalTernaryTest.php

use twig::node::expression::{conditional_ternary, constant};
#[test]
fn testCompile() {
    super::assert_renders_as_in_php("ConditionalTernaryTest/");
}

#[test]
fn testConstructor() {
    let test = constant(1, 1);
    let left = constant(2, 1);
    let right = constant(3, 1);
    let node = conditional_ternary(test.clone(), left.clone(), right.clone(), 1);

    super::assert_child(&node, "test", &test);
    super::assert_child(&node, "left", &left);
    super::assert_child(&node, "right", &right);
}
