//! `AssignContextVariableTest::testCompile` at twig/twig
//! 8e37d923b298a6a82023b741ec49db46bf443689. PHP compares the PHP source
//! each provider node compiles to; here templates that build the same
//! nodes render as real Twig renders them (the `AssignContextVariableTest/` templates of the
//! `node_compile*` sets of `tests/data/findings_templates.json`).
//!
//! `testConstructor` checks the nodes and attributes the constructor
//! keeps.
//!
//! Upstream: twig/twig tests/Node/Expression/Variable/AssignContextVariableTest.php

use twig::node::expression::assign_context_variable;
#[test]
fn testCompile() {
    super::assert_renders_as_in_php("AssignContextVariableTest/");
}

#[test]
fn testConstructor() {
    let node = assign_context_variable(b"foo", 1).expect("a node");

    assert_eq!(super::str_attr(&node, "name"), b"foo");
}
