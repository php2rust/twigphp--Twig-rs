//! NodeVisitor/CorrectnessTest.php at twig/twig 8e37d923b298a6a82023b741ec49db46bf443689.
//! Names and assertions are PHPUnit's; data-provider rows are written out
//! as cases of one test. `assertEquals()` on two nodes is
//! [`crate::php_equals::assert_php_equals`].
//!
//! Upstream: twig/twig tests/NodeVisitor/CorrectnessTest.php

#[expect(
    clippy::disallowed_types,
    reason = "shared PHP object handles and template sources (see the items that use it)"
)]
use std::sync::Arc;

use twig::error::ErrorKind;
use twig::node::{Node, expression, statement};
use twig::node_visitor::correctness::CorrectnessNodeVisitor;
use twig::node_visitor::{self, NodeVisitor};
use twig::{Environment, Source};

use crate::php_equals::assert_php_equals;

/// `traverse()`: the node as the body of a child template, through a
/// traverser with the correctness visitor only.
#[expect(
    clippy::disallowed_types,
    reason = "the template Source is shared by its tokens, nodes, errors and template, like the PHP object"
)]
fn traverse(input: Node) -> Result<Node, twig::Error> {
    let source = Arc::new(Source::new("", "index"));
    let module = statement::module(
        statement::body(vec![input], 0),
        Some(expression::constant("parent", 1)),
        Node::empty(0),
        statement::macros(Vec::new()).unwrap(),
        Node::empty(0),
        Node::empty(0),
        &source,
    )
    .unwrap();
    let env = Environment::default();
    let mut visitors: Vec<Box<dyn NodeVisitor>> = vec![Box::new(CorrectnessNodeVisitor::default())];
    let module = node_visitor::traverse(&env, &mut visitors, module)?;
    Ok(module.get_node("body").unwrap().get_node("0").unwrap())
}

fn text(data: &str) -> Node {
    statement::text(data.as_bytes(), 1)
}

#[test]
fn testFilterBodyNodes() {
    let inputs = [
        Node::list(
            vec![statement::set(false, Node::empty(0), Node::empty(0), 1).unwrap()],
            0,
        ),
        Node::list(
            vec![
                statement::set(
                    true,
                    Node::empty(0),
                    Node::list(vec![Node::list(vec![text("foo")], 0)], 0),
                    1,
                )
                .unwrap(),
            ],
            0,
        ),
    ];
    for input in inputs {
        // upstream's `$expected` is the input object itself
        let expected = input.clone();
        let result = traverse(input).unwrap_or_else(|e| panic!("{e}"));
        assert_php_equals(&expected, &result, &expected.to_string());
    }
}

#[test]
fn testFilterBodyNodesThrowsException() {
    for input in [
        text("foo"),
        statement::print(expression::constant("foo", 1), 1),
        statement::include(expression::constant("foo", 1), None, false, false, 1),
        Node::list(vec![Node::list(vec![text("foo")], 0)], 0),
    ] {
        let dump = input.to_string();
        let e = traverse(input).expect_err(&dump);
        assert_eq!(e.kind(), ErrorKind::Syntax, "{dump}");
    }
}

#[test]
fn testFilterBodyNodesWithBOM() {
    for empty_text in [" ", "\t", "\n", "\n\t\n   "] {
        let mut data = b"\xEF\xBB\xBF".to_vec();
        data.extend_from_slice(empty_text.as_bytes());
        let input = statement::text(&data, 1);

        // a child template whose root content is only a BOM followed by blanks is valid:
        // the visitor must accept it (no SyntaxError) and leave it untouched
        let result = traverse(input.clone()).unwrap_or_else(|e| panic!("{e}"));
        assert!(result.ptr_eq(&input), "{empty_text:?}");
    }
}
