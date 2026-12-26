//! `Twig\Tests\Extension\SandboxDeprecationsTest`: the 3.29 deprecations
//! of the global sandbox methods and of `include()`'s `sandboxed`
//! argument (T003). `expectDeprecation()` is a check that the message is
//! among the collected deprecations. The `include()` templates are the
//! `sandbox_deprecations_include*` sets of
//! `tests/data/findings_templates.json`, recorded from PHP.
//!
//! Upstream: twig/twig tests/Extension/SandboxDeprecationsTest.php

use std::rc::Rc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_deprecation_contracts::{Deprecation, collect};
use twig::Environment;
use twig::extension::Extension;
use twig::extension::sandbox::SandboxExtension;
use twig::sandbox::SecurityPolicy;

use crate::findings_test::{environment_with, sets};

/// `expectDeprecation($message)`.
fn assert_deprecation(deprecations: &[Deprecation], message: &str) {
    assert!(
        deprecations
            .iter()
            .any(|d| d.message.as_slice() == message.as_bytes()),
        "{deprecations:?}"
    );
}

fn environment(set: &str, extensions: Vec<Rc<dyn Extension>>) -> Environment {
    let set = sets()
        .into_iter()
        .find(|s| s["name"] == set)
        .unwrap_or_else(|| panic!("the {set} set"));
    environment_with(&set, extensions)
}

fn render(twig: &Environment) -> String {
    String::from_utf8(twig.render(b"index", PhpArray::new()).unwrap()).unwrap()
}

#[test]
fn testEnableSandboxIsDeprecated() {
    let extension = SandboxExtension::new(Rc::new(SecurityPolicy::default()), false, None);

    let ((), deprecations) = collect(|| extension.enable_sandbox());
    assert_deprecation(
        &deprecations,
        r#"Since twig/twig 3.29: The "Twig\Extension\SandboxExtension::enableSandbox()" method is deprecated, use "Twig\Sandbox\Sandbox" to render untrusted templates instead."#,
    );

    assert!(extension.is_sandboxed(None));
}

#[test]
fn testDisableSandboxIsDeprecated() {
    let extension = SandboxExtension::new(Rc::new(SecurityPolicy::default()), false, None);
    extension.checker().set_sandboxed(true);

    let ((), deprecations) = collect(|| extension.disable_sandbox());
    assert_deprecation(
        &deprecations,
        r#"Since twig/twig 3.29: The "Twig\Extension\SandboxExtension::disableSandbox()" method is deprecated, use "Twig\Sandbox\Sandbox" to render untrusted templates instead."#,
    );

    assert!(!extension.is_sandboxed(None));
}

#[test]
fn testIsSandboxedGloballyIsDeprecated() {
    let extension = SandboxExtension::new(Rc::new(SecurityPolicy::default()), true, None);

    let (globally, deprecations) = collect(|| extension.is_sandboxed_globally());
    assert_deprecation(
        &deprecations,
        r#"Since twig/twig 3.29: The "Twig\Extension\SandboxExtension::isSandboxedGlobally()" method is deprecated, use "Twig\Sandbox\Sandbox" to render untrusted templates instead."#,
    );

    assert!(globally);
}

#[test]
fn testIncludeFunctionSandboxedArgumentIsDeprecated() {
    let twig = environment(
        "sandbox_deprecations_include",
        vec![Rc::new(SandboxExtension::new(
            Rc::new(SecurityPolicy::new(&[], &[], &[], &[], &["include"], &[])),
            false,
            None,
        ))],
    );

    let (output, deprecations) = collect(|| render(&twig));
    assert_deprecation(
        &deprecations,
        r#"Since twig/twig 3.29: The "sandboxed" argument of the "include" function is deprecated, use the "render_sandboxed" function to render untrusted templates instead."#,
    );

    assert_eq!(output, "partial content");
}

#[test]
fn testIncludeFunctionFalseSandboxedArgumentIsDeprecated() {
    let twig = environment("sandbox_deprecations_include_false", Vec::new());

    let (output, deprecations) = collect(|| render(&twig));
    assert_deprecation(
        &deprecations,
        r#"Since twig/twig 3.29: The "sandboxed" argument of the "include" function is deprecated, remove the argument as "false" has no effect."#,
    );

    assert_eq!(output, "partial content");
}

/// Node/DeprecatedTest.php: the messages of the `deprecated` tag.
///
/// Upstream: twig/twig tests/Node/DeprecatedTest.php
#[test]
fn testTriggeredMessage() {
    let twig = environment("deprecated_message", Vec::new());
    let mut context = PhpArray::new();
    context.insert("name", Value::from("%d"));

    let (result, deprecations) = collect(|| twig.render(b"100%.twig", context));
    result.unwrap();

    let messages: Vec<_> = deprecations
        .iter()
        .map(|d| String::from_utf8_lossy(&d.message).into_owned())
        .collect();
    assert_eq!(
        messages,
        [
            r#"0 in "100%.twig" at line 1."#,
            r#"4 in "100%.twig" at line 2."#,
            r#"Since foo/bar 1.1: The %s template%d in "100%.twig" at line 3."#,
        ]
    );
}
