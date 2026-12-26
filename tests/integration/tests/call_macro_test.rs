//! CallMacroTest.php at twig/twig 8e37d923b298a6a82023b741ec49db46bf443689:
//! `MacroNamespace::has()` / `call()` and macro calls from templates. The
//! templates are the `macro_*` sets of `tests/data/findings_templates.json`
//! (real Twig renders them into `tests/data/findings.json`); names,
//! outputs, messages and deprecations are PHPUnit's.
//!
//! Not here: `testMacroNamespaceDoesNotBenefitFromTheTemplateSandboxExemption`
//! (a Rust `MacroNamespace` is not a PHP object value, so it never reaches
//! a security policy) and
//! `testDeprecatedCoreExtensionCallMacroAcceptsMacroNamespace` (the
//! deprecated `CoreExtension::callMacro()` runtime helper of compiled PHP
//! templates is not ported).
//!
//! Upstream: twig/twig tests/CallMacroTest.php

use std::fmt::Debug;
use std::rc::Rc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use twig::runtime::to_php_string;
use twig::template::{Blocks, Template};
use twig::{Environment, Error, ErrorKind, Source};

use crate::findings_test::{environment, sets};

/// `load($templates)`: the template `index` of the set, unwrapped.
fn load(set_name: &str) -> (Environment, Rc<Template>) {
    let set = sets()
        .into_iter()
        .find(|s| s["name"] == set_name)
        .unwrap_or_else(|| panic!("no set {set_name}"));
    let twig = environment(&set);
    let template = twig.load(b"index").unwrap().unwrap_template(&twig).unwrap();
    (twig, template)
}

fn list(values: &[&str]) -> PhpArray {
    let mut array = PhpArray::new();
    for value in values {
        let _ = array.push(Value::from(*value));
    }
    array
}

fn named(entries: &[(&str, &str)]) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in entries {
        array.insert(*key, Value::from(*value));
    }
    array
}

/// `(string) $value`.
fn string(value: Result<Value, Error>) -> String {
    let value = value.unwrap_or_else(|e| panic!("{e}"));
    to_php_string(&value)
        .unwrap_or_else(|e| panic!("{e}"))
        .to_string_lossy()
        .into_owned()
}

/// `callMacro($template, $name, $arguments)`.
fn call_macro(
    twig: &Environment,
    template: &Template,
    name: &str,
    arguments: &PhpArray,
) -> Result<Value, Error> {
    template.macro_namespace().call(
        twig,
        name.as_bytes(),
        arguments,
        &PhpArray::new(),
        1,
        &Source::new("", "index"),
    )
}

/// `collectDeprecations($fn)`: the result and the deprecation messages.
fn collect_deprecations<R>(f: impl FnOnce() -> R) -> (R, Vec<String>) {
    let (result, deprecations) = symfony_deprecation_contracts::collect(f);
    let messages = deprecations
        .into_iter()
        .map(|d| String::from_utf8_lossy(&d.message).into_owned())
        .collect();
    (result, messages)
}

fn assert_runtime_error_contains<T: Debug>(result: Result<T, Error>, message: &str) {
    let error = result.expect_err("expected a RuntimeError");
    assert_eq!(error.kind(), ErrorKind::Runtime, "{error}");
    let actual = String::from_utf8_lossy(error.message());
    assert!(
        actual.contains(message),
        "{actual:?} does not contain {message:?}"
    );
}

#[test]
fn testCallMacroResolvesPositionalAndNamedArguments() {
    let (twig, template) = load("macro_greet");

    assert_eq!(
        string(call_macro(&twig, &template, "greet", &list(&["World"]))),
        "Hello World"
    );
    assert_eq!(
        string(call_macro(
            &twig,
            &template,
            "greet",
            &named(&[("name", "World"), ("greeting", "Hi")])
        )),
        "Hi World"
    );
}

/// The reflection assertion (the public methods are `__construct`, `has`
/// and `call`) holds for the Rust type by construction: `new`, `has` and
/// `call` are its only public functions.
#[test]
fn testMacroNamespaceOnlyExposesMacroOperations() {
    let (twig, template) = load("macro_greet_required");
    let namespace = template.macro_namespace();

    assert!(namespace.has(&twig, b"greet", &PhpArray::new()).unwrap());
    assert_eq!(
        string(namespace.call(
            &twig,
            b"greet",
            &list(&["World"]),
            &PhpArray::new(),
            1,
            &Source::new("", "index")
        )),
        "Hi World"
    );
    assert!(Rc::ptr_eq(&namespace, &template.macro_namespace()));
}

#[test]
fn testCallMacroLooksMacrosUpInParentTemplates() {
    let (twig, template) = load("macro_parent");

    assert_eq!(
        string(call_macro(&twig, &template, "greet", &list(&["World"]))),
        "Hi World"
    );
}

#[test]
fn testLenientMacroCallReportsADeprecationAtTheCallSite() {
    let (twig, _) = load("macro_lenient_call");

    let (result, deprecations) = collect_deprecations(|| twig.render(b"index", PhpArray::new()));
    result.unwrap_or_else(|e| panic!("{e}"));

    assert_eq!(
        deprecations,
        [
            r#"Since twig/twig 3.29: Passing more arguments than the macro "greet" accepts is deprecated and will throw in Twig 4.0; declare a variadic argument ("...name") in the macro definition to accept extra arguments (in "index" at line 3)."#
        ]
    );
}

#[test]
fn testCallingAMacroWithACaseMismatchedNameTriggersADeprecation() {
    let (twig, _) = load("macro_case_mismatch");

    let (output, deprecations) = collect_deprecations(|| twig.render(b"index", PhpArray::new()));
    let output = output.unwrap_or_else(|e| panic!("{e}"));

    assert_eq!(String::from_utf8_lossy(&output).trim(), "Hi World");
    assert_eq!(
        deprecations,
        [
            r#"Since twig/twig 3.29: Calling the macro "greet" (defined in template "index") as "GREET" is deprecated; macro names will be case-sensitive in Twig 4.0."#
        ]
    );
}

#[test]
fn testCallMacroLooksCaseMismatchedMacrosUpInParentTemplates() {
    let (twig, template) = load("macro_parent_optional");

    let (output, deprecations) =
        collect_deprecations(|| string(call_macro(&twig, &template, "Greet", &list(&["World"]))));

    assert_eq!(output, "Hi World");
    assert_eq!(
        deprecations,
        [
            r#"Since twig/twig 3.29: Calling the macro "greet" (defined in template "parent") as "Greet" is deprecated; macro names will be case-sensitive in Twig 4.0."#
        ]
    );
}

#[test]
fn testHasMacroDeprecatesACaseMismatchedMatchOnly() {
    let (twig, template) = load("macro_greet_required");

    let ((), deprecations) = collect_deprecations(|| {
        let namespace = template.macro_namespace();
        assert!(namespace.has(&twig, b"greet", &PhpArray::new()).unwrap());
        assert!(namespace.has(&twig, b"GREET", &PhpArray::new()).unwrap());
        assert!(!namespace.has(&twig, b"missing", &PhpArray::new()).unwrap());
    });

    assert_eq!(
        deprecations,
        [
            r#"Since twig/twig 3.29: Testing whether the macro "greet" (defined in template "index") is defined as "GREET" is deprecated; macro names will be case-sensitive in Twig 4.0 and this test will return false."#
        ],
        r#"The "is defined" test must deprecate only a case-mismatched macro name."#
    );
}

#[test]
fn testCallMacroResolvesALegacyPrefixedNameWithADeprecation() {
    let (twig, template) = load("macro_greet_optional");

    let (output, deprecations) = collect_deprecations(|| {
        string(call_macro(
            &twig,
            &template,
            "macro_greet",
            &list(&["World"]),
        ))
    });

    assert_eq!(output, "Hi World");
    assert_eq!(
        deprecations,
        [
            r#"Since twig/twig 3.29: Calling the macro "greet" via the "macro_"-prefixed name "macro_greet" is deprecated; pass the bare macro name to "Twig\Node\Expression\MacroReferenceExpression" instead."#
        ]
    );
}

#[test]
fn testCallMacroPrefersAMacroActuallyNamedWithThePrefix() {
    let (twig, template) = load("macro_prefixed");

    let (output, deprecations) = collect_deprecations(|| {
        string(call_macro(
            &twig,
            &template,
            "macro_greet",
            &list(&["World"]),
        ))
    });

    assert_eq!(output, "Prefixed World");
    assert_eq!(deprecations, Vec::<String>::new());
}

#[test]
fn testCallMacroThrowsWithThePrefixedNameWhenNeitherNameExists() {
    let (twig, template) = load("macro_none");

    assert_runtime_error_contains(
        call_macro(&twig, &template, "macro_missing", &PhpArray::new()),
        r#"Macro "macro_missing" is not defined in template "index""#,
    );
}

#[test]
fn testHasMacroResolvesALegacyPrefixedNameWithADeprecation() {
    let (twig, template) = load("macro_greet_required");

    let ((), deprecations) = collect_deprecations(|| {
        let namespace = template.macro_namespace();
        assert!(
            namespace
                .has(&twig, b"macro_greet", &PhpArray::new())
                .unwrap()
        );
        assert!(
            !namespace
                .has(&twig, b"macro_missing", &PhpArray::new())
                .unwrap()
        );
    });

    assert_eq!(
        deprecations,
        [
            r#"Since twig/twig 3.29: Testing whether the macro "greet" is defined via the "macro_"-prefixed name "macro_greet" is deprecated; pass the bare macro name to "Twig\Node\Expression\MacroReferenceExpression" instead."#
        ]
    );
}

#[test]
fn testCallMacroThrowsForAnUnknownMacro() {
    let (twig, template) = load("macro_none");

    assert_runtime_error_contains(
        call_macro(&twig, &template, "missing", &PhpArray::new()),
        r#"Macro "missing" is not defined in template "index""#,
    );
}

#[test]
fn testRenderingABlockOnItsOwnReportsMacrosImportedInTheTemplateBody() {
    let (twig, template) = load("macro_block_body_import");

    assert_runtime_error_contains(
        template.render_block(&twig, b"field", PhpArray::new(), &Blocks::new(), true),
        r#"Macros imported in the body of template "index" are not available because the body was not rendered; move the "import" or "from" tag inside the block or the macro that uses it in "index" at line 1."#,
    );
}

#[test]
fn testRenderingABlockOnItsOwnUsesMacrosImportedInTheBlock() {
    let (twig, template) = load("macro_block_import");

    assert_eq!(
        template
            .render_block(&twig, b"field", PhpArray::new(), &Blocks::new(), true)
            .unwrap(),
        b"label"
    );
}

#[test]
fn testCallingAMacroOnItsOwnReportsMacrosImportedInTheTemplateBody() {
    let (twig, template) = load("macro_body_import_macro");

    assert_runtime_error_contains(
        call_macro(&twig, &template, "row", &PhpArray::new()),
        r#"Macros imported in the body of template "index" are not available because the body was not rendered"#,
    );
}

const NOT_RENDERED: &str = r#"Macros imported in the body of template "index" are not available because the body was not rendered"#;

#[test]
fn testMacrosImportedInARenderAreNotAvailableInTheNextOne() {
    // provideConditionalImports()
    for set in [
        "macro_conditional_import_block",
        "macro_conditional_from_body",
    ] {
        let (twig, template) = load(set);
        let render = |import: bool| {
            let mut context = PhpArray::new();
            context.insert("import", Value::Bool(import));
            template.render(&twig, context)
        };

        assert_eq!(render(true).unwrap(), b"label", "{set}");
        assert_runtime_error_contains(render(false), NOT_RENDERED);
    }
}

#[test]
fn testRenderingABlockAfterTheBodyReportsMacrosImportedInTheTemplateBody() {
    let (twig, template) = load("macro_block_body_import");

    assert_eq!(template.render(&twig, PhpArray::new()).unwrap(), b"label");

    assert_runtime_error_contains(
        template.render_block(&twig, b"field", PhpArray::new(), &Blocks::new(), true),
        NOT_RENDERED,
    );
}

#[test]
fn testCallingAMacroAfterTheBodyReportsMacrosImportedInTheTemplateBody() {
    let (twig, template) = load("macro_from_body_row");

    assert_eq!(template.render(&twig, PhpArray::new()).unwrap(), b"label");

    assert_runtime_error_contains(
        call_macro(&twig, &template, "row", &PhpArray::new()),
        NOT_RENDERED,
    );
}

#[test]
fn testANestedRenderOfTheSameTemplateKeepsTheMacrosImportedByTheEnclosingRender() {
    let (twig, template) = load("macro_nested_render");
    let mut context = PhpArray::new();
    context.insert("depth", Value::Int(1));

    assert_eq!(template.render(&twig, context).unwrap(), b"label0label1");
}
