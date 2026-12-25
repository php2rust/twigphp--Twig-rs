//! `EmbedTest::testCompile` at twig/twig
//! 8e37d923b298a6a82023b741ec49db46bf443689. PHP compares the PHP source
//! each provider node compiles to; here templates that build the same
//! nodes render as real Twig renders them (the `EmbedTest/` templates of the
//! `node_compile*` sets of `tests/data/findings_templates.json`).
//!
//! `testConstructor` checks the nodes and attributes the constructor
//! keeps.
//!
//! Upstream: twig/twig tests/Node/EmbedTest.php

use twig::node::expression::{array, constant};
use twig::node::statement::embed;
#[test]
fn testCompile() {
    super::assert_renders_as_in_php("EmbedTest/");
}

#[test]
fn testConstructor() {
    let node = embed(b"foo.twig", 0, None, false, false, 1);

    assert!(!node.has_node("variables"));
    assert_eq!(super::str_attr(&node, "name"), b"foo.twig");
    assert_eq!(super::int_attr(&node, "index"), 0);
    assert!(!super::bool_attr(&node, "only"));
    assert!(!super::bool_attr(&node, "ignore_missing"));

    let vars = array(vec![constant("foo", 1), constant(true, 1)], 1);
    let node = embed(b"bar.twig", 1, Some(vars.clone()), true, false, 1);
    super::assert_child(&node, "variables", &vars);
    assert!(super::bool_attr(&node, "only"));
    assert_eq!(super::str_attr(&node, "name"), b"bar.twig");
    assert_eq!(super::int_attr(&node, "index"), 1);
}
