//! Tests/HtmlAttrTest.php at twig/html-extra 7147611979df81edb78baf7d003860b72e335c3f.
//! Names and assertions are PHPUnit's. The providers' cases come from the
//! recording (`data/html_extra.json`, `attr` and `attr_value`), their
//! objects as the stubs of `stubs.rs`, with what PHP returned, which the
//! recorder checks against the case's expected value.
//!
//! Upstream: twig/html-extra Tests/HtmlAttrTest.php

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};
use twig_html_extra::SeparatedTokenList;
use twig_html_extra::runtime::{html_attr, html_attr_value};

use crate::{arguments, bare_environment, bytes, data, error_text, typed, value};

#[test]
fn testPrintingAttributes() {
    let data = data();
    let cases = data["attr"].as_array().unwrap();
    assert_eq!(38, cases.len());
    for case in cases {
        let expected = bytes(&case["expected"]);
        assert_eq!(expected, bytes(&case["output"]), "PHP passes its own test");

        let result = html_attr(&bare_environment(), &arguments(&case["inputs"])).unwrap();

        assert_eq!(
            String::from_utf8_lossy(&expected),
            String::from_utf8_lossy(&result),
            "{}",
            case["name"]
        );
    }
}

/// The test's anonymous `\IteratorAggregate`.
#[derive(Debug)]
struct Attributes;

impl PhpObject for Attributes {
    fn class(&self) -> &'static str {
        "IteratorAggregate@anonymous"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        ["IteratorAggregate", "Traversable"]
            .iter()
            .any(|c| c.eq_ignore_ascii_case(class.trim_start_matches('\\')))
    }

    fn traverse(&self) -> Option<Result<Vec<(Value, Value)>, Thrown>> {
        let list = |tokens: &[&str]| {
            let tokens = Value::Array(PhpArray::list(tokens.iter().map(|t| Value::from(*t))));
            Value::new_object(SeparatedTokenList::new(&tokens, b" ").unwrap())
        };
        Some(Ok(vec![
            (
                Value::from("data-controller"),
                list(&["dropdown", "tooltip"]),
            ),
            (
                Value::from("data-action"),
                list(&["click->dropdown#toggle", "mouseover->tooltip#show"]),
            ),
        ]))
    }
}

#[test]
fn testIterableObjectCastedToArray() {
    let object = Value::new_object(Attributes);

    let result = html_attr(&bare_environment(), &[object]).unwrap();

    assert_eq!(
        "data-controller=\"dropdown tooltip\" data-action=\"click-&gt;dropdown#toggle mouseover-&gt;tooltip#show\"",
        String::from_utf8_lossy(&result)
    );
}

#[test]
fn testDataAttributeWithNonJsonEncodableValueThrowsRuntimeError() {
    let mut attributes = PhpArray::new();
    attributes.insert(
        "data-bad",
        Value::Array(PhpArray::list([Value::Float(f64::INFINITY)])),
    );

    let error = html_attr(&bare_environment(), &[Value::Array(attributes)]).unwrap_err();

    assert_eq!("Twig\\Error\\RuntimeError", error.class());
    assert!(
        error_text(&error).contains("The \"data-bad\" attribute value cannot be JSON encoded."),
        "{}",
        error_text(&error)
    );
}

#[test]
fn testNonStringableObjectAsAttributeValueThrowsRuntimeError() {
    let mut attributes = PhpArray::new();
    attributes.insert("title", StdClass::object(PhpArray::new()));

    let error = html_attr(&bare_environment(), &[Value::Array(attributes)]).unwrap_err();

    assert_eq!("Twig\\Error\\RuntimeError", error.class());
    assert!(
        error_text(&error).contains(
            "The \"title\" attribute value should be a scalar, an iterable, or an object implementing \"Stringable\""
        ),
        "{}",
        error_text(&error)
    );
}

#[test]
fn testHtmlAttrValue() {
    let data = data();
    let cases = data["attr_value"].as_array().unwrap();
    assert_eq!(20, cases.len());
    for case in cases {
        let expected = &case["expected"];
        assert_eq!(*expected, case["output"], "PHP passes its own test");

        let result = html_attr_value(&bytes(&case["attribute"]), &value(&case["value"])).unwrap();

        assert_eq!(
            *expected,
            typed(&result.map_or(Value::Null, |v| Value::String(v.into()))),
            "{}",
            case["name"]
        );
    }
}
