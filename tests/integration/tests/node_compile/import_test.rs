//! `ImportTest::testCompile` at twig/twig
//! 8e37d923b298a6a82023b741ec49db46bf443689. PHP compares the PHP source
//! each provider node compiles to; here templates that build the same
//! nodes render as real Twig renders them (the `ImportTest/` templates of the
//! `node_compile*` sets of `tests/data/findings_templates.json`).
//!
//! `testConstructor` checks the nodes and attributes the constructor
//! keeps.
//!
//! Upstream: twig/twig tests/Node/ImportTest.php

use symfony_deprecation_contracts::collect;
use twig::node::expression::{
    assign_macro_variable, assign_template_variable, constant, macro_variable, template_variable,
};
use twig::node::statement::import;
use twig::{Attr, NodeClass};
#[test]
fn testCompile() {
    super::assert_renders_as_in_php("ImportTest/");
}

#[test]
fn testConstructor() {
    let macro_ = constant("foo.twig", 1);
    let var = assign_macro_variable(
        macro_variable(Attr::str("macro"), 1).expect("a variable"),
        true,
    );
    let node = import(macro_.clone(), var, 1).expect("a node");

    super::assert_child(&node, "expr", &macro_);
    let var = node.get_node("var").expect("the variable");
    assert_eq!(
        super::str_attr(&var.get_node("var").expect("the macro variable"), "name"),
        b"macro"
    );
}

#[test]
fn testConstructorAcceptsDeprecatedAssignTemplateVariable() {
    let (node, deprecations) = collect(|| {
        let var = template_variable(Attr::str("macro"), 1).expect("a variable");
        import(
            constant("foo.twig", 1),
            assign_template_variable(var, true),
            1,
        )
    });
    let node = node.expect("a node");

    assert!(
        node.get_node("var")
            .expect("the variable")
            .is(NodeClass::AssignTemplateVariable)
    );
    assert_eq!(
        super::messages(&deprecations),
        [
            r#"Since twig/twig 3.29: The "Twig\Node\Expression\Variable\TemplateVariable" class is deprecated, use "Twig\Node\Expression\Variable\MacroVariable" instead."#,
            r#"Since twig/twig 3.29: The "Twig\Node\Expression\Variable\AssignTemplateVariable" class is deprecated, use "Twig\Node\Expression\Variable\AssignMacroVariable" instead."#,
        ]
    );
}
