//! `ParentTest::testCompile` at twig/twig
//! 8e37d923b298a6a82023b741ec49db46bf443689. PHP compares the PHP source
//! each provider node compiles to; here templates that build the same
//! nodes render as real Twig renders them (the `ParentTest/` templates of the
//! `node_compile*` sets of `tests/data/findings_templates.json`).
//!
//! `testConstructor` checks the nodes and attributes the constructor
//! keeps.
//!
//! Upstream: twig/twig tests/Node/Expression/ParentTest.php

use twig::node::expression::parent;
#[test]
fn testCompile() {
    super::assert_renders_as_in_php("ParentTest/");
}

#[test]
fn testConstructor() {
    let node = parent(b"foo", 1);

    assert_eq!(super::str_attr(&node, "name"), b"foo");
}
