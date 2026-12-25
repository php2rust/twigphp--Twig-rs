//! `RawTest::testCompile` at twig/twig
//! 8e37d923b298a6a82023b741ec49db46bf443689. PHP compares the PHP source
//! each provider node compiles to; here templates that build the same
//! nodes render as real Twig renders them (the `RawTest/` templates of the
//! `node_compile*` sets of `tests/data/findings_templates.json`).
//!
//! `testConstructor` checks the nodes and attributes the constructor
//! keeps.
//!
//! Upstream: twig/twig tests/Node/Expression/Filter/RawTest.php

use twig::node::expression::{constant, raw_filter};
#[test]
fn testCompile() {
    super::assert_renders_as_in_php("RawTest/");
}

#[test]
fn testConstructor() {
    let node = constant("foo", 12);
    let filter = raw_filter(node.clone());

    assert_eq!(filter.line(), 12);
    assert_eq!(super::str_attr(&filter, "name"), b"raw");
    assert_eq!(
        super::str_attr(
            &filter.get_node("filter").expect("the filter name"),
            "value"
        ),
        b"raw"
    );
    super::assert_child(&filter, "node", &node);
    assert_eq!(
        filter.get_node("arguments").expect("the arguments").count(),
        0
    );
}
