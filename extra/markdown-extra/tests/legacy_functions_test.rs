//! Tests/LegacyFunctionsTest.php at twig/markdown-extra 8a8e3c28ed17b03ed4965b2e265a018d61f00ba5.
//! Names and assertions are PHPUnit's; the `@group legacy` deprecation is
//! collected and checked.
//!
//! Upstream: twig/markdown-extra Tests/LegacyFunctionsTest.php

use php2rs_compatibility_tools::value::PhpArray;
use twig_markdown_extra::functions::html_to_markdown;
use twig_markdown_extra::runtime;

#[test]
fn testHtmlToMarkdown() {
    let (legacy, deprecations) = symfony_deprecation_contracts::collect(|| {
        html_to_markdown(b"<p>foo</p>", &PhpArray::new()).unwrap()
    });

    assert_eq!(
        runtime::html_to_markdown(b"<p>foo</p>", &PhpArray::new()).unwrap(),
        legacy
    );
    assert_eq!(
        vec![
            b"Since twig/markdown-extra 3.9.0: Using the internal \"Twig\\Extra\\Markdown\\html_to_markdown\" function is deprecated."
                .to_vec()
        ],
        deprecations.into_iter().map(|d| d.message).collect::<Vec<_>>()
    );
}
