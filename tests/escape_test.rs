//! Node/Expression/Filter/EscapeTest.php at twig/twig
//! 8e37d923b298a6a82023b741ec49db46bf443689, and finding T002
//! (PLAN.md). PHP compares the generated PHP code; here the
//! generated Rust is checked for the callable it calls: the filter's own
//! callable when the escaper node visitor has not flagged the node
//! (`template_escaper` false), the template's escaper when it has.
//!
//! Upstream: twig/twig tests/Node/Expression/Filter/EscapeTest.php

use std::rc::Rc;

use twig::compiler::{Compiler, core_callable};
use twig::node::expression::{constant, filter};
use twig::{Environment, Node, NodeClass, TwigCallable};

const ESCAPER: &str = r"Twig\Runtime\EscaperRuntime::escape";

/// `new EscapeFilter(new ConstantExpression('foo', 1), $filter, new Nodes([new ConstantExpression('html', 1)]), 1)`.
fn escape_filter(callable: TwigCallable) -> Node {
    let arguments = Node::nodes(vec![(0_i64.into(), constant("html", 1))], 1);
    filter(
        NodeClass::EscapeFilter,
        constant("foo", 1),
        Rc::new(callable),
        arguments,
        1,
    )
    .unwrap()
}

fn compile(env: &Environment, node: &Node) -> String {
    Compiler::new(env).expr(node).unwrap()
}

/// The Rust path of the escaper runtime's `escape()`.
fn escaper_path() -> &'static str {
    core_callable(ESCAPER)
        .expect("the escaper is a core callable")
        .0
}

/// The filter's own callable: a Rust function with the escaper's
/// parameters.
fn custom_escape() -> TwigCallable {
    let (_, parameters) = core_callable(ESCAPER).expect("the escaper is a core callable");
    TwigCallable::filter("escape", None)
        .rust("custom::escape", parameters)
        .node_class(NodeClass::EscapeFilter)
}

#[test]
fn testCompile() {
    let env = Environment::default();
    let escape = env.filter(b"escape").unwrap().expect("the escape filter");

    // 'not flagged by the escaper node visitor': the filter's callable
    let node = escape_filter((*escape).clone());
    assert!(compile(&env, &node).contains(&format!("{}(", escaper_path())));

    // 'flagged by the escaper node visitor': the template's escaper
    let node = escape_filter((*escape).clone());
    node.set_attr("template_escaper", true);
    assert!(compile(&env, &node).contains(&format!("{}(", escaper_path())));
}

/// T002: an `EscapeFilter` that the escaper node visitor did not flag (a
/// later visitor made it, as in
/// `EscaperTest::testEscapeFilterAddedByALaterVisitorStillEscapes`) calls
/// its own filter callable, as PHP `EscapeFilter::compileCallable()`
/// does; a flagged one calls the template's escaper.
#[test]
fn unflagged_escape_filter_calls_its_own_callable() {
    let env = Environment::default();

    let code = compile(&env, &escape_filter(custom_escape()));
    assert!(code.contains("custom::escape("), "{code}");
    assert!(!code.contains(escaper_path()), "{code}");

    let node = escape_filter(custom_escape());
    node.set_attr("template_escaper", true);
    let code = compile(&env, &node);
    assert!(code.contains(&format!("{}(", escaper_path())), "{code}");
    assert!(!code.contains("custom::escape("), "{code}");
}
