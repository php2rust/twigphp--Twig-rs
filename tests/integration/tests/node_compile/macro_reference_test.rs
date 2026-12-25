//! `MacroReferenceTest` at twig/twig
//! 8e37d923b298a6a82023b741ec49db46bf443689: the constructor with a name
//! expression and with the deprecated `TemplateVariable`, and the
//! compiled call of a dynamic name.
//!
//! Upstream: twig/twig tests/Node/Expression/MacroReferenceTest.php

use symfony_deprecation_contracts::collect;
use twig::compiler::Compiler;
use twig::node::expression::{
    MacroName, array, context_variable, macro_reference, macro_variable, template_variable,
};
use twig::{Attr, Environment, NodeClass};

#[test]
fn testConstructorAcceptsAnExpressionAsName() {
    let node = macro_reference(
        macro_variable(Attr::str("foo"), 1).expect("a variable"),
        MacroName::Expr(context_variable(b"name", 1)),
        array(Vec::new(), 1),
        1,
    );

    assert!(node.has_node("name"));
    assert!(matches!(node.attr("name"), Some(Attr::Null)));
}

#[test]
fn testConstructorAcceptsDeprecatedTemplateVariable() {
    let (node, deprecations) = collect(|| {
        let template = template_variable(Attr::str("foo"), 1).expect("a variable");
        macro_reference(
            template,
            MacroName::Str(b"foo".to_vec()),
            array(Vec::new(), 1),
            1,
        )
    });

    assert!(
        node.get_node("template")
            .expect("the template")
            .is(NodeClass::TemplateVariable)
    );
    assert_eq!(
        super::messages(&deprecations),
        [
            r#"Since twig/twig 3.29: The "Twig\Node\Expression\Variable\TemplateVariable" class is deprecated, use "Twig\Node\Expression\Variable\MacroVariable" instead."#
        ]
    );
}

/// PHP checks the compiled PHP calls the namespace with the name
/// expression (`($context["name"] ?? null)`) and no `'macro_'.` prefix;
/// here the compiled Rust calls the namespace with the bytes of the name
/// expression and no `b"macro_"` literal.
#[test]
fn testDynamicNameResolvesMacroAtRuntime() {
    let env = Environment::default();
    let node = macro_reference(
        macro_variable(Attr::str("mac"), 1).expect("a variable"),
        MacroName::Expr(context_variable(b"name", 1)),
        array(Vec::new(), 1),
        1,
    );
    let name = Compiler::new(&env)
        .expr(&context_variable(b"name", 1))
        .expect("the name code");
    let source = Compiler::new(&env).expr(&node).expect("the code");

    assert!(source.contains(".call("), "{source}");
    assert!(
        source.contains(&format!("&rt::bytes(&{name})?")),
        "{source}"
    );
    assert!(!source.contains(r#"b"macro_"#), "{source}");
}
