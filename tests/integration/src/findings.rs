//! The Rust functions of [`crate::findings_extension`].
//!
//! Upstream: none

use std::cell::Cell;
#[expect(
    clippy::disallowed_types,
    reason = "the object and its iterators share one position and log, as PHP's handle does"
)]
use std::sync::Arc;
use std::sync::{Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_compatibility_tools::value::iteration::PhpIterator;
use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::value::{PhpObject, Thrown, Value};
use twig::Error;
use twig::runtime::{Call, R, to_php_string};

thread_local! {
    static CALLS: Cell<i64> = const { Cell::new(0) };
    static RELEASED: Cell<bool> = const { Cell::new(false) };
    static EVIL_CALLS: Cell<i64> = const { Cell::new(0) };
}

/// How many times `evil` ran since [`reset_evil_calls`].
pub fn evil_calls() -> i64 {
    EVIL_CALLS.with(Cell::get)
}

/// Resets the `evil` counter.
pub fn reset_evil_calls() {
    EVIL_CALLS.with(|c| c.set(0));
}

/// The class of [`EnvironmentTestRuntime`], for the runtime loaders.
pub const ENVIRONMENT_TEST_RUNTIME: &str = "Twig\\Tests\\EnvironmentTest_Runtime";

/// `EnvironmentTest_Runtime`.
#[derive(Debug, Default)]
pub struct EnvironmentTestRuntime;

impl EnvironmentTestRuntime {
    /// `fromRuntime($name = 'bar')`.
    #[must_use]
    #[expect(
        clippy::wrong_self_convention,
        clippy::unused_self,
        reason = "upstream's instance method, called on the loaded runtime"
    )]
    pub fn from_runtime(&self, name: Option<Value>) -> Value {
        name.unwrap_or_else(|| Value::from("bar"))
    }
}

/// `[EnvironmentTest_Runtime::class, 'fromRuntime']`, on the runtime that
/// the environment's runtime loaders give.
pub fn from_runtime(call: &Call<'_>, arguments: Vec<Value>) -> R {
    let runtime = call
        .env
        .runtime_of::<EnvironmentTestRuntime>(ENVIRONMENT_TEST_RUNTIME)?;
    Ok(runtime.from_runtime(arguments.into_iter().next()))
}

/// `static function ($v) use (&$evilCalls) { ++$evilCalls; return $v; }`.
#[expect(
    clippy::unnecessary_wraps,
    reason = "a template callable: the runtime calls it through a fixed signature"
)]
pub fn evil(_call: &Call<'_>, arguments: Vec<Value>) -> R {
    EVIL_CALLS.with(|c| c.set(c.get() + 1));
    Ok(arguments.into_iter().next().unwrap_or(Value::Null))
}

/// Resets the `calls()` counter.
pub fn reset_calls() {
    CALLS.with(|c| c.set(0));
}

/// `static fn () => ++$calls`.
#[expect(
    clippy::unnecessary_wraps,
    reason = "a template callable: the runtime calls it through a fixed signature"
)]
pub fn calls(_call: &Call<'_>, _arguments: Vec<Value>) -> R {
    Ok(Value::Int(CALLS.with(|c| {
        c.set(c.get() + 1);
        c.get()
    })))
}

/// How many times `calls()` and `next_value()` ran since [`reset_calls`].
pub fn calls_count() -> i64 {
    CALLS.with(Cell::get)
}

/// `static function () use (&$calls): object { ++$calls; return (object)
/// ['first' => $calls, 'second' => $calls]; }`
/// (`ExpressionParserTest::testObjectDestructuringEvaluatesRightHandExpressionOnce`).
#[expect(
    clippy::unnecessary_wraps,
    reason = "a template callable: the runtime calls it through a fixed signature"
)]
pub fn next_value(_call: &Call<'_>, _arguments: Vec<Value>) -> R {
    let calls = CALLS.with(|c| {
        c.set(c.get() + 1);
        c.get()
    });
    let mut properties = PhpArray::new();
    properties.insert("first", Value::Int(calls));
    properties.insert("second", Value::Int(calls));
    Ok(StdClass::object(properties))
}

/// `static function (): never { throw new \DomainException('kaboom'); }`.
pub fn boom(_call: &Call<'_>, _arguments: Vec<Value>) -> R {
    Err(Error::exception("DomainException", "kaboom"))
}

/// `static function (): never { throw new RuntimeError('Runtime error.'); }`
/// (`ErrorTest::testTwigErrorIsEnrichedWithoutBeingWrapped`).
pub fn fail(_call: &Call<'_>, _arguments: Vec<Value>) -> R {
    Err(Error::runtime("Runtime error.", -1, None))
}

/// `Twig\Tests\FindingsArrayAccess`: an `ArrayAccess` over `['a', 'b',
/// 'c']` that is not `Traversable`; `FindingsCountableArrayAccess` adds
/// `Countable` (`count()` is 3).
#[derive(Debug)]
pub struct FindingsArrayAccess {
    countable: bool,
}

impl PhpObject for FindingsArrayAccess {
    fn class(&self) -> &'static str {
        if self.countable {
            "Twig\\Tests\\FindingsCountableArrayAccess"
        } else {
            "Twig\\Tests\\FindingsArrayAccess"
        }
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let is = |name: &str| class.eq_ignore_ascii_case(name);
        is("ArrayAccess")
            || (self.countable && (is("Countable") || is("Twig\\Tests\\FindingsArrayAccess")))
    }

    fn offset_get(&self, offset: &Value) -> Option<Result<Value, Thrown>> {
        Some(Ok(letter(offset).map_or(Value::Null, Value::from)))
    }

    fn offset_exists(&self, offset: &Value) -> Option<Result<bool, Thrown>> {
        Some(Ok(letter(offset).is_some()))
    }

    fn php_count(&self) -> Option<Result<i64, Thrown>> {
        self.countable.then_some(Ok(3))
    }
}

fn letter(offset: &Value) -> Option<&'static str> {
    match offset {
        Value::Int(i) => ["a", "b", "c"].get(usize::try_from(*i).ok()?).copied(),
        _ => None,
    }
}

/// `array_access()`: a new `FindingsArrayAccess`.
#[expect(clippy::unnecessary_wraps, reason = "a template function returns `R`")]
pub fn array_access(_call: &Call<'_>, _arguments: Vec<Value>) -> R {
    Ok(Value::new_object(FindingsArrayAccess { countable: false }))
}

/// `countable_array_access()`: a new `FindingsCountableArrayAccess`.
#[expect(clippy::unnecessary_wraps, reason = "a template function returns `R`")]
pub fn countable_array_access(_call: &Call<'_>, _arguments: Vec<Value>) -> R {
    Ok(Value::new_object(FindingsArrayAccess { countable: true }))
}

/// The state of a `FindingsLogIterator`, shared by the object and the
/// iterators `foreach` takes from it (PHP's object handle).
#[derive(Debug, Default)]
struct LogState {
    log: Vec<String>,
    position: i64,
}

/// `FindingsLogIterator`: an `Iterator` that logs each call as
/// `"method position"`. Finite: `a=>x`, `b=>y`, `c=>z`, `d=>w`;
/// infinite: `n=>n` from 0.
#[derive(Debug, Clone)]
pub struct FindingsLogIterator {
    #[expect(
        clippy::disallowed_types,
        reason = "the object and its iterators share one position and log, as PHP's handle does"
    )]
    state: Arc<Mutex<LogState>>,
    infinite: bool,
}

const LOG_ITEMS: [(&str, &str); 4] = [("a", "x"), ("b", "y"), ("c", "z"), ("d", "w")];

impl FindingsLogIterator {
    #[expect(
        clippy::disallowed_methods,
        reason = "a test object: a panic while the lock is held is a test failure"
    )]
    fn state(&self) -> MutexGuard<'_, LogState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Logs `method` at the current position and returns the position.
    fn call(&self, method: &str) -> i64 {
        let mut state = self.state();
        let position = state.position;
        state.log.push(format!("{method} {position}"));
        drop(state);
        position
    }

    fn item(position: i64) -> Option<(&'static str, &'static str)> {
        LOG_ITEMS.get(usize::try_from(position).ok()?).copied()
    }
}

impl PhpIterator for FindingsLogIterator {
    fn rewind(&mut self) -> Result<(), Thrown> {
        self.call("rewind");
        self.state().position = 0;
        Ok(())
    }

    fn valid(&mut self) -> Result<bool, Thrown> {
        let position = self.call("valid");
        Ok(self.infinite || Self::item(position).is_some())
    }

    fn current(&mut self) -> Result<Value, Thrown> {
        let position = self.call("current");
        Ok(if self.infinite {
            Value::Int(position)
        } else {
            Self::item(position).map_or(Value::Null, |(_, v)| Value::from(v))
        })
    }

    fn key(&mut self) -> Result<Value, Thrown> {
        let position = self.call("key");
        Ok(if self.infinite {
            Value::Int(position)
        } else {
            Self::item(position).map_or(Value::Null, |(k, _)| Value::from(k))
        })
    }

    fn next(&mut self) -> Result<(), Thrown> {
        self.call("next");
        self.state().position += 1;
        Ok(())
    }
}

impl PhpObject for FindingsLogIterator {
    fn class(&self) -> &'static str {
        "Twig\\Tests\\FindingsLogIterator"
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

fn log_iterator_of(value: &Value) -> R<&FindingsLogIterator> {
    match value {
        Value::Object(o) => o.downcast_ref::<FindingsLogIterator>(),
        _ => None,
    }
    .ok_or_else(|| Error::exception("TypeError", "a FindingsLogIterator is expected"))
}

/// `log_iterator(infinite = false)`: a new `FindingsLogIterator`.
#[expect(
    clippy::unnecessary_wraps,
    clippy::needless_pass_by_value,
    reason = "a template function: the runtime calls it through a fixed signature"
)]
pub fn log_iterator(_call: &Call<'_>, arguments: Vec<Value>) -> R {
    Ok(Value::new_object(FindingsLogIterator {
        #[expect(
            clippy::disallowed_types,
            reason = "the object and its iterators share one position and log, as PHP's handle does"
        )]
        state: Arc::default(),
        infinite: arguments.first().is_some_and(Value::is_truthy),
    }))
}

/// `log_body(it, text)`: adds `"body TEXT"` to the log, gives `''`.
#[expect(
    clippy::needless_pass_by_value,
    reason = "a template function: the runtime calls it through a fixed signature"
)]
pub fn log_body(_call: &Call<'_>, arguments: Vec<Value>) -> R {
    let iterator = log_iterator_of(arguments.first().unwrap_or(&Value::Null))?;
    let text = to_php_string(arguments.get(1).unwrap_or(&Value::Null))?;
    iterator
        .state()
        .log
        .push(format!("body {}", text.to_string_lossy()));
    Ok(Value::from(""))
}

/// `iterator_log(it)`: the log, comma-separated.
#[expect(
    clippy::needless_pass_by_value,
    reason = "a template function: the runtime calls it through a fixed signature"
)]
pub fn iterator_log(_call: &Call<'_>, arguments: Vec<Value>) -> R {
    let iterator = log_iterator_of(arguments.first().unwrap_or(&Value::Null))?;
    Ok(Value::from(iterator.state().log.join(",")))
}

/// The object of `NullCoalesceTest::testAttributeValueIsReleasedAfterUse`:
/// `getValue()` gives a new object, and [`is_released`] tells whether
/// nothing holds that object any more.
#[derive(Debug)]
struct ReleasingItem;

impl PhpObject for ReleasingItem {
    fn class(&self) -> &'static str {
        "Twig\\Tests\\FindingsReleasingItem"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec!["getValue".to_owned()]
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        name.eq_ignore_ascii_case("getValue").then(|| {
            RELEASED.set(false);
            Ok(Value::new_object(ReleasedValue))
        })
    }
}

/// The value of a [`ReleasingItem`].
#[derive(Debug)]
struct ReleasedValue;

impl Drop for ReleasedValue {
    fn drop(&mut self) {
        RELEASED.set(true);
    }
}

impl PhpObject for ReleasedValue {
    fn class(&self) -> &'static str {
        "stdClass"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// `releasing_item()`: a new [`ReleasingItem`].
#[expect(clippy::unnecessary_wraps, reason = "a template function returns `R`")]
pub fn releasing_item(_call: &Call<'_>, _arguments: Vec<Value>) -> R {
    Ok(Value::new_object(ReleasingItem))
}

/// `is_released()`: whether the last value of a [`ReleasingItem`] is gone.
#[expect(clippy::unnecessary_wraps, reason = "a template function returns `R`")]
pub fn is_released(_call: &Call<'_>, _arguments: Vec<Value>) -> R {
    Ok(Value::Bool(RELEASED.get()))
}
