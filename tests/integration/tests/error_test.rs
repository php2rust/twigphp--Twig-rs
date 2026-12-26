//! `Twig\Tests\ErrorTest`: the array-loader tests. The templates are
//! the `error_*` sets of `tests/data/findings_templates.json` (also
//! rendered by PHP there); each test renders them with the upstream
//! context and checks upstream's assertions. `ErrorTest_Foo` is a Rust
//! object whose `bar()` throws upstream's exception.
//!
//! `testTwigErrorIsEnrichedWithoutBeingWrapped`: PHP checks the error is
//! the very object `fail()` threw; a Rust error is a value, so the test
//! checks it is that `RuntimeError` (class and raw message), enriched
//! with the template line and source and not wrapped.
//!
//! The `FilesystemLoader` tests load upstream's fixtures with a
//! `FilesystemLoader`, compiled by the build script (see
//! `filesystem_loader_test.rs`). PHP's `getFile()`/`getLine()` are
//! [`twig::Error::file`] and [`twig::Error::line`]; the expected file is
//! the fixture's real path, as PHP's `realpath()` gives it.
//!
//! Upstream: twig/twig tests/ErrorTest.php

use std::fs;
use std::path::MAIN_SEPARATOR;
use std::rc::Rc;
#[expect(
    clippy::disallowed_types,
    reason = "the template Source is shared by its tokens, nodes, errors and template, like the PHP object"
)]
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Thrown, Value};
use twig::loader::FilesystemLoader;
use twig::{Environment, EnvironmentOptions, ErrorKind, Source};

use crate::filesystem_loader_test::{self as filesystem, TESTS};
use crate::findings_test::{environment, sets};

/// The environment of a set.
fn set_environment(name: &str) -> Environment {
    let set = sets()
        .into_iter()
        .find(|s| s["name"] == name)
        .unwrap_or_else(|| panic!("the {name} set"));
    environment(&set)
}

/// Renders `name` of `env` with `context`; the error it must fail with.
fn render_error(env: &Environment, name: &str, context: PhpArray) -> twig::Error {
    env.load(name.as_bytes())
        .and_then(|t| t.render(env, context))
        .expect_err("an error")
}

/// Renders `name` of `env` with `context`.
fn render(env: &Environment, name: &str, context: PhpArray) -> String {
    let out = env
        .load(name.as_bytes())
        .and_then(|t| t.render(env, context))
        .expect("a render");
    String::from_utf8(out).expect("UTF-8")
}

fn message(error: &twig::Error) -> String {
    String::from_utf8_lossy(error.message()).into_owned()
}

fn source_name(error: &twig::Error) -> String {
    error
        .source_context()
        .map_or_else(String::new, |s| s.name().to_owned())
}

/// `ErrorTest_Foo`: `bar()` throws `new \Exception('Runtime error...')`.
#[derive(Debug)]
struct ErrorTestFoo;

impl PhpObject for ErrorTestFoo {
    fn class(&self) -> &'static str {
        "Twig\\Tests\\ErrorTest_Foo"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec!["bar".to_owned()]
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        name.eq_ignore_ascii_case("bar")
            .then(|| Err(Thrown::new("Exception", "Runtime error...", 0)))
    }
}

/// `['foo' => new ErrorTest_Foo()]`.
fn with_foo() -> PhpArray {
    let mut context = PhpArray::new();
    context.insert("foo", Value::new_object(ErrorTestFoo));
    context
}

/// `new Error('foo')` with a source named by `new \SplFileInfo(__FILE__)`:
/// a Rust source name is a string, the file's path.
#[test]
#[expect(
    clippy::disallowed_types,
    reason = "the template Source is shared by its tokens, nodes, errors and template, like the PHP object"
)]
fn testErrorWithObjectFilename() {
    let path = format!("tests{MAIN_SEPARATOR}ErrorTest.php");
    let mut error = twig::Error::new(ErrorKind::Error, "foo", -1, None);
    error.set_source_context(Some(Arc::new(Source::new("", path.clone()))));

    assert!(message(&error).contains(&path), "{}", message(&error));
}

#[test]
fn testTwigErrorIsEnrichedWithoutBeingWrapped() {
    let twig = set_environment("error_enriched");

    let e = render_error(&twig, "index", PhpArray::new());
    assert_eq!(e.kind(), ErrorKind::Runtime);
    assert_eq!(e.raw_message(), b"Runtime error.");
    assert!(e.previous().is_none(), "wrapped: {e:?}");
    assert_eq!(e.template_line(), 2);
    assert_eq!(source_name(&e), "index");
}

#[test]
fn testTwigExceptionGuessWithMissingVarAndArrayLoader() {
    let twig = set_environment("error_guess");

    let e = render_error(&twig, "index.html", PhpArray::new());
    assert_eq!(e.kind(), ErrorKind::Runtime);
    assert_eq!(
        message(&e),
        r#"Variable "foo" does not exist in "index.html" at line 3."#
    );
    assert_eq!(e.template_line(), 3);
    assert_eq!(source_name(&e), "index.html");
}

#[test]
fn testTwigExceptionGuessWithExceptionAndArrayLoader() {
    let twig = set_environment("error_guess");

    let e = render_error(&twig, "index.html", with_foo());
    assert_eq!(e.kind(), ErrorKind::Runtime);
    assert_eq!(
        message(&e),
        r#"An exception has been thrown during the rendering of a template ("Runtime error...") in "index.html" at line 3."#
    );
    assert_eq!(e.template_line(), 3);
    assert_eq!(source_name(&e), "index.html");
}

/// `getErroredTemplates()`: the set of each case, and the template and
/// line of the error.
#[test]
fn testTwigExceptionAddsFileAndLine() {
    let cases = [
        // error occurs in a template
        ("error_added_0", "index", 3),
        // error occurs in an included template
        ("error_added_1", "partial", 1),
        // error occurs in a parent block when called via parent()
        ("error_added_2", "base", 1),
        // error occurs in a block from the child
        ("error_added_3", "index", 3),
        // error occurs in an embed tag
        ("error_added_4", "base", 1),
        // error occurs in an overridden block from an embed tag
        ("error_added_5", "index", 4),
    ];
    for (set, name, line) in cases {
        let twig = set_environment(set);

        let e = render_error(&twig, "index", PhpArray::new());
        assert_eq!(e.kind(), ErrorKind::Runtime, "{set}");
        assert_eq!(
            message(&e),
            format!(r#"Variable "foo" does not exist in "{name}" at line {line}."#),
            "{set}"
        );
        assert_eq!(e.template_line(), line, "{set}");
        assert_eq!(source_name(&e), name, "{set}");

        let e = render_error(&twig, "index", with_foo());
        assert_eq!(e.kind(), ErrorKind::Runtime, "{set}");
        assert_eq!(
            message(&e),
            format!(
                r#"An exception has been thrown during the rendering of a template ("Runtime error...") in "{name}" at line {line}."#
            ),
            "{set}"
        );
        assert_eq!(e.template_line(), line, "{set}");
        assert_eq!(source_name(&e), name, "{set}");
    }
}

/// `['variable' => $value]`.
fn variable(value: Value) -> PhpArray {
    let mut context = PhpArray::new();
    context.insert("variable", value);
    context
}

fn one_to_four() -> Value {
    Value::Array(PhpArray::list((1..=4).map(Value::Int)))
}

/// Each of the `filter`, `map` and `reduce` templates: the render with
/// `[1, 2, 3, 4]`, then the `RuntimeError` with `null` at line 2.
fn assert_array_filter_errors(name: &str, expected: &str) {
    let twig = set_environment("error_array_null");

    let out = render(&twig, name, variable(one_to_four()));
    assert_eq!(out.trim(), expected);

    let e = render_error(&twig, name, variable(Value::Null));
    assert_eq!(e.kind(), ErrorKind::Runtime, "{}", message(&e));
    assert_eq!(e.template_line(), 2);
    assert_eq!(source_name(&e), name);
}

#[test]
fn testTwigArrayFilterThrowsRuntimeExceptions() {
    assert_array_filter_errors("filter-null.html", "This list contains 4.");
}

#[test]
fn testTwigArrayMapThrowsRuntimeExceptions() {
    assert_array_filter_errors("map-null.html", "36912");
}

#[test]
fn testTwigArrayReduceThrowsRuntimeExceptions() {
    assert_array_filter_errors("reduce-null.html", "10");
}

#[test]
fn testErrorFromArrayLoader() {
    let twig = set_environment("error_from_array_loader");

    let e = render_error(&twig, "index.twig", PhpArray::new());
    assert_eq!(e.kind(), ErrorKind::Loader, "{}", message(&e));
    assert_eq!(
        e.raw_message(),
        br#"Template "invalid.twig" is not defined."#
    );
    assert_eq!(e.template_line(), 4);
    assert_eq!(source_name(&e), "include.twig");
    let code = e.source_context().map(|s| PhpString::from(s.code()));
    assert_eq!(
        code,
        Some(PhpString::from("\n\n\n{% extends 'invalid.twig' %}"))
    );
}

/// `new Environment(new FilesystemLoader($path), ['strict_variables' =>
/// true, 'debug' => true, 'cache' => false])` over `Fixtures/errors`.
fn errors_environment() -> Environment {
    let loader = FilesystemLoader::new([format!("{TESTS}/Fixtures/errors")], None).unwrap();
    filesystem::environment(
        Rc::new(loader),
        &["errors"],
        EnvironmentOptions {
            strict_variables: true,
            debug: true,
            ..EnvironmentOptions::default()
        },
    )
}

/// `strtr(__DIR__.'/Fixtures/errors/index.html', '/', \DIRECTORY_SEPARATOR)`.
fn errors_index_file() -> Vec<u8> {
    let path = dunce::canonicalize(format!("{TESTS}/Fixtures/errors/index.html")).unwrap();
    path.into_os_string().into_string().unwrap().into_bytes()
}

#[test]
fn testTwigExceptionGuessWithMissingVarAndFilesystemLoader() {
    let twig = errors_environment();

    let e = render_error(&twig, "index.html", PhpArray::new());
    assert_eq!(e.kind(), ErrorKind::Runtime);
    assert_eq!(
        message(&e),
        r#"Variable "foo" does not exist in "index.html" at line 3."#
    );
    assert_eq!(e.template_line(), 3);
    assert_eq!(source_name(&e), "index.html");
    assert_eq!(e.line(), Some(3));
    assert_eq!(e.file(), Some(errors_index_file().as_slice()));
}

#[test]
fn testTwigExceptionGuessWithExceptionAndFilesystemLoader() {
    let twig = errors_environment();

    let e = render_error(&twig, "index.html", with_foo());
    assert_eq!(e.kind(), ErrorKind::Runtime);
    assert_eq!(
        message(&e),
        r#"An exception has been thrown during the rendering of a template ("Runtime error...") in "index.html" at line 3."#
    );
    assert_eq!(e.template_line(), 3);
    assert_eq!(source_name(&e), "index.html");
    assert_eq!(e.line(), Some(3));
    assert_eq!(e.file(), Some(errors_index_file().as_slice()));
}

#[test]
fn testErrorFromFilesystemLoader() {
    let dir = format!("{TESTS}/Fixtures/errors/extends");
    let twig = filesystem::environment(
        Rc::new(FilesystemLoader::new([dir.clone()], None).unwrap()),
        &["errors_extends"],
        EnvironmentOptions {
            debug: true,
            ..EnvironmentOptions::default()
        },
    );
    let include = fs::read(format!("{dir}/include.twig")).unwrap();

    let e = twig.render(b"index.twig", PhpArray::new()).unwrap_err();
    assert_eq!(e.kind(), ErrorKind::Loader, "{}", message(&e));
    assert!(
        String::from_utf8_lossy(e.raw_message())
            .contains(r#"Unable to find template "invalid.twig""#),
        "{}",
        message(&e)
    );
    assert_eq!(e.template_line(), 4);
    assert_eq!(source_name(&e), "include.twig");
    assert_eq!(
        e.source_context().map(|s| s.code()),
        Some(include.as_slice())
    );
}

#[test]
fn testTwigExceptionGuessWithFilesystemLoaderOutsideDebugMode() {
    let loader = FilesystemLoader::new([format!("{TESTS}/Fixtures/errors")], None).unwrap();
    let twig = filesystem::environment(
        Rc::new(loader),
        &["errors_without_debug"],
        EnvironmentOptions {
            strict_variables: true,
            ..EnvironmentOptions::default()
        },
    );

    let e = render_error(&twig, "index.html", with_foo());
    assert_eq!(e.kind(), ErrorKind::Runtime);
    assert_eq!(
        message(&e),
        r#"An exception has been thrown during the rendering of a template ("Runtime error...") in "index.html" at line 3."#
    );
    assert_eq!(e.line(), Some(3));
    assert_eq!(e.file(), Some(errors_index_file().as_slice()));
    assert_eq!(
        e.source_context().map(|s| s.path().to_vec()),
        Some(errors_index_file())
    );
}
