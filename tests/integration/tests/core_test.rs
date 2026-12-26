//! `Twig\Tests\Extension\CoreTest`: the sandboxed `include()` tests
//! (T003). The templates are the `core_sandboxed_include*` sets of
//! `tests/data/findings_templates.json`, recorded from PHP. Templates are
//! compiled ahead of time, so the security check of a sandboxed include
//! runs when it renders, whether or not the template was loaded before.
//!
//! `core_extension_keeps_the_default_timezone_of_its_first_use` checks
//! T048 against PHP (`getTimezone()` caches the default zone).
//!
//! The other tests call the `CoreExtension` helpers as the runtime does
//! (a `Call` of a loaded template, UTF-8), with Rust versions of the
//! test iterators (`CoreTestIterator` and its aggregates). The
//! `SimpleXMLElement` provider cases are not ported: there is no
//! `SimpleXML` object in Rust. The `include()` tests use the
//! `core_include_*` sets.
//!
//! Upstream: twig/twig tests/Extension/CoreTest.php

use std::iter;
use std::rc::Rc;
#[expect(
    clippy::disallowed_types,
    reason = "the test iterators share one position with their iterators, as PHP's handle does"
)]
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::date;
use php2rs_compatibility_tools::value::iteration::{Generator, PhpIterator};
use php2rs_compatibility_tools::value::object::{ArrayIterator, ArrayObject, GenericObject};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, PhpString, Thrown, Value, ops};
use symfony_deprecation_contracts::collect;
use twig::extension::sandbox::SandboxExtension;
use twig::markup::Markup;
use twig::runtime::{Call, R, core};
use twig::sandbox::SecurityPolicy;
use twig::{Environment, ErrorKind};

use crate::findings_test::{environment as findings_environment, environment_with, recorded, sets};

/// The environment of `set` with a sandbox extension (not sandboxed
/// globally) and this policy.
fn environment(set: &str, policy: SecurityPolicy) -> Environment {
    let set = sets()
        .into_iter()
        .find(|s| s["name"] == set)
        .unwrap_or_else(|| panic!("the {set} set"));
    environment_with(
        &set,
        vec![Rc::new(SandboxExtension::new(Rc::new(policy), false, None))],
    )
}

/// `new SecurityPolicy(allowedFunctions: ['include'])`.
fn include_only() -> SecurityPolicy {
    SecurityPolicy::new(&[], &[], &[], &[], &["include"], &[])
}

#[test]
fn testSandboxedInclude() {
    let twig = environment("core_sandboxed_include", include_only());

    let error = twig.render(b"index", PhpArray::new()).unwrap_err();
    assert!(error.kind().is_security_error(), "{error}");
}

#[test]
fn testSandboxedIncludeWithPreloadedTemplate() {
    let twig = environment("core_sandboxed_include", include_only());

    twig.load(b"included").unwrap();

    let error = twig.render(b"index", PhpArray::new()).unwrap_err();
    assert!(error.kind().is_security_error(), "{error}");
}

#[test]
fn testSandboxedIncludeResultStaysEscapedWhenAssigned() {
    let twig = environment(
        "core_sandboxed_include_assigned",
        SecurityPolicy::new(&[], &["escape"], &[], &[], &["include"], &[]),
    );
    let mut context = PhpArray::new();
    context.insert("evil", Value::from("<script>"));

    assert_eq!(twig.render(b"index", context).unwrap(), b"[&lt;script&gt;]");
}

/// T048: `CoreExtension::getTimezone()` keeps the default timezone of its
/// first use; a new environment reads the new default (recorded from PHP).
#[test]
fn core_extension_keeps_the_default_timezone_of_its_first_use() {
    let expected = &recorded()["T048"];
    let set = sets()
        .into_iter()
        .find(|s| s["name"] == "timezone_cache")
        .expect("the timezone_cache set");
    let render = |twig: &Environment| {
        String::from_utf8(twig.render(b"t", PhpArray::new()).unwrap()).unwrap()
    };
    let twig = environment_with(&set, Vec::new());
    let first = render(&twig);
    date::date_default_timezone_set("Asia/Tokyo");
    let second = render(&twig);
    let other = render(&environment_with(&set, Vec::new()));
    date::date_default_timezone_set("UTC");

    assert_eq!(
        [first, second, other],
        [
            expected[0].as_str().unwrap(),
            expected[1].as_str().unwrap(),
            expected[2].as_str().unwrap()
        ]
    );
}

// ---- the CoreExtension helpers, called as the runtime calls them ----

/// The state of a `CoreTestIterator`, shared by the object, its
/// aggregates and the iterators `foreach` takes from them (PHP's object
/// handle).
#[derive(Debug)]
struct CoreTestIteratorState {
    position: usize,
}

/// `CoreTestIterator`: an `\Iterator` over `values` in the order of
/// `keys`. `current()` throws unless values may be read, and `next()`
/// throws on reaching `max_position` (`count($values) + 1` by default).
#[derive(Debug, Clone)]
struct CoreTestIterator {
    values: PhpArray,
    keys: Vec<Value>,
    allow_value_access: bool,
    max_position: usize,
    #[expect(
        clippy::disallowed_types,
        reason = "the object and its iterators share one position, as PHP's handle does"
    )]
    state: Arc<Mutex<CoreTestIteratorState>>,
}

impl CoreTestIterator {
    fn new(values: &PhpArray, allow_value_access: bool, max_position: Option<usize>) -> Self {
        Self {
            values: values.clone(),
            keys: values.keys().map(Key::to_value).collect(),
            allow_value_access,
            max_position: max_position.unwrap_or(values.len() + 1),
            #[expect(
                clippy::disallowed_types,
                reason = "the object and its iterators share one position, as PHP's handle does"
            )]
            state: Arc::new(Mutex::new(CoreTestIteratorState { position: 0 })),
        }
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "a test object: a panic while the lock is held is a test failure"
    )]
    fn position(&self) -> MutexGuard<'_, CoreTestIteratorState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn logic_exception(message: impl Into<PhpString>) -> Thrown {
        Thrown::new("LogicException", message, 0)
    }

    fn value(self) -> Value {
        Value::new_object(self)
    }
}

impl PhpIterator for CoreTestIterator {
    fn rewind(&mut self) -> Result<(), Thrown> {
        self.position().position = 0;
        Ok(())
    }

    fn valid(&mut self) -> Result<bool, Thrown> {
        Ok(self.position().position < self.keys.len())
    }

    fn current(&mut self) -> Result<Value, Thrown> {
        if !self.allow_value_access {
            return Err(Self::logic_exception(
                "Code should only use the keys, not the values provided by iterator.",
            ));
        }
        let key = self.key()?;
        Ok(Key::from_value(&key)
            .and_then(|k| self.values.get(&k).cloned())
            .unwrap_or(Value::Null))
    }

    fn key(&mut self) -> Result<Value, Thrown> {
        let position = self.position().position;
        Ok(self.keys.get(position).cloned().unwrap_or(Value::Null))
    }

    fn next(&mut self) -> Result<(), Thrown> {
        let mut state = self.position();
        state.position += 1;
        let position = state.position;
        drop(state);
        if position == self.max_position {
            return Err(Self::logic_exception(format!(
                "Code should not iterate beyond {}.",
                self.max_position
            )));
        }
        Ok(())
    }
}

impl PhpObject for CoreTestIterator {
    fn class(&self) -> &'static str {
        "Twig\\Tests\\Extension\\CoreTestIterator"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        matches!(class.trim_start_matches('\\'), "Iterator" | "Traversable")
    }

    fn iterator(&self) -> Option<Result<Box<dyn PhpIterator>, Thrown>> {
        Some(Ok(Box::new(self.clone())))
    }
}

/// `CoreTestIteratorAggregate` (`depth` 1) and
/// `CoreTestIteratorAggregateAggregate` (`depth` 2): `getIterator()`
/// gives the same inner object each time, down to one `CoreTestIterator`.
#[derive(Debug, Clone)]
struct CoreTestIteratorAggregate {
    iterator: CoreTestIterator,
    depth: u8,
}

impl CoreTestIteratorAggregate {
    fn value(iterator: CoreTestIterator, depth: u8) -> Value {
        Value::new_object(Self { iterator, depth })
    }
}

impl PhpObject for CoreTestIteratorAggregate {
    fn class(&self) -> &'static str {
        if self.depth == 1 {
            "Twig\\Tests\\Extension\\CoreTestIteratorAggregate"
        } else {
            "Twig\\Tests\\Extension\\CoreTestIteratorAggregateAggregate"
        }
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        matches!(
            class.trim_start_matches('\\'),
            "IteratorAggregate" | "Traversable"
        )
    }

    fn iterator(&self) -> Option<Result<Box<dyn PhpIterator>, Thrown>> {
        // the inner aggregate's getIterator(), down to the iterator itself
        Some(Ok(Box::new(self.iterator.clone())))
    }
}

/// The anonymous `\ArrayAccess` and `\IteratorAggregate` of
/// `testCycleWithArrayAccessAndTraversableButNotCountable`: every offset
/// exists and is `'val'`, iterating gives `'odd'` then `'even'`.
#[derive(Debug, Clone)]
struct OddEvenSequence;

impl PhpObject for OddEvenSequence {
    fn class(&self) -> &'static str {
        "ArrayAccess@anonymous"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        matches!(
            class.trim_start_matches('\\'),
            "ArrayAccess" | "IteratorAggregate" | "Traversable"
        )
    }

    fn offset_exists(&self, _offset: &Value) -> Option<Result<bool, Thrown>> {
        Some(Ok(true))
    }

    fn offset_get(&self, _offset: &Value) -> Option<Result<Value, Thrown>> {
        Some(Ok(Value::from("val")))
    }

    /// `getIterator()` is a generator of `'odd'` then `'even'`.
    fn traverse(&self) -> Option<Result<Vec<(Value, Value)>, Thrown>> {
        Some(Ok(vec![
            (Value::Int(0), Value::from("odd")),
            (Value::Int(1), Value::from("even")),
        ]))
    }
}

/// A list of strings.
fn list<const N: usize>(values: [&str; N]) -> PhpArray {
    PhpArray::list(values.map(Value::from))
}

/// A list of ints.
fn ints(values: impl IntoIterator<Item = i64>) -> PhpArray {
    PhpArray::list(values.into_iter().map(Value::Int))
}

/// An array with these keys and values.
fn assoc<const N: usize>(pairs: [(&str, Value); N]) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in pairs {
        array.insert(Key::from_bytes(key.as_bytes()), value);
    }
    array
}

/// `assertSame()`.
#[track_caller]
fn assert_same(expected: &Value, actual: &Value, case: &str) {
    assert!(
        expected.identical(actual),
        "{case}: expected {expected:?}, got {actual:?}"
    );
}

/// Calls a core extension helper with a `Call` of a loaded template of
/// the `node_compile` set, in UTF-8.
fn call(f: fn(&Call<'_>, Vec<Value>) -> R, args: Vec<Value>) -> R {
    call_in(b"UTF-8", f, args)
}

/// [`call`] with an environment in `charset` (the `$charset` argument of
/// the `CoreExtension` helpers).
fn call_in(charset: &[u8], f: fn(&Call<'_>, Vec<Value>) -> R, args: Vec<Value>) -> R {
    let set = sets()
        .into_iter()
        .find(|s| s["name"] == "node_compile")
        .expect("the node_compile set");
    let env = findings_environment(&set);
    env.set_charset(charset);
    let template = env
        .load(b"ModuleTest/layout")
        .and_then(|t| t.unwrap_template(&env))
        .expect("a template");
    let context = PhpArray::new();
    let call = Call {
        env: &env,
        template: &template,
        context: &context,
        line: 1,
    };
    f(&call, args)
}

#[test]
fn testCycleFunction() {
    let cases: Vec<(PhpArray, i64, Value)> = vec![
        (ints([1, 2, 3]), 0, Value::Int(1)),
        (ints([1, 2, 3]), 1, Value::Int(2)),
        (ints([1, 2, 3]), 2, Value::Int(3)),
        (ints([1, 2, 3]), 3, Value::Int(1)),
        (
            PhpArray::list([Value::Bool(false), Value::Int(0), Value::Null]),
            0,
            Value::Bool(false),
        ),
        (
            PhpArray::list([Value::Bool(false), Value::Int(0), Value::Null]),
            1,
            Value::Int(0),
        ),
        (
            PhpArray::list([Value::Bool(false), Value::Int(0), Value::Null]),
            2,
            Value::Null,
        ),
        (
            PhpArray::list([
                Value::Array(list(["a", "b"])),
                Value::Array(list(["c", "d"])),
            ]),
            3,
            Value::Array(list(["c", "d"])),
        ),
    ];
    for (values, position, expected) in cases {
        let actual = call(
            core::cycle,
            vec![Value::Array(values.clone()), Value::Int(position)],
        )
        .expect("a value");
        assert_same(&expected, &actual, &format!("{values:?} at {position}"));
    }
}

#[test]
fn testCycleFunctionThrowRuntimeError() {
    // 'empty' and 'non-countable' (an empty `\ArrayObject` subclass)
    for (case, values) in [
        ("empty", Value::Array(PhpArray::new())),
        (
            "non-countable",
            Value::new_object(ArrayObject::new(PhpArray::new())),
        ),
    ] {
        let error = call(core::cycle, vec![values, Value::Int(0)]).expect_err(case);
        assert_eq!(error.kind(), ErrorKind::Runtime, "{case}: {error}");
    }
}

#[test]
fn testRandomFunction() {
    let range = |from: i64, to: i64| ints(from..=to);
    let cases: Vec<(&str, PhpArray, Value, Value)> = vec![
        (
            "array",
            list(["apple", "orange", "citrus"]),
            Value::Array(list(["apple", "orange", "citrus"])),
            Value::Null,
        ),
        (
            "Traversable",
            list(["apple", "orange", "citrus"]),
            Value::new_object(ArrayObject::new(list(["apple", "orange", "citrus"]))),
            Value::Null,
        ),
        (
            "unicode string",
            list(["Ä", "€", "é"]),
            Value::from("Ä€é"),
            Value::Null,
        ),
        (
            "numeric but string",
            list(["1", "2", "3"]),
            Value::from("123"),
            Value::Null,
        ),
        ("integer", range(0, 5), Value::Int(5), Value::Null),
        ("float", range(0, 5), Value::Float(5.9), Value::Null),
        ("negative", ints([0, -1, -2]), Value::Int(-2), Value::Null),
        (
            "min max int",
            range(50, 100),
            Value::Int(50),
            Value::Int(100),
        ),
        (
            "min max float",
            range(-10, 10),
            Value::Float(-9.5),
            Value::Float(9.5),
        ),
        ("min null", range(0, 100), Value::Null, Value::Int(100)),
    ];
    for (case, expected_in, value1, value2) in cases {
        for _ in 0..100 {
            let actual = call(core::random, vec![value1.clone(), value2.clone()]).expect(case);
            assert!(
                expected_in.values().any(|v| v.identical(&actual)),
                "{case}: {actual:?}"
            );
        }
    }
}

#[test]
fn testRandomFunctionWithoutParameter() {
    // mt_getrandmax()
    let max = i64::from(i32::MAX);
    for _ in 0..100 {
        let value = call(core::random, Vec::new()).expect("a value");
        assert!(
            matches!(value, Value::Int(v) if (0..=max).contains(&v)),
            "{value:?}"
        );
    }
}

#[test]
fn testRandomFunctionReturnsAsIs() {
    assert_same(
        &Value::from(""),
        &call(core::random, vec![Value::from("")]).expect("a value"),
        "''",
    );

    let instance = Value::new_object(GenericObject::new("stdClass", PhpArray::new()));
    assert_same(
        &instance,
        &call(core::random, vec![instance.clone()]).expect("a value"),
        "an object",
    );
}

#[test]
fn testRandomFunctionOfEmptyArrayThrowsException() {
    let error = call(core::random, vec![Value::Array(PhpArray::new())]).expect_err("an error");
    assert_eq!(error.kind(), ErrorKind::Runtime, "{error}");
}

/// `iconv($from, $to, $string)`.
fn iconv(from: &str, to: &str, string: &[u8]) -> Vec<u8> {
    php_iconv::iconv(from, to, string).expect("a conversion")
}

#[test]
fn testRandomFunctionOnNonUTF8String() {
    let text = iconv("UTF-8", "ISO-8859-1", "Äé".as_bytes());
    for _ in 0..30 {
        let rand = call_in(
            b"ISO-8859-1",
            core::random,
            vec![Value::String(PhpString::from(text.clone()))],
        )
        .expect("a character");
        let Value::String(rand) = rand else {
            panic!("a string, got {rand:?}");
        };
        let rand = iconv("ISO-8859-1", "UTF-8", rand.as_bytes());
        assert!(
            ["Ä".as_bytes(), "é".as_bytes()].contains(&rand.as_slice()),
            "{rand:?}"
        );
    }
}

#[test]
fn testReverseFilterOnNonUTF8String() {
    let input = iconv("UTF-8", "ISO-8859-1", "Äé".as_bytes());
    let output = call_in(
        b"ISO-8859-1",
        core::reverse,
        vec![Value::String(PhpString::from(input))],
    )
    .expect("a string");
    let Value::String(output) = output else {
        panic!("a string, got {output:?}");
    };
    assert_eq!(
        iconv("ISO-8859-1", "UTF-8", output.as_bytes()),
        "éÄ".as_bytes()
    );
}

fn letters() -> PhpArray {
    let mut i = PhpArray::new();
    for (k, v) in [(1, "a"), (2, "b"), (3, "c")] {
        i.insert(k, Value::from(v));
    }
    i
}

#[test]
fn testTwigFirst() {
    let cases = [
        (Value::from("a"), Value::from("abc")),
        (Value::Int(1), Value::Array(ints([1, 2, 3]))),
        (Value::from(""), Value::Null),
        (Value::from(""), Value::from("")),
        (
            Value::from("a"),
            CoreTestIterator::new(&letters(), true, Some(3)).value(),
        ),
    ];
    for (expected, input) in cases {
        let actual = call(core::first, vec![input.clone()]).expect("a value");
        assert_same(&expected, &actual, &format!("{input:?}"));
    }
}

#[test]
fn testTwigLast() {
    let cases = [
        (Value::from("c"), Value::from("abc")),
        (Value::Int(3), Value::Array(ints([1, 2, 3]))),
        (Value::from(""), Value::Null),
        (Value::from(""), Value::from("")),
        (
            Value::from("c"),
            CoreTestIterator::new(&letters(), true, None).value(),
        ),
    ];
    for (expected, input) in cases {
        let actual = call(core::last, vec![input.clone()]).expect("a value");
        assert_same(&expected, &actual, &format!("{input:?}"));
    }
}

/// The `SimpleXMLElement` case is not ported: there is no `SimpleXML`
/// object in Rust.
#[test]
fn testArrayKeysFilter() {
    let array = assoc([
        ("a", Value::from("a1")),
        ("b", Value::from("b1")),
        ("c", Value::from("c1")),
    ]);
    let keys = Value::Array(list(["a", "b", "c"]));
    let cases = [
        (keys.clone(), Value::Array(array.clone())),
        (
            keys.clone(),
            CoreTestIterator::new(&array, false, None).value(),
        ),
        (
            keys.clone(),
            CoreTestIteratorAggregate::value(CoreTestIterator::new(&array, false, None), 1),
        ),
        (
            keys,
            CoreTestIteratorAggregate::value(CoreTestIterator::new(&array, false, None), 2),
        ),
        (Value::Array(PhpArray::new()), Value::Null),
    ];
    for (expected, input) in cases {
        let actual = call(core::keys, vec![input.clone()]).expect("a value");
        assert_same(&expected, &actual, &format!("{input:?}"));
    }
}

/// The `SimpleXMLElement` case is not ported: there is no `SimpleXML`
/// object in Rust.
#[test]
fn testInFilter() {
    let set = sets()
        .into_iter()
        .find(|s| s["name"] == "node_compile")
        .expect("the node_compile set");
    let env = findings_environment(&set);
    let mut array = ints([1, 2]);
    array.insert(Key::from_bytes(b"a"), Value::Int(3));
    for v in [5, 6, 7] {
        let _ = array.push(Value::Int(v));
    }
    let iterator = |max: Option<usize>| CoreTestIterator::new(&array, true, max);
    let cases = [
        (true, Value::Int(1), Value::Array(array.clone())),
        (true, Value::from("3"), Value::Array(array.clone())),
        (true, Value::from("3"), Value::from("abc3def")),
        (true, Value::Int(1), iterator(Some(1)).value()),
        (true, Value::from("3"), iterator(Some(3)).value()),
        (
            true,
            Value::from("3"),
            CoreTestIteratorAggregate::value(iterator(Some(3)), 2),
        ),
        (false, Value::Int(4), Value::Array(array.clone())),
        (false, Value::Int(4), iterator(None).value()),
        (
            false,
            Value::Int(4),
            CoreTestIteratorAggregate::value(iterator(None), 2),
        ),
        (false, Value::Int(1), Value::Int(1)),
    ];
    for (expected, value, compare) in cases {
        let actual = core::in_filter(&env, &value, &compare).expect("a result");
        assert_eq!(actual, expected, "{value:?} in {compare:?}");
    }
}

/// The `SimpleXMLElement` case is not ported: there is no `SimpleXML`
/// object in Rust.
#[test]
#[expect(clippy::too_many_lines, reason = "the upstream provider, case by case")]
fn testSliceFilter() {
    let i = assoc([
        ("a", Value::Int(1)),
        ("b", Value::Int(2)),
        ("c", Value::Int(3)),
        ("d", Value::Int(4)),
    ]);
    let iterator = || CoreTestIterator::new(&i, true, None);
    let cases: Vec<(Value, Value, i64, Value, bool)> = vec![
        (
            Value::Array(assoc([("a", Value::Int(1))])),
            Value::Array(i.clone()),
            0,
            Value::Int(1),
            true,
        ),
        (
            Value::Array(assoc([("a", Value::Int(1))])),
            Value::Array(i.clone()),
            0,
            Value::Int(1),
            false,
        ),
        (
            Value::Array(assoc([("b", Value::Int(2)), ("c", Value::Int(3))])),
            Value::Array(i.clone()),
            1,
            Value::Int(2),
            false,
        ),
        (
            Value::Array(ints([1])),
            Value::Array(ints([1, 2, 3, 4])),
            0,
            Value::Int(1),
            false,
        ),
        (
            Value::Array(ints([2, 3])),
            Value::Array(ints([1, 2, 3, 4])),
            1,
            Value::Int(2),
            false,
        ),
        (
            Value::Array(ints([2, 3])),
            iterator().value(),
            1,
            Value::Int(2),
            false,
        ),
        (
            Value::Array(ints([2, 3])),
            CoreTestIterator::new(&i, true, Some(3)).value(),
            1,
            Value::Int(2),
            false,
        ),
        (
            Value::Array(assoc([("c", Value::Int(3)), ("d", Value::Int(4))])),
            CoreTestIteratorAggregate::value(iterator(), 1),
            2,
            Value::Null,
            true,
        ),
        (
            Value::Array(i.clone()),
            iterator().value(),
            0,
            Value::Int(4 + 10),
            true,
        ),
        (
            Value::Array(PhpArray::new()),
            iterator().value(),
            4 + 10,
            Value::Null,
            false,
        ),
        (
            Value::from("de"),
            Value::from("abcdef"),
            3,
            Value::Int(2),
            false,
        ),
        (
            Value::Array(PhpArray::new()),
            Value::new_object(ArrayIterator::new(ints([1, 2]))),
            3,
            Value::Null,
            false,
        ),
    ];
    for (expected, input, start, length, preserve_keys) in cases {
        let actual = call(
            core::slice,
            vec![
                input.clone(),
                Value::Int(start),
                length.clone(),
                Value::Bool(preserve_keys),
            ],
        )
        .expect("a value");
        assert_same(
            &expected,
            &actual,
            &format!("{input:?}, {start}, {length:?}, {preserve_keys}"),
        );
    }
}

#[test]
fn testCompare() {
    let s = Value::from;
    let cases: Vec<(i64, Value, Value)> = vec![
        (0, s("a"), s("a")),
        // from https://wiki.php.net/rfc/string_to_number_comparison
        (0, Value::Int(0), s("0")),
        (0, Value::Int(0), s("0.0")),
        (-1, Value::Int(0), s("foo")),
        (1, Value::Int(0), s("")),
        (0, Value::Int(42), s("   42")),
        (-1, Value::Int(42), s("42foo")),
        (0, s("0"), s("0")),
        (0, s("0"), s("0.0")),
        (-1, s("0"), s("foo")),
        (1, s("0"), s("")),
        (0, s("42"), s("   42")),
        (-1, s("42"), s("42foo")),
        (0, Value::Int(42), s("000042")),
        (0, Value::Int(42), s("42.0")),
        (0, Value::Float(42.0), s("+42.0E0")),
        (0, Value::Int(0), s("0e214987142012")),
        (0, s("42"), s("000042")),
        (0, s("42"), s("42.0")),
        (0, s("42.0"), s("+42.0E0")),
        (0, s("0"), s("0e214987142012")),
        (0, Value::Int(42), s("   42")),
        (0, Value::Int(42), s("42   ")),
        (-1, Value::Int(42), s("42abc")),
        (-1, Value::Int(42), s("abc42")),
        (-1, Value::Int(0), s("abc42")),
        (0, Value::Float(42.0), s("   42.0")),
        (0, Value::Float(42.0), s("42.0   ")),
        (-1, Value::Float(42.0), s("42.0abc")),
        (-1, Value::Float(42.0), s("abc42.0")),
        (-1, Value::Float(0.0), s("abc42.0")),
        (0, Value::Float(f64::INFINITY), s("INF")),
        (0, Value::Float(f64::NEG_INFINITY), s("-INF")),
        (0, Value::Float(f64::INFINITY), s("1e1000")),
        (0, Value::Float(f64::NEG_INFINITY), s("-1e1000")),
        (-1, Value::Int(10), Value::Int(20)),
        (-1, s("10"), Value::Int(20)),
        (-1, Value::Int(10), s("20")),
        (1, Value::Int(42), s(" foo")),
        (0, Value::Int(42), s("42\x0c")),
        (
            1,
            Value::Int(42),
            Value::String(PhpString::from(&b"\x0042"[..])),
        ),
    ];
    for (expected, a, b) in cases {
        assert_eq!(core::compare(&a, &b), expected, "compare({a:?}, {b:?})");
        assert_eq!(-core::compare(&b, &a), expected, "-compare({b:?}, {a:?})");
    }
}

#[test]
fn testCompareNAN() {
    let nan = Value::Float(f64::NAN);
    assert_eq!(core::compare(&nan, &Value::from("NAN")), 1);
    assert_eq!(core::compare(&Value::from("NAN"), &nan), 1);
    assert_eq!(core::compare(&nan, &Value::from("foo")), 1);
    assert_eq!(core::compare(&Value::from("foo"), &nan), 1);
}

/// The environment of a `core_include*` set (`included` is `content` or
/// empty).
fn include_environment(set: &str) -> Environment {
    let set = sets()
        .into_iter()
        .find(|s| s["name"] == set)
        .unwrap_or_else(|| panic!("the {set} set"));
    findings_environment(&set)
}

#[test]
fn testIncludeReturnsMarkupForRenderedContent() {
    let twig = include_environment("core_include_content");

    let result = core::include_template(
        &twig,
        &PhpArray::new(),
        &Value::from("included"),
        &Value::Array(PhpArray::new()),
        true,
        false,
    )
    .expect("a result");

    let Value::Object(object) = &result else {
        panic!("not a Markup: {result:?}");
    };
    assert_eq!(object.class(), Markup::CLASS, "{result:?}");
    assert_eq!(
        ops::to_string(&result).expect("a string"),
        PhpString::from("content")
    );
}

#[test]
fn testIncludeReturnsAnEmptyStringForEmptyContent() {
    let twig = include_environment("core_include_empty");

    let result = core::include_template(
        &twig,
        &PhpArray::new(),
        &Value::from("included"),
        &Value::Array(PhpArray::new()),
        true,
        false,
    )
    .expect("a result");
    assert_same(&Value::from(""), &result, "empty content");
}

#[test]
fn testIncludeReturnsAnEmptyStringForIgnoredMissingTemplate() {
    let twig = include_environment("core_include_empty");

    let result = core::include_template(
        &twig,
        &PhpArray::new(),
        &Value::from("missing"),
        &Value::Array(PhpArray::new()),
        true,
        true,
    )
    .expect("a result");
    assert_same(&Value::from(""), &result, "an ignored missing template");
}

/// `@group legacy`: a non-countable sequence is deprecated.
#[test]
fn testCycleWithArrayAccessAndTraversableButNotCountable() {
    let (result, _) = collect(|| {
        call(
            core::cycle,
            vec![Value::new_object(OddEvenSequence), Value::Int(0)],
        )
    });

    assert_same(
        &Value::from("odd"),
        &result.expect("a value"),
        "cycle should return the first item from the traversable sequence, not the sequence itself.",
    );
}

/// A generator that yields these pairs.
fn generator<const N: usize>(pairs: [(Value, &str); N]) -> Value {
    Generator::object(
        pairs
            .map(|(key, value)| Ok((key, Value::from(value))))
            .into_iter(),
    )
}

#[test]
fn testRandomFunctionPicksAnyItemOfATraversableWithRepeatedKeys() {
    let mut picks: Vec<String> = (0..100)
        .map(|_| {
            let pages = generator([(Value::Int(0), "first"), (Value::Int(0), "second")]);
            let pick = call(core::random, vec![pages]).unwrap();
            pick.to_php_string().unwrap().to_string_lossy().into_owned()
        })
        .collect();
    picks.sort();
    picks.dedup();

    assert_eq!(picks, ["first", "second"]);
}

#[test]
fn testMergeAndReverseRenumberNumericStringKeysOfATraversable() {
    let items = || {
        generator([
            (Value::from("1"), "a"),
            (Value::from("x"), "b"),
            (Value::from("1"), "c"),
        ])
    };

    assert_same(
        &Value::Array(assoc([
            ("0", Value::from("z")),
            ("1", Value::from("a")),
            ("x", Value::from("b")),
            ("2", Value::from("c")),
        ])),
        &call(core::merge, vec![Value::Array(list(["z"])), items()]).unwrap(),
        "merge",
    );
    assert_same(
        &Value::Array(assoc([
            ("0", Value::from("c")),
            ("x", Value::from("b")),
            ("1", Value::from("a")),
        ])),
        &call(core::reverse, vec![items()]).unwrap(),
        "reverse",
    );
}

/// The result of `f` and the deprecation of a key of type `key_type`
/// given to the filter `filter`.
fn with_key_deprecation(key_type: &str, filter: &str, f: impl FnOnce() -> R) -> Value {
    let (result, deprecations) = collect(f);
    let messages: Vec<_> = deprecations
        .iter()
        .map(|d| String::from_utf8_lossy(&d.message).into_owned())
        .collect();
    let expected = format!(
        r#"Since twig/twig 3.32: Passing a traversable that yields a key of type "{key_type}" to the "{filter}" filter is deprecated; only integer and string keys are supported in Twig 4.0."#
    );
    assert!(messages.contains(&expected), "{messages:?}");
    assert!(
        messages.iter().all(|m| m.starts_with("Since twig/twig ")),
        "{messages:?}"
    );
    result.unwrap()
}

#[test]
fn testMergeWithATraversableYieldingANonIntegerNonStringKey() {
    let items = generator([
        (Value::Bool(true), "a"),
        (Value::from("x"), "b"),
        (Value::Bool(true), "c"),
    ]);

    assert_same(
        &Value::Array(assoc([
            ("0", Value::from("a")),
            ("x", Value::from("b")),
            ("1", Value::from("c")),
        ])),
        &with_key_deprecation("bool", "merge", || call(core::merge, vec![items])),
        "merge",
    );
}

#[test]
fn testReverseWithATraversableYieldingANonIntegerNonStringKey() {
    let items = generator([
        (Value::from("x"), "a"),
        (Value::Bool(true), "b"),
        (Value::Bool(false), "c"),
    ]);

    assert_same(
        &Value::Array(assoc([
            ("0", Value::from("c")),
            ("1", Value::from("b")),
            ("x", Value::from("a")),
        ])),
        &with_key_deprecation("bool", "reverse", || call(core::reverse, vec![items])),
        "reverse",
    );
}

#[test]
fn testMergeConvertsNullAndFloatKeysOfATraversableWithoutPhpDeprecations() {
    let items = generator([(Value::Null, "a"), (Value::Float(1.5), "b")]);

    assert_same(
        &Value::Array(assoc([
            ("0", Value::from("z")),
            ("", Value::from("a")),
            ("1", Value::from("b")),
        ])),
        &with_key_deprecation("null", "merge", || {
            call(core::merge, vec![Value::Array(list(["z"])), items])
        }),
        "merge",
    );
}

#[test]
fn testEmptyDoesNotReadOrAdvanceAnIterator() {
    let iterator = CoreTestIterator::new(&ints([1]), false, Some(1));

    assert_same(
        &Value::Bool(false),
        &call(core::test_empty, vec![iterator.value()]).unwrap(),
        "empty",
    );
}

/// A Rust array has no internal pointer to keep.
#[test]
fn testFirstAndLastFiltersOnArrays() {
    let first = |items: PhpArray| call(core::first, vec![Value::Array(items)]).unwrap();
    let last = |items: PhpArray| call(core::last, vec![Value::Array(items)]).unwrap();

    assert_same(&Value::Bool(false), &first(PhpArray::new()), "first of []");
    assert_same(&Value::Bool(false), &last(PhpArray::new()), "last of []");

    let items = assoc([
        ("8", Value::from("first")),
        ("middle", Value::from("second")),
        ("-2", Value::from("last")),
    ]);
    assert_same(&Value::from("first"), &first(items.clone()), "first");
    assert_same(&Value::from("last"), &last(items), "last");

    let null = assoc([("a", Value::Null)]);
    assert_same(&Value::Null, &first(null.clone()), "first null");
    assert_same(&Value::Null, &last(null), "last null");
}

#[test]
#[expect(
    clippy::disallowed_types,
    reason = "the generator's body and the test share the counter, as PHP's reference does"
)]
fn testEmptySliceDoesNotStartAGenerator() {
    let reads = Arc::new(AtomicI64::new(0));
    let counter = Arc::clone(&reads);
    let items = Generator::object(iter::once_with(move || {
        let read = counter.fetch_add(1, Ordering::Relaxed) + 1;
        Ok((Value::Int(0), Value::Int(read)))
    }));

    let slice = call(core::slice, vec![items, Value::Int(0), Value::Int(0)]).unwrap();
    assert_same(&Value::Array(PhpArray::new()), &slice, "slice");
    assert_eq!(reads.load(Ordering::Relaxed), 0);
}

#[test]
fn testFirstDoesNotReadTheNextItemOfAGenerator() {
    let items = Generator::object(
        [
            Ok((Value::Int(0), Value::from("first"))),
            Err(Thrown::new("OutOfBoundsException", "No second page.", 0)),
        ]
        .into_iter(),
    );

    assert_same(
        &Value::from("first"),
        &call(core::first, vec![items]).unwrap(),
        "first",
    );
}
