//! `Twig\Tests\Extension\SandboxBridgeExtensionTest`: `render_sandboxed()`
//! (T033). `createEnvironment()` is the `sandbox_bridge` set of
//! `tests/data/findings_templates.json`, each template named after its
//! test and recorded from PHP; the sandbox renders the
//! `sandbox_bridge_content` set ([`crate::findings_test::environment_with`]
//! adds the extension and the runtime loader). The compile errors are
//! checked by compiling the template's source.
//!
//! Upstream: twig/twig tests/Extension/SandboxBridgeExtensionTest.php

use std::cell::Cell;
use std::rc::Rc;

use php2rs_compatibility_tools::value::PhpArray;
use twig::extension::sandbox_bridge::{RUNTIME_CLASS, SandboxBridgeExtension};
use twig::runtime_loader::FactoryRuntimeLoader;
use twig::{Environment, Error, ErrorKind, Source};

use crate::findings_test::{environment_with, sets};

fn set(name: &str) -> serde_json::Value {
    sets()
        .into_iter()
        .find(|s| s["name"] == name)
        .unwrap_or_else(|| panic!("the {name} set"))
}

/// `createEnvironment()`.
fn create_environment() -> Environment {
    environment_with(&set("sandbox_bridge"), Vec::new())
}

fn render(twig: &Environment, name: &str) -> String {
    String::from_utf8(twig.render(name.as_bytes(), PhpArray::new()).unwrap()).unwrap()
}

#[test]
fn testRendersOutputSafeForTheDeclaredStrategy() {
    let twig = create_environment();

    assert_eq!(render(&twig, "safe"), "<strong>Fabien</strong>");
}

#[test]
fn testLoadsTheSandboxLazily() {
    let runtime_loaded = Rc::new(Cell::new(false));
    let twig = environment_with(
        &set("sandbox_bridge_lazy"),
        vec![Rc::new(SandboxBridgeExtension)],
    );
    let loaded = Rc::clone(&runtime_loaded);
    twig.add_runtime_loader(Rc::new(FactoryRuntimeLoader::default().with(
        RUNTIME_CLASS,
        move || {
            loaded.set(true);

            Err(Error::logic("The sandbox should not be loaded."))
        },
    )));

    assert_eq!(render(&twig, "index"), "trusted content");
    assert!(!runtime_loaded.get());
}

#[test]
fn testEscapesOutputForAnotherStrategy() {
    let twig = create_environment();

    // upstream's JavaScript-escaped `<strong>Fabien</strong>`, its
    // backslashes spelled with `char::from(92)`
    let slash = char::from(92);
    let expected =
        format!("{slash}u003Cstrong{slash}u003EFabien{slash}u003C{slash}/strong{slash}u003E");
    assert_eq!(render(&twig, "js"), expected);
}

#[test]
fn testSupportsANamedOutputStrategy() {
    let twig = create_environment();

    assert_eq!(render(&twig, "named"), "<strong>Fabien</strong>");
}

#[test]
fn testSupportsANormalizedNamedOutputStrategy() {
    let twig = create_environment();

    assert_eq!(render(&twig, "normalized"), "<strong>Fabien</strong>");
}

/// Upstream checks the generated PHP (`->render("content", ["name" =>
/// "Fabien"])`); here the generated Rust passes the runtime the same two
/// arguments and nothing else.
#[test]
fn testOutputStrategyIsNotPassedToTheRuntime() {
    let twig = create_environment();
    let compiled = twig
        .compile_source(Source::new(
            r#"{{ render_sandboxed("content", {name: "Fabien"}, "html") }}"#,
            "index",
        ))
        .unwrap();

    assert!(
        compiled.contains(r#"let mut __a: Vec<rt::Value> = Vec::new(); __a.push(rt::s(b"content")); __a.push(rt::ArrayBuilder::new().key(&rt::s(b"name"), rt::s(b"Fabien"))?.done()); rt::sandbox_bridge::render("#),
        "{compiled}"
    );
}

/// `$twig->load('index')` compiles the template: the compile error.
fn assert_compile_error(template: &str, message: &str) {
    let twig = create_environment();
    let error = twig
        .compile_source(Source::new(template, "index"))
        .expect_err("a SyntaxError");
    assert_eq!(error.kind(), ErrorKind::Syntax, "{error}");
    assert!(
        String::from_utf8_lossy(error.message()).contains(message),
        "{error}"
    );
}

#[test]
fn testRejectsADynamicStrategy() {
    assert_compile_error(
        r#"{{ render_sandboxed("content", {name: "Fabien"}, strategy) }}"#,
        r#"The "output_strategy" argument of the "render_sandboxed" function must be a non-empty literal string other than "all""#,
    );
}

#[test]
fn testRejectsTheAllStrategy() {
    assert_compile_error(
        r#"{{ render_sandboxed("content", {name: "Fabien"}, "all") }}"#,
        r#"The "output_strategy" argument of the "render_sandboxed" function must be a non-empty literal string other than "all""#,
    );
}

#[test]
fn testOutputStrategyIsRequired() {
    assert_compile_error(
        r#"{{ render_sandboxed("content", {name: "Fabien"}) }}"#,
        r#"Value for argument "output_strategy" is required"#,
    );
}
