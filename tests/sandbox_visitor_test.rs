//! NodeVisitor/SandboxTest.php: what `SandboxNodeVisitor` wraps in a
//! `CheckToStringNode` (T003). The two tests with custom
//! `CoercesChildrenToStringInterface` classes are n/a under T037 (no custom
//! node classes); `testSelfIsNeverWrapped` uses a `PrintNode`, which
//! coerces its `expr` the same way, in place of upstream's custom node.
//! Upstream compares the generated PHP of the body; here the generated
//! Rust passes the expression to `rt::yield_from` in place of `rt::echo`.
//!
//! Upstream: twig/twig tests/NodeVisitor/SandboxTest.php

#[expect(
    clippy::disallowed_types,
    reason = "the template Source is shared by its tokens, nodes, errors and template, like the PHP object"
)]
use std::sync::Arc;

use twig::compiler::Compiler;
use twig::node::{Node, NodeClass, expression, statement};
use twig::node_visitor::sandbox::SandboxNodeVisitor;
use twig::node_visitor::{self, NodeVisitor};
use twig::{Environment, Source};

/// `new ModuleNode(new BodyNode([$node]), null, new EmptyNode(), new
/// MacrosNode(), new EmptyNode(), new EmptyNode(), new Source('foo', 'foo'))`.
#[expect(
    clippy::disallowed_types,
    reason = "the template Source is shared by its tokens, nodes, errors and template, like the PHP object"
)]
fn module(node: Node) -> Node {
    statement::module(
        statement::body(vec![node], 0),
        None,
        Node::empty(0),
        statement::macros(Vec::new()).unwrap(),
        Node::empty(0),
        Node::empty(0),
        &Arc::new(Source::new("foo", "foo")),
    )
    .unwrap()
}

/// `(new NodeTraverser($env, [new SandboxNodeVisitor($env)]))->traverse($node)`.
fn traverse(env: &Environment, node: Node) -> Node {
    let mut visitors: Vec<Box<dyn NodeVisitor>> = vec![Box::new(SandboxNodeVisitor::default())];
    node_visitor::traverse(env, &mut visitors, node).unwrap()
}

fn first_of_body(module: &Node) -> Node {
    module.get_node("body").unwrap().get_node("0").unwrap()
}

#[test]
fn testGeneratorExpression() {
    let env = Environment::default();
    let expr = expression::context_variable(b"foo", 1);
    expr.set_attr("is_generator", true);
    let node = traverse(&env, module(statement::print(expr, 1)));

    let printed = first_of_body(&node).get_node("expr").unwrap();
    assert!(!printed.is(NodeClass::CheckToStringNode));
    let compiled = Compiler::new(&env).compile(&node).unwrap();
    let foo = Compiler::new(&env).expr(&printed).unwrap();
    assert!(
        compiled.contains(&format!("rt::yield_from(env, out, &{foo})?;")),
        "{compiled}"
    );
    assert!(!compiled.contains("rt::echo("), "{compiled}");
}

#[test]
fn testSelfIsNeverWrapped() {
    let env = Environment::default();
    let self_ = expression::context_variable(b"_self", 1);
    let node = traverse(&env, module(statement::print(self_, 1)));

    assert!(
        !first_of_body(&node)
            .get_node("expr")
            .unwrap()
            .is(NodeClass::CheckToStringNode)
    );
}

/// `yield from` of the values PHP 8.4 was checked with: each chunk is
/// echoed; a value that is neither an array nor a `\Traversable` is an
/// `Error`.
#[test]
fn yield_from_echoes_each_chunk() {
    use php2rs_compatibility_tools::value::{PhpArray, Value};
    use twig::runtime::yield_from;

    let mut chunks = PhpArray::new();
    chunks.push(Value::from("a")).unwrap();
    chunks.insert("b", Value::from("c"));
    chunks.push(Value::Float(1.5)).unwrap();
    chunks.push(Value::Bool(true)).unwrap();
    let env = twig::Environment::new(Vec::new()).unwrap();
    let mut out = Vec::new();
    yield_from(&env, &mut out, &Value::Array(chunks)).unwrap();
    assert_eq!(out, b"ac1.51");

    for value in [Value::Null, Value::from("abc"), Value::Int(3)] {
        let error = yield_from(&env, &mut Vec::new(), &value).unwrap_err();
        assert_eq!(error.class(), "Error");
        assert_eq!(
            error.message(),
            br#"Can use "yield from" only with arrays and Traversables"#
        );
    }
}
