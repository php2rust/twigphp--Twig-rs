//! Node/MacrosTest.php at twig/twig 8e37d923b298a6a82023b741ec49db46bf443689:
//! the constructor and `setNode()` checks of `MacrosNode` (T014,
//! PLAN.md). `testCompile` (inherited from `NodeTestCase`) stays pending.
//!
//! Upstream: twig/twig tests/Node/MacrosTest.php

use twig::node::expression::{array, constant, local_variable};
use twig::node::statement::{body, macro_node, macros, text};
use twig::{Attr, ErrorKind, Node};

/// `createMacro()`: `foo(foo = null)` with the body `foo`.
fn create_macro() -> Node {
    let arguments = array(
        vec![
            local_variable(Attr::from("foo"), 1).unwrap(),
            constant(Attr::Null, 1),
        ],
        1,
    );
    macro_node(b"foo", body(vec![text(b"foo", 1)], 1), arguments, 1, None).unwrap()
}

#[test]
fn testItRejectsNonMacroNodesAtConstruction() {
    let error = macros(vec![("foo".into(), text(b"foo", 1))]).expect_err("an error");
    assert_eq!(error.kind(), ErrorKind::InvalidArgument);
    assert_eq!(
        String::from_utf8_lossy(error.message()),
        r#"Using "Twig\Node\TextNode" for the macro "foo" of "Twig\Node\MacrosNode" is not supported. You must pass a "Twig\Node\MacroNode" instance."#
    );
}

#[test]
fn testItRejectsReplacingAMacroWithANonMacroNode() {
    let macros = macros(vec![("foo".into(), create_macro())]).unwrap();

    let error = macros
        .set_node("foo", text(b"foo", 1))
        .expect_err("an error");
    assert_eq!(error.kind(), ErrorKind::Logic);
    assert_eq!(
        String::from_utf8_lossy(error.message()),
        r#"A "Twig\Node\MacrosNode" can only contain "Twig\Node\MacroNode" nodes; replacing the macro "foo" with a "Twig\Node\TextNode" node is not supported."#
    );
}
