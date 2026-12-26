//! TemplateTest.php at twig/twig 8e37d923b298a6a82023b741ec49db46bf443689:
//! rendering, blocks and parents. The templates are the `template_*` sets
//! of `tests/data/findings_templates.json` (real Twig renders them into
//! `tests/data/findings.json`); `TemplateForTest` (a template without
//! blocks or parent) is the empty template of the `template_for_test`
//! set. Names, data sets and messages are PHPUnit's.
//!
//! Not here: `testDisplayBlocksAcceptTemplateOnlyAsBlocks` (a Rust
//! [`Blocks`] entry holds a template by type, so a `[new \stdClass(),
//! 'foo']` block cannot be built) and the `getAttribute()` / `ArrayAccess`
//! methods (pending).
//!
//! Upstream: twig/twig tests/TemplateTest.php

use std::rc::Rc;

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value, error_handler};
use twig::template::{BlockRef, Blocks, Template};
use twig::{Environment, Error, ErrorKind};

use crate::findings_test::{environment, sets};

fn env(set_name: &str) -> Environment {
    let set = sets()
        .into_iter()
        .find(|s| s["name"] == set_name)
        .unwrap_or_else(|| panic!("no set {set_name}"));
    environment(&set)
}

/// `$twig->load($name)->unwrap($twig)`.
fn unwrap(twig: &Environment, name: &str) -> Rc<Template> {
    twig.load(name.as_bytes())
        .and_then(|w| w.unwrap_template(twig))
        .unwrap_or_else(|e| panic!("{e}"))
}

fn render(twig: &Environment, name: &str, context: PhpArray) -> String {
    let output = twig
        .render(name.as_bytes(), context)
        .unwrap_or_else(|e| panic!("{e}"));
    String::from_utf8(output).expect("UTF-8 output")
}

fn assert_runtime_error_contains<T>(result: Result<T, Error>, message: &str) {
    let Err(error) = result else {
        panic!("expected a RuntimeError");
    };
    assert_eq!(error.kind(), ErrorKind::Runtime, "{error}");
    let actual = String::from_utf8_lossy(error.message());
    assert!(
        actual.contains(message),
        "{actual:?} does not contain {message:?}"
    );
}

/// `getRenderTemplateWithoutOutputData`.
#[test]
fn testRenderTemplateWithoutOutput() {
    let twig = env("template_without_output");

    for name in ["empty", "for", "if"] {
        assert_eq!(render(&twig, name, PhpArray::new()), "", "{name}");
    }
}

/// `getNullCoalesceWithImportedMacroData`.
#[test]
fn testNullCoalesceWithImportedMacro() {
    for (set, expected) in [
        ("template_null_coalesce_from", "bar"),
        ("template_null_coalesce_undefined", "fallback"),
        ("template_null_coalesce_twice", "a-b"),
    ] {
        let twig = env(set);

        assert_eq!(
            render(&twig, "index.twig", PhpArray::new()).trim(),
            expected,
            "{set}"
        );
    }
}

#[test]
fn testRenderBlockWithUndefinedBlock() {
    let twig = env("template_for_test");
    let template = unwrap(&twig, "index.twig");

    assert_runtime_error_contains(
        template.render_block(&twig, b"unknown", PhpArray::new(), &Blocks::new(), true),
        r#"Block "unknown" on template "index.twig" does not exist in "index.twig"."#,
    );
}

#[test]
fn testDisplayBlockWithUndefinedBlock() {
    let twig = env("template_for_test");
    let template = unwrap(&twig, "index.twig");

    let mut out = Vec::new();
    assert_runtime_error_contains(
        template.display_block(
            &twig,
            b"unknown",
            PhpArray::new(),
            &Blocks::new(),
            true,
            None,
            &mut out,
        ),
        r#"Block "unknown" on template "index.twig" does not exist in "index.twig"."#,
    );
}

#[test]
fn testDisplayBlockWithUndefinedParentBlock() {
    let twig = env("template_for_test");
    let template = unwrap(&twig, "parent.twig");
    let mut blocks = Blocks::new();
    blocks.insert(
        b"foo".to_vec(),
        BlockRef {
            template: unwrap(&twig, "index.twig"),
            name: b"foo".to_vec(),
        },
    );

    let mut out = Vec::new();
    assert_runtime_error_contains(
        template.display_block(
            &twig,
            b"foo",
            PhpArray::new(),
            &blocks,
            false,
            None,
            &mut out,
        ),
        r#"Block "foo" should not call parent() in "index.twig" as the block does not exist in the parent template "parent.twig""#,
    );
}

/// `debugModes`. Rust renders into a buffer, not PHP's output buffers:
/// what stays checkable is that the parent block fails with a
/// `RuntimeError` in both modes.
#[test]
fn testRenderParentBlockRestoresOutputBuffersOnError() {
    for set in [
        "template_parent_block_error",
        "template_parent_block_error_debug",
    ] {
        let twig = env(set);
        let template = unwrap(&twig, "child");

        let result =
            template.render_parent_block(&twig, b"content", PhpArray::new(), &Blocks::new());
        let error = result.expect_err("Rendering the parent block must fail.");
        assert_eq!(error.kind(), ErrorKind::Runtime, "{set}: {error}");
    }
}

#[test]
fn testHasFixedParentOnlyReportsLineagesThatCanNoLongerMove() {
    let twig = env("template_fixed_parent");

    assert!(unwrap(&twig, "no_parent").has_fixed_parent());

    let constant = unwrap(&twig, "constant_parent");
    assert!(!constant.has_fixed_parent());
    constant.get_parent(&twig, &PhpArray::new()).unwrap();
    assert!(constant.has_fixed_parent());

    let dynamic = unwrap(&twig, "dynamic_parent");
    assert!(!dynamic.has_fixed_parent());
    let mut context = PhpArray::new();
    context.insert("parent", Value::from("no_parent"));
    dynamic.get_parent(&twig, &context).unwrap();
    assert!(!dynamic.has_fixed_parent());
}

/// `provideNonStringPrintValues`: the error is reported at the print,
/// with the conversion error as its previous error. PHPUnit's error
/// handler turns PHP's "Array to string conversion" warning into an
/// exception; `error_handler::with_handler` does the same here.
#[test]
fn testPrintingANonStringReportsTheErrorAtThePrintLocation() {
    for (case, value, expected_message) in [
        (
            "array",
            Value::Array(PhpArray::new()),
            "Array to string conversion",
        ),
        (
            "non-Stringable object",
            StdClass::object(PhpArray::new()),
            "Object of class stdClass could not be converted to string",
        ),
    ] {
        let twig = env("template_print");
        let mut context = PhpArray::new();
        context.insert("value", value);

        let error = error_handler::with_handler(
            error_handler::E_ALL,
            |e| Err(Thrown::new("ErrorException", e.message.clone(), 0)),
            || twig.render(b"index", context),
        )
        .expect_err("Printing a non-string value should fail.");
        assert_eq!(error.kind(), ErrorKind::Runtime, "{case}: {error}");
        assert_eq!(
            error
                .source_context()
                .map(|s| s.name().to_owned())
                .as_deref(),
            Some("index"),
            "{case}"
        );
        assert_eq!(error.template_line(), 2, "{case}");
        assert_eq!(
            error
                .previous()
                .map(|p| String::from_utf8_lossy(p.message()).into_owned())
                .as_deref(),
            Some(expected_message),
            "{case}"
        );
    }
}
