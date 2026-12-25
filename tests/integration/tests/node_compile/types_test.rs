//! `TypesTest::testCompile` at twig/twig
//! 8e37d923b298a6a82023b741ec49db46bf443689. PHP compares the PHP source
//! each provider node compiles to; here templates that build the same
//! nodes render as real Twig renders them (the `TypesTest/` templates of the
//! `node_compile*` sets of `tests/data/findings_templates.json`).
//!
//! `testConstructor` checks the nodes and attributes the constructor
//! keeps.
//!
//! Upstream: twig/twig tests/Node/TypesTest.php

use twig::node::statement::{TypeEntry, types};
use twig::{Attr, Key};
#[test]
fn testCompile() {
    super::assert_renders_as_in_php("TypesTest/");
}

/// `getValidMapping()`: `{foo: 'string', bar?: 'number'}`.
fn valid_mapping() -> Vec<TypeEntry> {
    vec![
        TypeEntry {
            name: b"foo".to_vec(),
            type_name: b"string".to_vec(),
            optional: false,
        },
        TypeEntry {
            name: b"bar".to_vec(),
            type_name: b"number".to_vec(),
            optional: true,
        },
    ]
}

#[test]
fn testConstructor() {
    let node = types(valid_mapping(), 1);

    let entry = |type_name: &str, optional: bool| {
        Attr::Array(vec![
            (Key::Str(b"type".to_vec()), Attr::str(type_name)),
            (Key::Str(b"optional".to_vec()), Attr::Bool(optional)),
        ])
    };
    let expected = Attr::Array(vec![
        (Key::Str(b"foo".to_vec()), entry("string", false)),
        (Key::Str(b"bar".to_vec()), entry("number", true)),
    ]);
    assert_eq!(
        format!("{:?}", node.attr("mapping").expect("the mapping")),
        format!("{expected:?}")
    );
}
