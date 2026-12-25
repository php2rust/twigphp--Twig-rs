//! Loader/ArrayTest.php at twig/twig 8e37d923b298a6a82023b741ec49db46bf443689.
//! Names and assertions are PHPUnit's; `expectException(LoaderError)` is
//! an error of kind `Loader`.
//!
//! Upstream: twig/twig tests/Loader/ArrayTest.php

use std::time::{SystemTime, UNIX_EPOCH};

use twig::ErrorKind;
use twig::loader::{ArrayLoader, Loader};

fn time() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

fn no_templates() -> ArrayLoader {
    ArrayLoader::new(Vec::<(&str, &str)>::new())
}

#[test]
fn testGetSourceContextWhenTemplateDoesNotExist() {
    let loader = no_templates();

    let e = loader.get_source_context(b"foo").unwrap_err();
    assert_eq!(ErrorKind::Loader, e.kind());
    assert_eq!(b"Template \"foo\" is not defined.", e.message());
}

#[test]
fn testGetCacheKey() {
    let loader = ArrayLoader::new([("foo", "bar")]);

    assert_eq!(b"foo:bar", loader.get_cache_key(b"foo").unwrap().as_slice());
}

#[test]
fn testGetCacheKeyWhenTemplateHasDuplicateContent() {
    let loader = ArrayLoader::new([("foo", "bar"), ("baz", "bar")]);

    assert_eq!(b"foo:bar", loader.get_cache_key(b"foo").unwrap().as_slice());
    assert_eq!(b"baz:bar", loader.get_cache_key(b"baz").unwrap().as_slice());
}

#[test]
fn testGetCacheKeyIsProtectedFromEdgeCollisions() {
    let loader = ArrayLoader::new([("foo__", "bar"), ("foo", "__bar")]);

    assert_eq!(
        b"foo__:bar",
        loader.get_cache_key(b"foo__").unwrap().as_slice()
    );
    assert_eq!(
        b"foo:__bar",
        loader.get_cache_key(b"foo").unwrap().as_slice()
    );
}

#[test]
fn testGetCacheKeyWhenTemplateDoesNotExist() {
    let loader = no_templates();

    let e = loader.get_cache_key(b"foo").unwrap_err();
    assert_eq!(ErrorKind::Loader, e.kind());
}

#[test]
fn testSetTemplate() {
    let loader = no_templates();
    loader.set_template("foo", "bar");

    assert_eq!(b"bar", loader.get_source_context(b"foo").unwrap().code());
}

#[test]
fn testIsFresh() {
    let loader = ArrayLoader::new([("foo", "bar")]);
    assert!(loader.is_fresh(b"foo", time()).unwrap());
}

#[test]
fn testIsFreshWhenTemplateDoesNotExist() {
    let loader = no_templates();

    let e = loader.is_fresh(b"foo", time()).unwrap_err();
    assert_eq!(ErrorKind::Loader, e.kind());
}
