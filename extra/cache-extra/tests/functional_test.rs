//! Tests/FunctionalTest.php at twig/twig 8e37d923b298a6a82023b741ec49db46bf443689.
//! Names and assertions are PHPUnit's; the templates are compiled by
//! build.rs (`FUNCTIONAL`, in the order of the tests), and their errors
//! are also compared with what PHP gave (`data/cache_extra.json`).
//!
//! Upstream: twig/cache-extra extra/cache-extra/Tests/FunctionalTest.php

#![expect(
    clippy::disallowed_types,
    reason = "TagAwareAdapter takes its pool as Arc"
)]

use std::error::Error;
use std::rc::Rc;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, PhpString, Value};
use psr_cache::Throwable;
use symfony_cache::{ArrayAdapter, TagAwareAdapter};
use symfony_cache_contracts::CacheInterface;
use twig::extension::sandbox::SandboxExtension;
use twig::loader::CompiledArrayLoader;
use twig::sandbox::SecurityPolicy;
use twig::{Environment, EnvironmentOptions};
use twig_cache_extra::CacheExtension;

use crate::generated::{FUNCTIONAL, SANDBOXED};
use crate::{CacheRuntimeLoader, data, environment, text};

#[test]
fn testIsCached() {
    let Ok(templates) = FUNCTIONAL[0] else {
        panic!("the template did not compile");
    };
    let cache = ArrayAdapter::new();
    let twig = environment(templates, false, Some(cache.clone()));
    let mut context = PhpArray::new();
    context.insert(Key::Str(PhpString::from("city")), Value::from("Paris"));

    assert_eq!(twig.render(b"index", context).unwrap(), b"Paris");

    let value = cache
        .get(
            b"city;v1",
            &mut |_, _| {
                Err(Throwable::from(Box::<dyn Error + Send + Sync>::from(
                    "Key should be in the cache",
                )))
            },
            None,
            &mut PhpArray::new(),
        )
        .unwrap();
    assert_eq!(value, Value::from("Paris"));
}

/// `expectException(SyntaxError::class)` and the message, for the
/// template of test `i`; the message is also the one PHP gave.
fn assert_syntax_error(i: usize, message: &str) {
    let Err(error) = FUNCTIONAL[i] else {
        panic!("template {i} compiled");
    };
    let expected = format!(r"Twig\Error\SyntaxError: {message}");
    assert_eq!(String::from_utf8_lossy(error), expected);
    assert_eq!(text(&data()["functional"][i]["error"]), expected);
}

#[test]
fn testTtlNoArgs() {
    assert_syntax_error(
        1,
        "The \"ttl\" modifier takes exactly one argument (0 given) in \"index\" at line 1.",
    );
}

#[test]
fn testTtlTooManyArgs() {
    assert_syntax_error(
        2,
        "The \"ttl\" modifier takes exactly one argument (2 given) in \"index\" at line 1.",
    );
}

#[test]
fn testTagsNoArgs() {
    assert_syntax_error(
        3,
        "The \"tags\" modifier takes exactly one argument (0 given) in \"index\" at line 1.",
    );
}

#[test]
fn testTagsTooManyArgs() {
    assert_syntax_error(
        4,
        "The \"tags\" modifier takes exactly one argument (2 given) in \"index\" at line 1.",
    );
}

/// The object of `testSandboxChecksStringCoercedExpressions`.
#[derive(Debug)]
struct Stringable;

impl PhpObject for Stringable {
    fn class(&self) -> &'static str {
        "class@anonymous"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec!["__toString".to_owned()]
    }

    fn is_stringable(&self) -> bool {
        true
    }

    fn to_php_string(&self) -> Option<PhpString> {
        Some(PhpString::from("key"))
    }
}

/// The key, a tag, and a tag in a list (`build.rs`, `SANDBOXED`).
#[test]
fn testSandboxChecksStringCoercedExpressions() {
    assert_eq!(3, SANDBOXED.len());
    for templates in SANDBOXED {
        let policy = SecurityPolicy::new(&["cache"], &["raw"], &[], &[], &[], &[]);
        let twig = Environment::with_options(
            vec![
                Rc::new(CacheExtension::new()),
                Rc::new(SandboxExtension::new(Rc::new(policy), true, None)),
            ],
            EnvironmentOptions::default(),
        )
        .unwrap();
        twig.set_loader(Rc::new(CompiledArrayLoader { templates }));
        let cache = TagAwareAdapter::new(Arc::new(ArrayAdapter::new()), None, None);
        twig.add_runtime_loader(Rc::new(CacheRuntimeLoader(
            Rc::new(cache),
            TagAwareAdapter::CLASS,
        )));
        let mut context = PhpArray::new();
        context.insert("obj", Value::new_object(Stringable));

        let error = twig.render(b"index", context).unwrap_err();
        assert_eq!(
            "Twig\\Sandbox\\SecurityNotAllowedMethodError",
            error.class()
        );
    }
}
