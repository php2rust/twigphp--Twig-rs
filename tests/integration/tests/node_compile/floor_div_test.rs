//! `FloorDivTest::testCompile` at twig/twig
//! 8e37d923b298a6a82023b741ec49db46bf443689. PHP compares the PHP source
//! each provider node compiles to; here templates that build the same
//! nodes render as real Twig renders them (the `FloorDivTest/` templates of the
//! `node_compile*` sets of `tests/data/findings_templates.json`).
//!
//! `testConstructor` checks the nodes and attributes the constructor
//! keeps.
//!
//! Upstream: twig/twig tests/Node/Expression/Binary/FloorDivTest.php

use twig::NodeClass;
use twig::node::expression::{binary, constant};
#[test]
fn testCompile() {
    super::assert_renders_as_in_php("FloorDivTest/");
}

#[test]
fn testConstructor() {
    let left = constant(1, 1);
    let right = constant(2, 1);
    let node = binary(NodeClass::FloorDivBinary, left.clone(), right.clone(), 1).expect("a node");

    super::assert_child(&node, "left", &left);
    super::assert_child(&node, "right", &right);
}
