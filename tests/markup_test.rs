//! MarkupTest.php. Names and assertions are PHPUnit's; data-provider rows
//! are written out as cases of one test.
//!
//! Upstream: twig/twig tests/MarkupTest.php

use twig::markup::Markup;

#[test]
fn testContentIsSafeForAllStrategiesByDefault() {
    assert!(Markup::new("<br />", "UTF-8").is_safe_for(b"js"));
}

#[test]
fn testContentIsSafeForTheGivenStrategies() {
    // provideSafeStrategies()
    let cases: [(bool, &[&str], &str); 7] = [
        (true, &["all"], "js"),
        (true, &["html", "js"], "js"),
        (false, &["html", "js"], "css"),
        (true, &["html_attr"], "html"),
        (true, &["html_attr"], "html_attr_relaxed"),
        (false, &["html"], "html_attr"),
        (false, &[], "html"),
    ];
    for (safe, safe_strategies, strategy) in cases {
        assert_eq!(
            safe,
            Markup::new("<br />", "UTF-8")
                .safe_for(safe_strategies)
                .is_safe_for(strategy.as_bytes()),
            "{safe_strategies:?} {strategy}"
        );
    }
}

#[test]
fn testWithContentKeepsTheSafeStrategies() {
    let markup = Markup::new("<br />", "UTF-8")
        .safe_for(&["html"])
        .with_content("<hr />");

    assert_eq!(b"<hr />", markup.content().as_bytes());
    assert!(markup.is_safe_for(b"html"));
    assert!(!markup.is_safe_for(b"js"));
}
