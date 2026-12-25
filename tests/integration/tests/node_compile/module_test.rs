//! `ModuleTest::testCompile` at twig/twig
//! 8e37d923b298a6a82023b741ec49db46bf443689. PHP compares the PHP source
//! each provider node compiles to; here templates that build the same
//! nodes render as real Twig renders them (the `ModuleTest/` templates of the
//! `node_compile*` sets of `tests/data/findings_templates.json`).
//!
//! `testConstructor` checks the nodes and attributes the constructor
//! keeps.
//!
//! Upstream: twig/twig tests/Node/ModuleTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the template Source is shared by its tokens, nodes, errors and template, like the PHP object"
)]

use std::sync::Arc;

use symfony_deprecation_contracts::collect;
use twig::node::expression::constant;
use twig::node::statement::{body, macros, module, text};
use twig::{Node, NodeClass, Source};

use super::{environment, recorded, render_difference, sets};
#[test]
fn testCompile() {
    super::assert_renders_as_in_php("ModuleTest/");
}

#[test]
fn testConstructor() {
    let body = body(vec![text(b"foo", 1)], 0);
    let parent = constant("layout.twig", 1);
    let blocks = Node::empty(0);
    let macros = macros(Vec::new()).expect("the macros");
    let traits = Node::empty(0);
    let source = Arc::new(Source::new("{{ foo }}", "foo.twig"));
    let node = module(
        body.clone(),
        Some(parent.clone()),
        blocks.clone(),
        macros.clone(),
        traits,
        Node::empty(0),
        &source,
    )
    .expect("a node");

    super::assert_child(&node, "body", &body);
    super::assert_child(&node, "blocks", &blocks);
    super::assert_child(&node, "macros", &macros);
    super::assert_child(&node, "parent", &parent);
    assert_eq!(node.template_name().as_deref(), Some(source.name()));
}

#[test]
fn testConstructorAcceptsDeprecatedMacrosNode() {
    let (node, deprecations) = collect(|| {
        module(
            body(Vec::new(), 0),
            None,
            Node::empty(0),
            Node::empty(0),
            Node::empty(0),
            Node::empty(0),
            &Arc::new(Source::new("", "index")),
        )
    });
    let node = node.expect("a node");

    assert_eq!(
        super::messages(&deprecations),
        [
            r#"Since twig/twig 3.29: Not passing a "Twig\Node\MacrosNode" instance as the "macros" argument of the "Twig\Node\ModuleNode" constructor is deprecated."#
        ]
    );
    assert!(
        node.get_node("macros")
            .expect("the macros")
            .is(NodeClass::MacrosNode)
    );
}

/// PHP checks no code from the used template's name runs when the trait
/// is loaded, and the `RuntimeError` for the missing block names the
/// template literally. Here the templates are compiled into the test
/// binary; `ModuleTest/use_evil` of the `node_compile` set fails as in
/// PHP (recorded), with the literal name.
#[test]
fn testUseTagTemplateNameDoesNotInjectPhpInCompiledOutput() {
    let evil = "ModuleTest/evil' . print('BAD-EOL') . '.twig";
    let recorded = recorded();
    let set = sets()
        .into_iter()
        .find(|s| s["name"] == "node_compile")
        .expect("the node_compile set");
    let env = environment(&set);

    assert_eq!(
        render_difference(&recorded, &set, &env, "ModuleTest/use_evil"),
        None
    );
    let message = recorded["renders"]["node_compile"]["ModuleTest/use_evil"]
        .as_str()
        .expect("the recorded outcome");
    assert!(
        message.starts_with(r"Twig\Error\RuntimeError: "),
        "{message}"
    );
    assert!(message.contains(evil), "{message}");
}
