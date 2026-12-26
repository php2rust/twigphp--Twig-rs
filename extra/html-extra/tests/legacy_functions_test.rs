//! Tests/LegacyFunctionsTest.php at twig/html-extra 7147611979df81edb78baf7d003860b72e335c3f.
//! Names and assertions are PHPUnit's (the method is named
//! `testHtmlToMarkdown` upstream, though it tests `twig_html_classes()`);
//! the deprecation is collected and checked too.
//!
//! Upstream: twig/html-extra Tests/LegacyFunctionsTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use twig_html_extra::functions::twig_html_classes;
use twig_html_extra::runtime::html_classes;

#[test]
fn testHtmlToMarkdown() {
    let mut classes = PhpArray::new();
    classes.insert("charset", Value::from("utf-8"));
    let args = [Value::Array(classes)];

    let (legacy, deprecations) =
        symfony_deprecation_contracts::collect(|| twig_html_classes(&args).unwrap());

    assert_eq!(html_classes(&args).unwrap(), legacy);
    assert_eq!(
        vec![b"Since twig/html-extra 3.9.0: Using the internal \"twig_html_classes\" function is deprecated.".to_vec()],
        deprecations.into_iter().map(|d| d.message).collect::<Vec<_>>()
    );
}
