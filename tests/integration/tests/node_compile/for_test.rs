//! `ForTest::testCompile` at twig/twig
//! 8e37d923b298a6a82023b741ec49db46bf443689. PHP compares the PHP source
//! each provider node compiles to; here templates that build the same
//! nodes render as real Twig renders them (the `ForTest/` templates of the
//! `node_compile*` sets of `tests/data/findings_templates.json`).
//!
//! `testConstructor` checks the nodes and attributes the constructor
//! keeps.
//!
//! Upstream: twig/twig tests/Node/ForTest.php

use twig::node::expression::{assign_context_variable, context_variable};
use twig::node::statement::{for_else, for_node, print};
use twig::{Attr, Key, Node};
#[test]
fn testCompile() {
    super::assert_renders_as_in_php("ForTest/");
}

#[test]
fn testConstructor() {
    let key_target = assign_context_variable(b"key", 1).expect("a variable");
    let value_target = assign_context_variable(b"item", 1).expect("a variable");
    let seq = context_variable(b"items", 1);
    let body = Node::list(vec![print(context_variable(b"foo", 1), 1)], 1);
    let node = for_node(
        key_target.clone(),
        value_target.clone(),
        seq.clone(),
        body.clone(),
        None,
        1,
    );
    node.set_attr("with_loop", Attr::Bool(false));

    super::assert_child(&node, "key_target", &key_target);
    super::assert_child(&node, "value_target", &value_target);
    super::assert_child(&node, "seq", &seq);
    super::assert_child(
        &node.get_node("body").expect("the body"),
        Key::Int(0),
        &body,
    );
    assert!(!node.has_node("else"));

    let else_node = for_else(print(context_variable(b"foo", 1), 1), 5);
    let node = for_node(
        key_target,
        value_target,
        seq,
        body,
        Some(else_node.clone()),
        1,
    );
    node.set_attr("with_loop", Attr::Bool(false));
    super::assert_child(&node, "else", &else_node);
}
