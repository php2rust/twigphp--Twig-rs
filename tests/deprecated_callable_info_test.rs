//! DeprecatedCallableInfoTest.php at twig/twig 8e37d923b298a6a82023b741ec49db46bf443689.
//! Names and assertions are PHPUnit's; data-provider rows are written out
//! as cases of one test. `setType('function')` and `setName('foo')` are
//! what `TwigCallable::deprecated()` does for a function named `foo`. The
//! error handler is `symfony_deprecation_contracts::collect`.
//!
//! Upstream: twig/twig tests/DeprecatedCallableInfoTest.php

use symfony_deprecation_contracts::collect;
use twig::callable::{DeprecatedCallableInfo, TwigCallable};

/// `$info->setType('function'); $info->setName('foo');`
fn foo(info: DeprecatedCallableInfo) -> TwigCallable {
    TwigCallable::function("foo", None).deprecated(info)
}

fn messages(f: impl FnOnce()) -> Vec<String> {
    let ((), deprecations) = collect(f);
    deprecations
        .into_iter()
        .map(|d| String::from_utf8(d.message).unwrap())
        .collect()
}

#[test]
fn testTriggerDeprecation() {
    // provideTestsForTriggerDeprecation()
    let cases = [
        (
            "Since foo/bar 1.1: Twig Function \"foo\" is deprecated in foo.twig at line 1.",
            DeprecatedCallableInfo::new("foo/bar", "1.1"),
        ),
        (
            "Since foo/bar 1.1: Twig Function \"foo\" is deprecated; use \"alt_foo\" from the \"all/bar\" package (available since version 12.10) instead in foo.twig at line 1.",
            DeprecatedCallableInfo::new("foo/bar", "1.1").alternative(
                Some("alt_foo"),
                Some("all/bar"),
                Some("12.10"),
            ),
        ),
        (
            "Since foo/bar 1.1: Twig Function \"foo\" is deprecated; use \"alt_foo\" from the \"all/bar\" package instead in foo.twig at line 1.",
            DeprecatedCallableInfo::new("foo/bar", "1.1").alternative(
                Some("alt_foo"),
                Some("all/bar"),
                None,
            ),
        ),
        (
            "Since foo/bar 1.1: Twig Function \"foo\" is deprecated; use \"alt_foo\" instead in foo.twig at line 1.",
            DeprecatedCallableInfo::new("foo/bar", "1.1").alternative(Some("alt_foo"), None, None),
        ),
    ];
    for (expected, info) in cases {
        let info = foo(info);

        let deprecations = messages(|| info.trigger_deprecation(Some(b"foo.twig"), Some(1)));

        assert_eq!(vec![expected.to_owned()], deprecations);
    }
}

#[test]
fn testTriggerDeprecationWithoutFileOrLine() {
    let info = foo(DeprecatedCallableInfo::new("foo/bar", "1.1"));

    let deprecations = messages(|| {
        info.trigger_deprecation(None, None);
        info.trigger_deprecation(Some(b"foo.twig"), None);
    });

    assert_eq!(
        vec![
            "Since foo/bar 1.1: Twig Function \"foo\" is deprecated.".to_owned(),
            "Since foo/bar 1.1: Twig Function \"foo\" is deprecated in foo.twig.".to_owned(),
        ],
        deprecations
    );
}
