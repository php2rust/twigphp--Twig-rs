//! `MacroTest::testCompile` at twig/twig
//! 8e37d923b298a6a82023b741ec49db46bf443689. PHP compares the PHP source
//! each provider node compiles to; here templates that build the same
//! nodes render as real Twig renders them (the `MacroTest/` templates of the
//! `node_compile*` sets of `tests/data/findings_templates.json`).
//!
//! PHP's `use_yield = false` case is the `node_compile_no_yield` set: the
//! Rust port always collects output, so both cases render the same way.
//!
//! `testConstructor` checks the nodes and attributes the constructor
//! keeps.
//!
//! Upstream: twig/twig tests/Node/MacroTest.php

use twig::Attr;
use twig::node::expression::{array, constant, context_variable};
use twig::node::statement::{body, macro_node, text};
#[test]
fn testCompile() {
    super::assert_renders_as_in_php("MacroTest/");
}

#[test]
fn testConstructor() {
    let body = body(vec![text(b"foo", 1)], 0);
    let arguments = array(
        vec![context_variable(b"foo", 1), constant(Attr::Null, 1)],
        1,
    );
    let node = macro_node(b"foo", body.clone(), arguments.clone(), 1, None).expect("a node");

    super::assert_child(&node, "body", &body);
    super::assert_child(&node, "arguments", &arguments);
    assert_eq!(super::str_attr(&node, "name"), b"foo");
}
