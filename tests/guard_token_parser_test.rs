//! TokenParser/GuardTokenParserTest.php at twig/twig 8e37d923b298a6a82023b741ec49db46bf443689.
//! Names and assertions are PHPUnit's. The PHP callback throws a
//! `SyntaxError`; the Rust callback returns it.
//!
//! Upstream: twig/twig tests/TokenParser/GuardTokenParserTest.php

use twig::error::{Error, ErrorKind};
use twig::{Autoescape, Environment, EnvironmentOptions, Source};

/// `new Environment(new ArrayLoader(), ['cache' => false, 'autoescape' => false])`
/// with an undefined-function callback that throws `SyntaxError('boom.')`.
fn env() -> Environment {
    let env = Environment::with_options(
        Vec::new(),
        EnvironmentOptions {
            autoescape: Autoescape::Off,
            ..EnvironmentOptions::default()
        },
    )
    .unwrap();
    env.register_undefined_function_callback(|_| Err(Error::syntax("boom.", -1, None)));
    env
}

#[test]
fn testUndefinedHandlers() {
    // expectNotToPerformAssertions(): the parse succeeds
    let env = env();
    env.parse_source(Source::new("{% guard function boom %}{% endguard %}", ""))
        .unwrap();
}

/// Outside `guard` the callback's error ends the parse, as the PHP
/// exception does (Symfony's `UndefinedCallableHandler` relies on it).
#[test]
fn callback_error_ends_the_parse_outside_guard() {
    let env = env();
    let error = env
        .parse_source(Source::new("{{ boom() }}", ""))
        .unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Syntax);
    assert_eq!(error.raw_message(), b"boom.");
}
