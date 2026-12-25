//! `BlockTest::testCompile` at twig/twig
//! 8e37d923b298a6a82023b741ec49db46bf443689. PHP compares the PHP source
//! each provider node compiles to; here templates that build the same
//! nodes render as real Twig renders them (the `BlockTest/` templates of the
//! `node_compile*` sets of `tests/data/findings_templates.json`).
//!
//! `testConstructor` checks the nodes and attributes the constructor
//! keeps.
//!
//! Upstream: twig/twig tests/Node/BlockTest.php

use twig::node::statement::{block, text};
#[test]
fn testCompile() {
    super::assert_renders_as_in_php("BlockTest/");
}

#[test]
fn testConstructor() {
    let body = text(b"foo", 1);
    let node = block(b"foo", body.clone(), 1);

    super::assert_child(&node, "body", &body);
    assert_eq!(super::str_attr(&node, "name"), b"foo");
}
