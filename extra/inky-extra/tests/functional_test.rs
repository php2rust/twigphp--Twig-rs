//! Tests/FunctionalTest.php at twig/inky-extra 8e37d923b298a6a82023b741ec49db46bf443689.
//! Names and assertions are PHPUnit's; the template is the first of the
//! recording's edge-case templates (`{{ payload|inky_to_html }}`),
//! compiled by build.rs.
//!
//! Upstream: twig/inky-extra extra/inky-extra/Tests/FunctionalTest.php

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};

use crate::environment;
use crate::generated::TEMPLATES;

#[test]
fn testInkyToHtmlPreEscapesUnsafeInput() {
    let Ok(templates) = TEMPLATES[0] else {
        panic!("{{{{ payload|inky_to_html }}}} did not compile");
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
