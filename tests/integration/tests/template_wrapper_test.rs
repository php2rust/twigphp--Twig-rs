//! TemplateWrapperTest.php at twig/twig 8e37d923b298a6a82023b741ec49db46bf443689.
//! The templates are sets of `tests/data/findings_templates.json`
//! (`wrapper_*`), compiled by the build script with
//! [`twig_integration::findings_extension`]; real Twig renders the same
//! sets (`tests/data/findings.json`). Names and assertions are PHPUnit's.
//!
//! There is no `streamBlock()` (decision T019):
//! `testStreamBlockIncludesGlobals` collects the chunks of
//! `display_block()` instead. Not here: `testUnwrapCanBeCalledWithoutArguments`
//! (the Rust `unwrap_template()` always takes the environment).
//!
//! Upstream: twig/twig tests/TemplateWrapperTest.php

use std::rc::Rc;

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_compatibility_tools::value::value::Value;
use serde_json::Value as Json;
use twig::error::ErrorKind;
use twig::template::TemplateWrapper;
use twig::{Environment, Error};

use crate::findings_test::{environment, sets};

fn set(name: &str) -> Json {
    sets()
        .into_iter()
        .find(|s| s["name"] == name)
        .unwrap_or_else(|| panic!("no set {name}"))
}

fn env(name: &str) -> Environment {
    environment(&set(name))
}

fn ctx(entries: &[(&str, &str)]) -> PhpArray {
    let mut context = PhpArray::new();
    for (key, value) in entries {
        context.insert(*key, Value::from(*value));
    }
    context
}

fn names(names: Vec<Vec<u8>>) -> Vec<String> {
    names
        .into_iter()
        .map(|n| String::from_utf8(n).expect("a UTF-8 name"))
        .collect()
}

fn source_name(error: &Error) -> Option<String> {
    error.source_context().map(|s| s.name().to_owned())
}

#[test]
fn testUnwrapChecksTheEnvironment() {
    let twig = env("wrapper_unwrap");
    let wrapper = twig.load(b"index").unwrap();

    assert_eq!(wrapper.unwrap_template(&twig).unwrap().name(), b"index");

    let error = wrapper
        .unwrap_template(&Environment::default())
        .expect_err("another environment");
    assert_eq!(error.kind(), ErrorKind::Runtime);
    assert!(
        String::from_utf8_lossy(error.message())
            .contains(r#"can only be used with the "Twig\Environment" that created it"#)
    );
}

#[test]
fn testGetDefaultEscapeStrategy() {
    let twig = env("wrapper_escape");

    assert_eq!(
        twig.load(b"index.js.twig")
            .unwrap()
            .default_escape_strategy(&twig)
            .unwrap(),
        Some(b"js".to_vec())
    );
}

#[test]
fn testHasGetBlocks() {
    let twig = env("wrapper_blocks");
    let none = PhpArray::new;

    let wrapper = twig.load(b"index").unwrap();
    assert!(wrapper.has_block(&twig, b"foo", none()).unwrap());
    assert!(!wrapper.has_block(&twig, b"bar", none()).unwrap());
    assert_eq!(names(wrapper.block_names(&twig, none()).unwrap()), ["foo"]);

    let wrapper = twig.load(b"index_with_use").unwrap();
    assert!(wrapper.has_block(&twig, b"foo", none()).unwrap());
    assert!(wrapper.has_block(&twig, b"imported", none()).unwrap());
    assert_eq!(
        names(wrapper.block_names(&twig, none()).unwrap()),
        ["imported", "foo"]
    );

    let wrapper = twig.load(b"index_with_extends").unwrap();
    assert!(wrapper.has_block(&twig, b"foo", none()).unwrap());
    assert!(wrapper.has_block(&twig, b"extended", none()).unwrap());
    assert_eq!(
        names(wrapper.block_names(&twig, none()).unwrap()),
        ["foo", "extended"]
    );
}

#[test]
fn testBlockIntrospectionIncludesGlobals() {
    let twig = env("wrapper_globals");
    twig.add_global("layout", Value::from("global_parent"))
        .unwrap();

    let wrapper = twig.load(b"index").unwrap();
    assert!(
        wrapper
            .has_block(&twig, b"global", PhpArray::new())
            .unwrap()
    );
    assert!(!wrapper.has_block(&twig, b"local", PhpArray::new()).unwrap());
    assert_eq!(
        names(wrapper.block_names(&twig, PhpArray::new()).unwrap()),
        ["global"]
    );

    let context = ctx(&[("layout", "local_parent")]);
    assert!(wrapper.has_block(&twig, b"local", context.clone()).unwrap());
    assert!(
        !wrapper
            .has_block(&twig, b"global", context.clone())
            .unwrap()
    );
    assert_eq!(
        names(wrapper.block_names(&twig, context).unwrap()),
        ["local"]
    );
}

/// `provideDynamicParentFailures`: a missing parent variable (PHP: a
/// `TypeError` from `Template::load()`) and a function that throws a
/// `DomainException`. Each is wrapped in a `RuntimeError` at line 1 of
/// `index`, both for block introspection and for rendering.
#[test]
fn testDynamicParentFailuresAreWrapped() {
    for (set, previous) in [
        ("wrapper_parent_variable", "TypeError"),
        ("wrapper_parent_boom", "DomainException"),
    ] {
        let twig = env(set);
        let introspection = twig
            .load(b"index")
            .and_then(|w| w.block_names(&twig, PhpArray::new()))
            .map(|_| ());
        let rendering = twig
            .load(b"index")
            .and_then(|w| w.render(&twig, PhpArray::new()))
            .map(|_| ());
        for (entry_point, result) in [
            ("block introspection", introspection),
            ("rendering", rendering),
        ] {
            let error = result.expect_err(entry_point);
            assert_eq!(
                error.kind(),
                ErrorKind::Runtime,
                "{set} {entry_point}: {error}"
            );
            assert_eq!(
                source_name(&error).as_deref(),
                Some("index"),
                "{set} {entry_point}"
            );
            assert_eq!(error.template_line(), 1, "{set} {entry_point}");
            assert_eq!(
                error.previous().map(Error::class),
                Some(previous),
                "{set} {entry_point}"
            );
        }
    }
}

#[test]
fn testDynamicParentTwigErrorsAreNotWrapped() {
    let twig = env("wrapper_parent_variable");

    let error = twig
        .load(b"index")
        .unwrap()
        .block_names(&twig, ctx(&[("parent", "missing")]))
        .expect_err("loading the dynamic parent must fail");
    assert_eq!(error.kind(), ErrorKind::Loader);
    assert_eq!(source_name(&error).as_deref(), Some("index"));
    assert_eq!(error.template_line(), 1);
    assert!(error.previous().is_none());
}

#[test]
fn testBlockIntrospectionReportsTheExtendsLineForAMissingParent() {
    let twig = env("wrapper_missing_parent");

    let error = twig
        .load(b"index")
        .unwrap()
        .has_block(&twig, b"foo", PhpArray::new())
        .expect_err("a missing parent");
    assert_eq!(error.kind(), ErrorKind::Loader);
    assert_eq!(
        String::from_utf8_lossy(error.raw_message()),
        r#"Template "missing" is not defined."#
    );
    assert_eq!(error.template_line(), 3);
}

#[test]
fn testRenderBlock() {
    let twig = env("wrapper_render_block");
    twig.add_global("bar", Value::from("BAR")).unwrap();

    let wrapper = twig.load(b"index").unwrap();
    assert_eq!(
        wrapper
            .render_block(&twig, b"foo", ctx(&[("foo", "FOO")]))
            .unwrap(),
        b"FOOBAR"
    );
}

#[test]
fn testStreamBlockIncludesGlobals() {
    let twig = env("wrapper_stream_block");
    twig.add_global("layout", Value::from("layout")).unwrap();
    twig.add_global("bar", Value::from("BAR")).unwrap();

    let mut streamed = Vec::new();
    twig.load(b"index")
        .unwrap()
        .display_block(&twig, b"foo", ctx(&[("foo", "FOO")]), &mut streamed)
        .unwrap();

    assert_eq!(streamed, b"FOOBAR");
}

#[test]
fn testDisplayBlock() {
    let twig = env("wrapper_render_block");
    twig.add_global("bar", Value::from("BAR")).unwrap();

    let wrapper = twig.load(b"index").unwrap();
    let mut out = Vec::new();
    wrapper
        .display_block(&twig, b"foo", ctx(&[("foo", "FOO")]), &mut out)
        .unwrap();

    assert_eq!(out, b"FOOBAR");
}

/// T056: the wrapper of an embedded template unwraps to that template,
/// not to the main template of the same name (PHP's wrapper holds the
/// `Template` object).
#[test]
fn embedded_template_wrapper_unwraps_to_the_embedded_template() {
    let twig = env("rust_injection");
    let embedded = (0..4)
        .find_map(|i| twig.load_template(b"embed", Some(i)).ok())
        .expect("the embedded template of \"embed\"");
    let wrapper = TemplateWrapper::of(&embedded);

    let unwrapped = wrapper.unwrap_template(&twig).unwrap();
    assert!(Rc::ptr_eq(&unwrapped, &embedded));
    assert!(!Rc::ptr_eq(
        &unwrapped,
        &twig.load_template(b"embed", None).unwrap()
    ));
}
