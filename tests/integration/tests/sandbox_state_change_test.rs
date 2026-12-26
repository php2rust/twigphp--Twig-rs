//! `Twig\Tests\Extension\SandboxStateChangeTest`: the sandbox state
//! changes between renders of a loaded template (T003). The templates are
//! the `sandbox_state_*` sets of `tests/data/findings_templates.json`,
//! compiled with a sandbox extension; each test builds its environment
//! with its own `SandboxExtension`, as upstream's `build()` does. The
//! `evil` filter and function count their calls
//! (`twig_integration::findings::evil_calls`).
//!
//! Upstream: twig/twig tests/Extension/SandboxStateChangeTest.php

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use php2rs_compatibility_tools::value::value::PhpObject;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_deprecation_contracts::collect;
use twig::extension::sandbox::SandboxExtension;
use twig::sandbox::{SecurityPolicy, SecurityPolicyInterface, SourcePolicyInterface};
use twig::{Environment, Error, ErrorKind, Source};
use twig_integration::findings::{evil_calls, reset_evil_calls};

use crate::findings_test::{environment_with, sets};

/// `build($templates, $policy, $sandboxed, $sourcePolicy)`: the set's
/// environment with this sandbox extension.
fn build(
    set: &str,
    policy: Rc<dyn SecurityPolicyInterface>,
    sandboxed: bool,
    source_policy: Option<Rc<dyn SourcePolicyInterface>>,
) -> Environment {
    let set = sets()
        .into_iter()
        .find(|s| s["name"] == set)
        .unwrap_or_else(|| panic!("the {set} set"));
    environment_with(
        &set,
        vec![Rc::new(SandboxExtension::new(
            policy,
            sandboxed,
            source_policy,
        ))],
    )
}

fn sandbox(twig: &Environment) -> &SandboxExtension {
    twig.sandbox().expect("a sandbox extension")
}

/// `new SecurityPolicy(allowedTags: ..., allowedFilters: ..., allowedFunctions: ...)`.
fn policy(tags: &[&str], filters: &[&str], functions: &[&str]) -> Rc<SecurityPolicy> {
    Rc::new(SecurityPolicy::new(tags, filters, &[], &[], functions, &[]))
}

fn render(twig: &Environment, name: &str) -> Result<String, Error> {
    render_with(twig, name, PhpArray::new())
}

fn render_with(twig: &Environment, name: &str, context: PhpArray) -> Result<String, Error> {
    twig.render(name.as_bytes(), context)
        .map(|out| String::from_utf8(out).expect("UTF-8 output"))
}

fn parent_name() -> PhpArray {
    let mut context = PhpArray::new();
    context.insert("parent_name", Value::from("grandparent.twig"));
    context
}

/// `expectException($kind)` and `expectExceptionMessage($message)`.
fn assert_not_allowed(result: Result<String, Error>, kind: ErrorKind, message: &str) {
    let error = result.expect_err("a security error");
    assert_eq!(error.kind(), kind, "{error}");
    assert!(
        String::from_utf8_lossy(error.message()).contains(message),
        "{error}"
    );
}

/// `$e->getFilterName()` / `getFunctionName()`: the security error's
/// filter or function.
fn assert_not_allowed_name(result: Result<String, Error>, kind: ErrorKind, name: &str) {
    let error = result.expect_err("a security error");
    assert_eq!(error.kind(), kind, "{error}");
    assert_eq!(error.security_name(), Some(name.as_bytes()), "{error}");
}

#[test]
fn testEnableSandboxAfterFirstRender() {
    let twig = build("sandbox_state_upper", policy(&[], &[], &[]), false, None);

    assert_eq!(render(&twig, "t").unwrap(), "FOO");

    sandbox(&twig).enable_sandbox();

    assert_not_allowed(
        render(&twig, "t"),
        ErrorKind::SecurityNotAllowedFilter,
        r#"Filter "upper" is not allowed"#,
    );
}

#[test]
fn testDisableSandboxAfterFirstRender() {
    // Use enableSandbox() to toggle a non-global sandbox so disableSandbox() actually has an effect.
    let twig = build("sandbox_state_upper", policy(&[], &[], &[]), false, None);
    sandbox(&twig).enable_sandbox();

    assert_not_allowed_name(
        render(&twig, "t"),
        ErrorKind::SecurityNotAllowedFilter,
        "upper",
    );

    sandbox(&twig).disable_sandbox();

    assert_eq!(render(&twig, "t").unwrap(), "FOO");
}

#[test]
fn testSetSecurityPolicyTightening() {
    let permissive = policy(&[], &["upper", "escape"], &[]);
    let twig = build("sandbox_state_upper", permissive, true, None);

    assert_eq!(render(&twig, "t").unwrap(), "FOO");

    sandbox(&twig).set_security_policy(policy(&[], &["escape"], &[]));

    assert_not_allowed(
        render(&twig, "t"),
        ErrorKind::SecurityNotAllowedFilter,
        r#"Filter "upper" is not allowed"#,
    );
}

#[test]
fn testSetSecurityPolicyLoosening() {
    let twig = build("sandbox_state_upper", policy(&[], &[], &[]), true, None);

    assert_not_allowed_name(
        render(&twig, "t"),
        ErrorKind::SecurityNotAllowedFilter,
        "upper",
    );

    sandbox(&twig).set_security_policy(policy(&[], &["upper"], &[]));

    assert_eq!(render(&twig, "t").unwrap(), "FOO");
}

/// A source policy that sandboxes the templates named in `sandbox_for`.
#[derive(Default)]
struct NamedSourcePolicy {
    sandbox_for: RefCell<Vec<String>>,
}

impl SourcePolicyInterface for NamedSourcePolicy {
    fn enable_sandbox(&self, source: &Source) -> bool {
        self.sandbox_for
            .borrow()
            .iter()
            .any(|name| name == source.name())
    }
}

#[test]
fn testSourcePolicyDecisionFlip() {
    let source_policy = Rc::new(NamedSourcePolicy::default());
    let (twig, deprecations) = collect(|| {
        build(
            "sandbox_state_upper",
            policy(&[], &[], &[]),
            false,
            Some(source_policy.clone()),
        )
    });
    assert!(
        deprecations.iter().any(|d| d.message.as_slice()
            == b"Since twig/twig 3.27.0: The \"Twig\\Sandbox\\SourcePolicyInterface\" interface is deprecated with no replacement, do not pass an instance to \"Twig\\Extension\\SandboxExtension\"."),
        "{deprecations:?}"
    );

    assert_eq!(render(&twig, "t").unwrap(), "FOO");

    source_policy.sandbox_for.borrow_mut().push("t".to_owned());

    assert_not_allowed(render(&twig, "t"), ErrorKind::SecurityNotAllowedFilter, "");
}

#[test]
fn testPreWarmedParentTemplateThroughExtends() {
    let policy = policy(&["extends", "block"], &[], &[]);
    let twig = build("sandbox_state_extends", policy, false, None);

    // pre-warm with sandbox off: parent and child Template instances are now cached
    assert_eq!(render(&twig, "child.twig").unwrap(), "childHI");

    sandbox(&twig).enable_sandbox();

    assert_not_allowed(
        render(&twig, "child.twig"),
        ErrorKind::SecurityNotAllowedFilter,
        r#"Filter "upper" is not allowed"#,
    );
}

#[test]
fn testPreWarmedSharedViaSandboxedInclude() {
    let policy = policy(&["extends", "block"], &["escape"], &["include"]);
    let twig = build("sandbox_state_include", policy, false, None);

    // legitimate pre-warm of the trusted layout with sandbox off
    assert_eq!(render(&twig, "shared").unwrap(), "OK");

    // sandboxed include of user, which extends the pre-warmed shared:
    // upper is not in the allow-list, so it must throw even though shared
    // was loaded unsandboxed.
    assert_not_allowed(
        render(&twig, "top"),
        ErrorKind::SecurityNotAllowedFilter,
        r#"Filter "upper" is not allowed"#,
    );
}

#[test]
fn testMacroFromPreWarmedTemplate() {
    let policy = policy(&["import", "macro"], &[], &[]);
    let twig = build("sandbox_state_macro", policy, false, None);

    // pre-warm with sandbox off
    assert_eq!(render(&twig, "caller.twig").unwrap(), "WORLD");

    sandbox(&twig).enable_sandbox();

    assert_not_allowed(
        render(&twig, "caller.twig"),
        ErrorKind::SecurityNotAllowedFilter,
        r#"Filter "upper" is not allowed"#,
    );
}

/// The `sandbox` tag's deprecation is triggered when the template is
/// compiled (by the build script here), so this test compiles the
/// `wrapper` source again to see it.
#[test]
fn testSandboxTagAroundIncludeOfPreWarmedTemplate() {
    let policy = policy(&["extends", "block", "include"], &["escape"], &[]);
    let twig = build("sandbox_state_tag", policy, false, None);

    let (parsed, deprecations) = collect(|| {
        twig.parse_source(Source::new(
            "{% sandbox %}{% include \"user\" %}{% endsandbox %}",
            "wrapper",
        ))
    });
    parsed.unwrap();
    assert!(
        deprecations.iter().any(|d| {
            d.message.as_slice()
            == b"Since twig/twig 3.15: The \"sandbox\" tag is deprecated in \"wrapper\" at line 1."
        }),
        "{deprecations:?}"
    );

    assert_eq!(render(&twig, "shared").unwrap(), "OK");

    assert_not_allowed(
        render(&twig, "wrapper"),
        ErrorKind::SecurityNotAllowedFilter,
        r#"Filter "upper" is not allowed"#,
    );
}

#[test]
fn testTagBypassThroughPreWarmedParent() {
    let policy = policy(&["extends", "block"], &[], &["parent", "range"]);
    let twig = build("sandbox_state_for", policy, false, None);

    assert_eq!(render(&twig, "child.twig").unwrap(), "12");

    sandbox(&twig).enable_sandbox();

    assert_not_allowed(
        render(&twig, "child.twig"),
        ErrorKind::SecurityNotAllowedTag,
        r#"Tag "for" is not allowed"#,
    );
}

#[test]
fn testFunctionBypassThroughPreWarmedParent() {
    let policy = policy(&["extends", "block"], &["first"], &["parent"]);
    let twig = build("sandbox_state_range", policy, false, None);

    assert_eq!(render(&twig, "child.twig").unwrap(), "1");

    sandbox(&twig).enable_sandbox();

    assert_not_allowed(
        render(&twig, "child.twig"),
        ErrorKind::SecurityNotAllowedFunction,
        r#"Function "range" is not allowed"#,
    );
}

#[test]
fn testDynamicParentFilterRejectedWhenReachedViaMacroImport() {
    // Regression: a macro call walks getParent() to find the macro on a
    // parent template. When the imported template has a dynamic
    // {% extends %}, doGetParent() evaluates the user expression.
    // The sandbox security check must run on the imported template
    // *before* doGetParent() executes, otherwise a forbidden filter on
    // the parent name escapes the allow-list.
    let policy = policy(&["extends", "import", "macro"], &[], &[]);
    let twig = build("sandbox_state_dynamic_filter", policy, true, None);
    reset_evil_calls();

    assert_not_allowed_name(
        render_with(&twig, "caller.twig", parent_name()),
        ErrorKind::SecurityNotAllowedFilter,
        "evil",
    );
    assert_eq!(
        evil_calls(),
        0,
        "The forbidden filter must not be invoked before the security check runs."
    );
}

#[test]
fn testDynamicParentFunctionRejectedWhenReachedViaMacroImport() {
    // Same root cause as the filter case, but for functions called from
    // within the dynamic parent expression.
    let policy = policy(&["extends", "import", "macro"], &[], &[]);
    let twig = build("sandbox_state_dynamic_function", policy, true, None);
    reset_evil_calls();

    assert_not_allowed_name(
        render_with(&twig, "caller.twig", parent_name()),
        ErrorKind::SecurityNotAllowedFunction,
        "evil",
    );
    assert_eq!(
        evil_calls(),
        0,
        "The forbidden function must not be invoked before the security check runs."
    );
}

#[test]
fn testDynamicParentFilterRejectedOnPreWarmedTemplate() {
    // Same bypass, but reached after the template has been pre-warmed
    // outside the sandbox (which would have otherwise short-circuited
    // ensureSecurityChecked() at yield() time).
    let policy = policy(&["extends", "import", "macro"], &[], &[]);
    let twig = build("sandbox_state_dynamic_filter", policy, false, None);
    reset_evil_calls();

    assert_eq!(
        render_with(&twig, "caller.twig", parent_name()).unwrap(),
        "grand"
    );
    assert_eq!(evil_calls(), 1);

    sandbox(&twig).enable_sandbox();

    assert_not_allowed_name(
        render_with(&twig, "caller.twig", parent_name()),
        ErrorKind::SecurityNotAllowedFilter,
        "evil",
    );
    assert_eq!(
        evil_calls(),
        1,
        "The forbidden filter must not be invoked after the sandbox is enabled."
    );
}

/// `CountingSecurityPolicy`: counts `checkSecurity()` calls.
struct CountingSecurityPolicy {
    inner: SecurityPolicy,
    call_count: Cell<usize>,
}

impl CountingSecurityPolicy {
    fn new(inner: SecurityPolicy) -> Rc<Self> {
        Rc::new(Self {
            inner,
            call_count: Cell::new(0),
        })
    }
}

impl SecurityPolicyInterface for CountingSecurityPolicy {
    fn check_security(
        &self,
        tags: &[Vec<u8>],
        filters: &[Vec<u8>],
        functions: &[Vec<u8>],
        tests: &[Vec<u8>],
    ) -> Result<(), Error> {
        self.call_count.set(self.call_count.get() + 1);
        self.inner.check_security(tags, filters, functions, tests)
    }

    fn check_method_allowed(&self, object: &dyn PhpObject, method: &[u8]) -> Result<(), Error> {
        self.inner.check_method_allowed(object, method)
    }

    fn check_property_allowed(&self, object: &dyn PhpObject, property: &[u8]) -> Result<(), Error> {
        self.inner.check_property_allowed(object, property)
    }
}

#[test]
fn testRepeatedRendersInStableSandboxedStateRunCheckEachTime() {
    let counter =
        CountingSecurityPolicy::new(SecurityPolicy::new(&[], &["upper"], &[], &[], &[], &[]));
    let twig = build("sandbox_state_upper", counter.clone(), true, None);

    for _ in 0..5 {
        assert_eq!(render(&twig, "x").unwrap(), "X");
    }

    // The per-render check is intentionally re-run on every yield(): the cached verdict was
    // the source of the original bypass. Asserting >= 5 documents the new contract.
    assert!(
        counter.call_count.get() >= 5,
        "{}",
        counter.call_count.get()
    );
}

#[test]
fn testNoCheckWhenSandboxRemainsOff() {
    let counter = CountingSecurityPolicy::new(SecurityPolicy::default());
    let twig = build("sandbox_state_upper", counter.clone(), false, None);

    for _ in 0..5 {
        assert_eq!(render(&twig, "x").unwrap(), "X");
    }

    assert_eq!(counter.call_count.get(), 0);
}
