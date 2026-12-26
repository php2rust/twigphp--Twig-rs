//! Tests/FunctionalTest.php at twig/cssinliner-extra 8e37d923b298a6a82023b741ec49db46bf443689.
//! Names and assertions are PHPUnit's; the templates are the first two of
//! the recording's edge-case templates, compiled by build.rs.
//!
//! Upstream: twig/cssinliner-extra extra/cssinliner-extra/Tests/FunctionalTest.php

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};

use crate::environment;
use crate::generated::TEMPLATES;

#[test]
fn testInlineCssIsNotSafeInJsContext() {
    let Ok(templates) = TEMPLATES[1] else {
        panic!("the template did not compile");
    };
    let twig = environment(templates);

    let output = String::from_utf8(twig.render(b"index.twig", PhpArray::new()).unwrap()).unwrap();

    assert!(!output.contains("<p>"));
    assert!(!output.contains("</p>"));
    // PHPUnit's regex: the escaped tags, hex digits in either case.
    let lower = output.to_ascii_lowercase();
    assert!(lower.contains(r"\u003cp\u003ex\u003c\/p\u003e"), "{output}");
}

#[test]
fn testInlineCssPreEscapesUnsafeInput() {
    let Ok(templates) = TEMPLATES[0] else {
        panic!("the template did not compile");
    };
    let twig = environment(templates);
    let mut context = PhpArray::new();
    context.insert(
        Key::Str(PhpString::from("payload")),
        Value::from("<script>alert(1)</script>"),
    );

    let output = String::from_utf8(twig.render(b"index.twig", context).unwrap()).unwrap();

    assert!(!output.contains("<script>"));
    assert!(output.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
}
