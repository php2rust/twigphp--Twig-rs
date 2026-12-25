//! NodeVisitor/SafeAnalysisTest.php at twig/twig 8e37d923b298a6a82023b741ec49db46bf443689.
//! Names and assertions are PHPUnit's. `WeakReference` is a weak node
//! handle; Rust frees a node as soon as its last handle is dropped, so
//! there is no `gc_collect_cycles()`.
//!
//! Upstream: twig/twig tests/NodeVisitor/SafeAnalysisTest.php

use twig::node::{Node, WeakNode};
use twig::{Environment, Source};

/// The `$collect` closure.
fn collect(node: &Node, refs: &mut Vec<WeakNode>) {
    refs.push(node.downgrade());
    for child in node.child_nodes() {
        collect(&child, refs);
    }
}

#[test]
fn testCompilingDoesNotRetainTheAst() {
    let env = Environment::default();
    let source = Source::new(
        "{{ \"a\"|upper }}{{ foo.bar }}{{ [1, 2]|join(\"-\") }}{{ b ? \"y\" : \"n\" }}",
        "index",
    );

    let ast = env.parse_source(source).unwrap();

    let mut refs = Vec::new();
    collect(&ast, &mut refs);
    assert!(!refs.is_empty());

    drop(ast);

    let retained = refs.iter().filter(|r| r.upgrade().is_some()).count();
    assert_eq!(
        retained,
        0,
        "{retained} of {} AST nodes are still referenced after compilation.",
        refs.len()
    );
}
