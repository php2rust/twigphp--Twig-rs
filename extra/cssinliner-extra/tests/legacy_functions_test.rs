//! Tests/LegacyFunctionsTest.php at twig/cssinliner-extra 8e37d923b298a6a82023b741ec49db46bf443689.
//! Names and assertions are PHPUnit's; the `@group legacy` deprecation is
//! collected and checked.
//!
//! Upstream: twig/cssinliner-extra extra/cssinliner-extra/Tests/LegacyFunctionsTest.php

use twig_cssinliner_extra::CssInlinerExtension;
use twig_cssinliner_extra::functions::twig_inline_css;

#[test]
fn testInlineCss() {
    let (legacy, deprecations) = symfony_deprecation_contracts::collect(|| {
        twig_inline_css(b"<p>body</p>", &[b"p { color: red }"]).unwrap()
    });

    assert_eq!(
        CssInlinerExtension::inline_css(b"<p>body</p>", &[b"p { color: red }"]).unwrap(),
        legacy
    );
    assert_eq!(
        vec![
            b"Since twig/cssinliner-extra 3.9.0: Using the internal \"Twig\\Extra\\CssInliner\\twig_inline_css\" function is deprecated."
                .to_vec()
        ],
        deprecations.into_iter().map(|d| d.message).collect::<Vec<_>>()
    );
}
