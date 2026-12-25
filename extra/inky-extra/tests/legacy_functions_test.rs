//! Tests/LegacyFunctionsTest.php at twig/inky-extra 8e37d923b298a6a82023b741ec49db46bf443689.
//! Names and assertions are PHPUnit's; the `@group legacy` deprecation is
//! collected and checked.
//!
//! Upstream: twig/inky-extra extra/inky-extra/Tests/LegacyFunctionsTest.php

use twig_inky_extra::InkyExtension;
use twig_inky_extra::functions::twig_inky;

#[test]
fn testInlineCss() {
    let (legacy, deprecations) =
        symfony_deprecation_contracts::collect(|| twig_inky(b"<p>Foo</p>").unwrap());

    assert_eq!(InkyExtension::inky(b"<p>Foo</p>").unwrap(), legacy);
    assert_eq!(
        vec![
            b"Since twig/inky-extra 3.9.0: Using the internal \"Twig\\Extra\\Inky\\twig_inky\" function is deprecated."
                .to_vec()
        ],
        deprecations.into_iter().map(|d| d.message).collect::<Vec<_>>()
    );
}
