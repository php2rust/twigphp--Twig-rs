//! `ArrayTest::testCompile` at twig/twig
//! 8e37d923b298a6a82023b741ec49db46bf443689. PHP compares the PHP source
//! each provider node compiles to; here templates that build the same
//! nodes render as real Twig renders them (the `ArrayTest/` templates of the
//! `node_compile*` sets of `tests/data/findings_templates.json`).
//!
//! `testConstructor` checks the nodes and attributes the constructor
//! keeps.
//!
//! Upstream: twig/twig tests/Node/Expression/ArrayTest.php

use twig::Key;
use twig::node::expression::{array, constant};
#[test]
fn testCompile() {
    super::assert_renders_as_in_php("ArrayTest/");
}

#[test]
fn testConstructor() {
    let foo = constant("bar", 1);
    let node = array(vec![constant("foo", 1), foo.clone()], 1);

    super::assert_child(&node, Key::Int(1), &foo);
}
