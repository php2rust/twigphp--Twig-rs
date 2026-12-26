//! Tests/HtmlAttrMergeTest.php at twig/html-extra 7147611979df81edb78baf7d003860b72e335c3f.
//! Names and assertions are PHPUnit's. The provider's cases come from the
//! recording (`data/html_extra.json`, "merge"), its objects as the stubs
//! of `stubs.rs`; `assertEquals()` is checked by the recorder on what PHP
//! returned, and this port must return the same array.
//!
//! Upstream: twig/html-extra Tests/HtmlAttrMergeTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use twig_html_extra::runtime::html_attr_merge;

use crate::{arguments, data, error_text, typed};

#[test]
fn testMerge() {
    let data = data();
    let cases = data["merge"].as_array().unwrap();
    assert_eq!(17, cases.len());
    for case in cases {
        let result = html_attr_merge(&arguments(&case["inputs"])).unwrap();

        assert_eq!(
            case["output"],
            typed(&Value::Array(result)),
            "{}",
            case["name"]
        );
    }
}

#[test]
fn testIncompatibleValuesMergeThrowsException() {
    let mut first = PhpArray::new();
    first.insert("test", Value::Array(PhpArray::list([Value::from("array")])));
    let mut second = PhpArray::new();
    second.insert("test", Value::from("scalar"));

    let error = html_attr_merge(&[Value::Array(first), Value::Array(second)]).unwrap_err();

    assert_eq!("Twig\\Error\\RuntimeError", error.class());
    assert!(
        error_text(&error).contains("Cannot merge incompatible values for key \"test\""),
        "{}",
        error_text(&error)
    );
}
