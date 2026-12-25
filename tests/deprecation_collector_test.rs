//! Util/DeprecationCollectorTest.php at twig/twig 8e37d923b298a6a82023b741ec49db46bf443689.
//! Names and assertions are PHPUnit's. The `Iterator` class of the test
//! file is the list of name and contents pairs passed to `collect()`.
//!
//! Upstream: twig/twig tests/Util/DeprecationCollectorTest.php

use std::rc::Rc;

use twig::callable::{DeprecatedCallableInfo, TwigCallable};
use twig::extension::Extension;
use twig::util::deprecation_collector::DeprecationCollector;
use twig::{Environment, EnvironmentOptions};

/// `$twig->addFunction(new TwigFunction('deprec', [$this, 'deprec'], ['deprecation_info' => ...]))`.
struct DeprecExtension;

impl Extension for DeprecExtension {
    fn name(&self) -> &'static str {
        "DeprecExtension"
    }

    fn functions(&self) -> Vec<TwigCallable> {
        vec![
            TwigCallable::function("deprec", Some("DeprecationCollectorTest::deprec"))
                .deprecated(DeprecatedCallableInfo::new("foo/bar", "1.1")),
        ]
    }
}

#[test]
fn testCollect() {
    let twig = Environment::with_options(
        vec![Rc::new(DeprecExtension)],
        EnvironmentOptions::default(),
    )
    .unwrap();

    let collector = DeprecationCollector::new(&twig);
    let deprecations = collector
        .collect([
            ("ok.twig", "{{ foo }}"),
            ("deprec.twig", "{{ deprec(\"foo\") }}"),
        ])
        .unwrap();

    assert_eq!(
        vec![
            b"Since foo/bar 1.1: Twig Function \"deprec\" is deprecated in deprec.twig at line 1."
                .to_vec()
        ],
        deprecations
    );
}
