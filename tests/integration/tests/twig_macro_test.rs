//! TwigMacroTest.php at twig/twig 8e37d923b298a6a82023b741ec49db46bf443689:
//! `TwigMacro::call_legacy()` with hand-written bodies. PHP's bodies are
//! closures that capture their parameters; a Rust body is a plain
//! function, so each one records its parameters (defaults applied as in
//! the PHP closure) in a thread-local. Names, data sets and messages are
//! PHPUnit's.
//!
//! Upstream: twig/twig tests/TwigMacroTest.php

use std::cell::RefCell;
use std::rc::Rc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use twig::template::Template;
use twig::twig_macro::{MacroBody, TwigMacro};
use twig::{Environment, Error, ErrorKind, Source};

use crate::findings_test::{environment, sets};

thread_local! {
    static CAPTURED: RefCell<Option<Vec<Value>>> = const { RefCell::new(None) };
}

/// `$captured = [...$parameters, $varargs]`, each missing parameter given
/// its default.
fn capture(slots: Vec<Option<Value>>, defaults: &[Value], varargs: PhpArray) {
    let mut captured: Vec<Value> = slots
        .into_iter()
        .zip(defaults)
        .map(|(slot, default)| slot.unwrap_or_else(|| default.clone()))
        .collect();
    captured.push(Value::Array(varargs));
    CAPTURED.with(|c| *c.borrow_mut() = Some(captured));
}

/// `static fn () => ''`.
#[expect(
    clippy::unnecessary_wraps,
    reason = "a macro body: the runtime calls it through a fixed signature"
)]
fn empty(
    _: &Rc<Template>,
    _: &Environment,
    _: Vec<Option<Value>>,
    _: PhpArray,
) -> Result<Value, Error> {
    Ok(Value::from(""))
}

/// `$nameOnly`: `($name = null, ...$varargs)`.
#[expect(
    clippy::unnecessary_wraps,
    reason = "a macro body: the runtime calls it through a fixed signature"
)]
fn name_only(
    _: &Rc<Template>,
    _: &Environment,
    slots: Vec<Option<Value>>,
    varargs: PhpArray,
) -> Result<Value, Error> {
    capture(slots, &[Value::Null], varargs);
    Ok(Value::from(""))
}

/// `($name = null, $value = null, ...$varargs)`, and `($͜context = null,
/// $value = null, ...$varargs)`.
#[expect(
    clippy::unnecessary_wraps,
    reason = "a macro body: the runtime calls it through a fixed signature"
)]
fn two_nulls(
    _: &Rc<Template>,
    _: &Environment,
    slots: Vec<Option<Value>>,
    varargs: PhpArray,
) -> Result<Value, Error> {
    capture(slots, &[Value::Null, Value::Null], varargs);
    Ok(Value::from(""))
}

/// `($name = null, $͜blocks = 'default', ...$varargs)`.
#[expect(
    clippy::unnecessary_wraps,
    reason = "a macro body: the runtime calls it through a fixed signature"
)]
fn name_blocks(
    _: &Rc<Template>,
    _: &Environment,
    slots: Vec<Option<Value>>,
    varargs: PhpArray,
) -> Result<Value, Error> {
    capture(slots, &[Value::Null, Value::from("default")], varargs);
    Ok(Value::from(""))
}

/// `$nameValueType`: `($name = null, $value = 'v', $type = 't', ...$varargs)`.
#[expect(
    clippy::unnecessary_wraps,
    reason = "a macro body: the runtime calls it through a fixed signature"
)]
fn name_value_type(
    _: &Rc<Template>,
    _: &Environment,
    slots: Vec<Option<Value>>,
    varargs: PhpArray,
) -> Result<Value, Error> {
    capture(
        slots,
        &[Value::Null, Value::from("v"), Value::from("t")],
        varargs,
    );
    Ok(Value::from(""))
}

/// A PHP array literal: a key that is a number is an integer key.
fn array(entries: &[(&str, Value)]) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in entries {
        let key = key
            .parse::<i64>()
            .map_or_else(|_| Key::from_bytes(key.as_bytes()), Key::Int);
        array.insert(key, value.clone());
    }
    array
}

fn s(value: &str) -> Value {
    Value::from(value)
}

/// A template to call the macros on: the bodies do not use it.
fn template() -> (Environment, Rc<Template>) {
    let set = sets()
        .into_iter()
        .find(|s| s["name"] == "wrapper_unwrap")
        .expect("the wrapper_unwrap set");
    let twig = environment(&set);
    let template = twig.load(b"index").unwrap().unwrap_template(&twig).unwrap();
    (twig, template)
}

/// `$macro->callLegacy($arguments, new Source('', 'index.twig'), 7)` and
/// the deprecations it triggers.
fn call_legacy(r#macro: &TwigMacro, arguments: &PhpArray) -> (Result<Value, Error>, Vec<String>) {
    let (twig, template) = template();
    let (result, deprecations) = symfony_deprecation_contracts::collect(|| {
        r#macro.call_legacy(
            &template,
            &twig,
            arguments,
            &Source::new("", "index.twig"),
            7,
        )
    });
    let messages = deprecations
        .into_iter()
        .map(|d| String::from_utf8_lossy(&d.message).into_owned())
        .collect();
    (result, messages)
}

fn assert_runtime_error(result: Result<Value, Error>, message: &str) {
    let error = result.expect_err("Expected a RuntimeError to be thrown.");
    assert_eq!(error.kind(), ErrorKind::Runtime);
    assert_eq!(String::from_utf8_lossy(error.message()), message);
}

#[test]
fn testLegacyCallEnrichesErrorsWithTheCallSiteSourceAndLine() {
    let r#macro = TwigMacro::new(b"input", empty, &[(b"name", false)], false);

    let (result, _) = call_legacy(&r#macro, &array(&[("name", s("a")), ("0", s("b"))]));
    assert_runtime_error(
        result,
        r#"Positional arguments cannot be used after named arguments for macro "input" in "index.twig" at line 7."#,
    );
}

#[test]
fn testLegacyCallDoesNotReportDeprecationsForACallThatThrows() {
    let r#macro = TwigMacro::new(b"input", empty, &[(b"name", false)], false);

    let (result, deprecations) =
        call_legacy(&r#macro, &array(&[("unknown", s("a")), ("0", s("b"))]));
    assert_runtime_error(
        result,
        r#"Positional arguments cannot be used after named arguments for macro "input" in "index.twig" at line 7."#,
    );
    assert_eq!(deprecations, Vec::<String>::new());
}

#[test]
fn testLegacyCallRejectsAnArgumentDefinedTwice() {
    let r#macro = TwigMacro::new(b"input", empty, &[(b"name", false)], false);

    let (result, _) = call_legacy(&r#macro, &array(&[("0", s("a")), ("name", s("b"))]));
    assert_runtime_error(
        result,
        r#"Argument "name" is defined twice for macro "input" in "index.twig" at line 7."#,
    );
}

struct LegacyCall {
    name: &'static str,
    signature: &'static [(&'static [u8], bool)],
    variadic: bool,
    body: MacroBody,
    arguments: PhpArray,
    expected_arguments: Vec<Value>,
    expected_deprecations: Vec<&'static str>,
}

/// `provideLegacyCalls`.
#[expect(
    clippy::too_many_lines,
    reason = "the data sets of the upstream provider"
)]
fn provide_legacy_calls() -> Vec<LegacyCall> {
    let list = |values: &[Value]| -> Value {
        let mut array = PhpArray::new();
        for value in values {
            let _ = array.push(value.clone());
        }
        Value::Array(array)
    };
    let empty_list = || list(&[]);
    vec![
        LegacyCall {
            name: "missing argument without a default is lenient and deprecated",
            signature: &[(b"name", false), (b"value", true)],
            variadic: false,
            body: two_nulls,
            arguments: PhpArray::new(),
            expected_arguments: vec![Value::Null, Value::Null, empty_list()],
            expected_deprecations: vec![
                r#"Since twig/twig 3.29: Not passing a value for the "name" argument of macro "test" is deprecated and the argument will be required in Twig 4.0; give it a default value in the macro definition or pass a value when calling it (in "index.twig" at line 7)."#,
            ],
        },
        LegacyCall {
            name: "extra positional argument is lenient and deprecated",
            signature: &[(b"name", false)],
            variadic: false,
            body: name_only,
            arguments: array(&[("0", s("a")), ("1", s("b"))]),
            expected_arguments: vec![s("a"), list(&[s("b")])],
            expected_deprecations: vec![
                r#"Since twig/twig 3.29: Passing more arguments than the macro "test" accepts is deprecated and will throw in Twig 4.0; declare a variadic argument ("...name") in the macro definition to accept extra arguments (in "index.twig" at line 7)."#,
            ],
        },
        LegacyCall {
            name: "unknown named argument is lenient and deprecated",
            signature: &[(b"name", false)],
            variadic: false,
            body: name_only,
            arguments: array(&[("name", s("a")), ("extra", s("b"))]),
            expected_arguments: vec![s("a"), Value::Array(array(&[("extra", s("b"))]))],
            expected_deprecations: vec![
                r#"Since twig/twig 3.29: Passing the unknown named argument "extra" to the macro "test" is deprecated and will throw in Twig 4.0; declare a variadic argument ("...name") in the macro definition to accept it (in "index.twig" at line 7)."#,
            ],
        },
        LegacyCall {
            name: "unknown named argument is still reported when the argument count matches the signature",
            signature: &[(b"name", false), (b"value", false)],
            variadic: false,
            body: two_nulls,
            arguments: array(&[("name", s("a")), ("extra", s("b"))]),
            expected_arguments: vec![
                s("a"),
                Value::Null,
                Value::Array(array(&[("extra", s("b"))])),
            ],
            expected_deprecations: vec![
                r#"Since twig/twig 3.29: Not passing a value for the "value" argument of macro "test" is deprecated and the argument will be required in Twig 4.0; give it a default value in the macro definition or pass a value when calling it (in "index.twig" at line 7)."#,
                r#"Since twig/twig 3.29: Passing the unknown named argument "extra" to the macro "test" is deprecated and will throw in Twig 4.0; declare a variadic argument ("...name") in the macro definition to accept it (in "index.twig" at line 7)."#,
            ],
        },
        LegacyCall {
            name: "named arguments covering the whole signature bind to their parameter, reserved names included",
            signature: &[(b"context", false), (b"value", false)],
            variadic: false,
            body: two_nulls,
            arguments: array(&[("value", s("b")), ("context", s("a"))]),
            expected_arguments: vec![s("a"), s("b"), empty_list()],
            expected_deprecations: vec![],
        },
        LegacyCall {
            name: "null named argument value satisfies a required argument",
            signature: &[(b"name", false)],
            variadic: false,
            body: name_only,
            arguments: array(&[("name", Value::Null)]),
            expected_arguments: vec![Value::Null, empty_list()],
            expected_deprecations: vec![],
        },
        LegacyCall {
            name: "a reserved argument name maps onto its prefixed parameter",
            signature: &[(b"name", true), (b"blocks", true)],
            variadic: false,
            body: name_blocks,
            arguments: array(&[("blocks", s("value"))]),
            expected_arguments: vec![Value::Null, s("value"), empty_list()],
            expected_deprecations: vec![],
        },
        LegacyCall {
            name: "skipped optional arguments before a named argument get their defaults",
            signature: &[(b"name", false), (b"value", true), (b"type", true)],
            variadic: false,
            body: name_value_type,
            arguments: array(&[("name", s("a")), ("type", s("x"))]),
            expected_arguments: vec![s("a"), s("v"), s("x"), empty_list()],
            expected_deprecations: vec![],
        },
        LegacyCall {
            name: "positional and named arguments mix under the legacy call path",
            signature: &[(b"name", false), (b"value", true), (b"type", true)],
            variadic: false,
            body: name_value_type,
            arguments: array(&[("0", s("a")), ("type", s("x"))]),
            expected_arguments: vec![s("a"), s("v"), s("x"), empty_list()],
            expected_deprecations: vec![],
        },
        LegacyCall {
            name: "known named arguments bind to their parameter and unknown ones fall into the variadic bucket",
            signature: &[(b"name", false), (b"value", true), (b"type", true)],
            variadic: true,
            body: name_value_type,
            arguments: array(&[("0", s("a")), ("type", s("submit")), ("extra", s("value"))]),
            expected_arguments: vec![
                s("a"),
                s("v"),
                s("submit"),
                Value::Array(array(&[("extra", s("value"))])),
            ],
            expected_deprecations: vec![],
        },
        LegacyCall {
            name: "a variadic macro reports nothing",
            signature: &[(b"name", false)],
            variadic: true,
            body: name_only,
            arguments: array(&[("0", s("a")), ("1", s("b")), ("extra", s("c"))]),
            expected_arguments: vec![
                s("a"),
                Value::Array(array(&[("0", s("b")), ("extra", s("c"))])),
            ],
            expected_deprecations: vec![],
        },
    ]
}

#[test]
fn testLegacyCallIsLenientButReportsFutureErrors() {
    for case in provide_legacy_calls() {
        CAPTURED.with(|c| *c.borrow_mut() = None);
        let r#macro = TwigMacro::new(b"test", case.body, case.signature, case.variadic);

        let (result, deprecations) = call_legacy(&r#macro, &case.arguments);
        result.unwrap_or_else(|e| panic!("{}: {e}", case.name));

        let captured = CAPTURED.with(|c| c.borrow_mut().take());
        assert_eq!(captured, Some(case.expected_arguments), "{}", case.name);
        assert_eq!(deprecations, case.expected_deprecations, "{}", case.name);
    }
}
