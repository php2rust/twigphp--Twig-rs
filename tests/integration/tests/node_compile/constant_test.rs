//! `ConstantTest::testCompile` at twig/twig
//! 8e37d923b298a6a82023b741ec49db46bf443689. PHP compares the PHP source
//! each provider node compiles to; here templates that build the same
//! nodes render as real Twig renders them (the `ConstantTest/` templates of the
//! `node_compile*` sets of `tests/data/findings_templates.json`).
//!
//! `testConstructor` checks the nodes and attributes the constructor
//! keeps.
//!
//! Upstream: twig/twig tests/Node/Expression/ConstantTest.php

use twig::node::expression::constant;
#[test]
fn testCompile() {
    super::assert_renders_as_in_php("ConstantTest/");
}

#[test]
fn testConstructor() {
    let node = constant("foo", 1);

    assert_eq!(super::str_attr(&node, "value"), b"foo");
}
