//! `GetAttrTest::testCompile` at twig/twig
//! 8e37d923b298a6a82023b741ec49db46bf443689. PHP compares the PHP source
//! each provider node compiles to; here templates that build the same
//! nodes render as real Twig renders them (the `GetAttrTest/` templates of the
//! `node_compile_callables*` sets of `tests/data/findings_templates.json`).
//!
//! `NodeCompileObject` (`src/node_compile.rs`) has a property, a method
//! that describes its arguments and methods that return the object, for the
//! null-safe chains. The strict cases are the
//! `node_compile_callables_strict` set.
//!
//! `testConstructor` checks the nodes and attributes the constructor
//! keeps.
//!
//! Upstream: twig/twig tests/Node/Expression/GetAttrTest.php

use twig::node::expression::{ARRAY_CALL, array, constant, context_variable, get_attr};
#[test]
fn testCompile() {
    super::assert_renders_as_in_php("GetAttrTest/");
}

#[test]
fn testConstructor() {
    let expr = context_variable(b"foo", 1);
    let attr = constant("bar", 1);
    let args = array(Vec::new(), 1);
    args.add_element(context_variable(b"foo", 1), None);
    args.add_element(constant("bar", 1), None);
    let node = get_attr(
        expr.clone(),
        attr.clone(),
        Some(args.clone()),
        ARRAY_CALL,
        1,
        false,
    );

    super::assert_child(&node, "node", &expr);
    super::assert_child(&node, "attribute", &attr);
    super::assert_child(&node, "arguments", &args);
    assert_eq!(super::str_attr(&node, "type"), ARRAY_CALL.as_bytes());
    assert!(!super::bool_attr(&node, "null_safe"));
}
