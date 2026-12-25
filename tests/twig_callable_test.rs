//! AbstractTwigCallableTest.php. Names and assertions are PHPUnit's;
//! data-provider rows are written out as cases of one test.
//!
//! Upstream: twig/twig tests/AbstractTwigCallableTest.php

use symfony_deprecation_contracts::collect;
use twig::TwigCallable;

#[test]
fn testMismatchedDynamicArgumentsAreDeprecated() {
    // provideMismatchedDynamicArguments()
    let cases: [(&str, &[&str], usize); 4] = [
        ("greet_fr", &["fr"], 0),
        ("greet_*", &[], 1),
        ("greet_*", &["fr", "formal"], 1),
        ("*_*", &["greet"], 2),
    ];
    for (pattern, arguments, expected) in cases {
        let arguments: Vec<Vec<u8>> = arguments.iter().map(|a| a.as_bytes().to_vec()).collect();
        let (function, deprecations) = collect(|| {
            TwigCallable::function(pattern, None).with_dynamic_arguments(
                b"greet_fr",
                pattern.as_bytes(),
                arguments.clone(),
            )
        });

        assert_eq!(1, deprecations.len(), "{pattern}");
        assert_eq!(
            format!(
                "Since twig/twig 3.32: Passing a dynamic argument count that does not match the wildcard count for function \"{pattern}\" is deprecated: expected {expected}, got {}.",
                arguments.len()
            ),
            String::from_utf8_lossy(&deprecations[0].message)
        );
        assert_eq!(arguments, function.arguments());
    }
}
