//! Lazy traversal, as PHP's `foreach` and the SPL iterators that Twig
//! uses do it: one `\Iterator` call at a time, so that side effects,
//! errors and infinite iterators behave as in PHP (T043, T045, T050).
//!
//! The order of the calls on a user `\Iterator` is recorded from PHP in
//! the `lazy_iterators` findings set: `IteratorIterator` and
//! `LimitIterator` fetch the current value and key after each move,
//! `CallbackFilterIterator` skips the values its callback refuses, and
//! `foreach` asks for the key only when the loop has one.
//!
//! The iterators here borrow the [`Environment`] that calls Twig's arrow
//! functions, so they live on the Rust side of a call. The one that
//! becomes a template value, the `filter` filter's
//! `CallbackFilterIterator`, is traversed through [`foreach`]; it cannot
//! be traversed without its environment (a known difference).
//!
//! Upstream: none

use std::vec;

use php2rs_compatibility_tools::value::iteration::{Keys, PairsIterator, PhpIterator};
use php2rs_compatibility_tools::value::value::{PhpObject, Thrown};
use php2rs_compatibility_tools::value::{PhpArray, Value};

use super::{Error, ErrorKind, R, call_arrow};
use crate::environment::Environment;

/// `new \CallbackFilterIterator(new \IteratorIterator($array), $arrow)`,
/// as `CoreExtension::filter()` returns it for a `\Traversable`.
#[derive(Debug, Clone)]
pub struct CallbackFilterIterator {
    inner: Value,
    arrow: Value,
}

impl CallbackFilterIterator {
    pub const CLASS: &'static str = "CallbackFilterIterator";

    #[must_use]
    pub fn object(inner: Value, arrow: Value) -> Value {
        Value::new_object(Self { inner, arrow })
    }
}

impl PhpObject for CallbackFilterIterator {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        matches!(
            class.trim_start_matches('\\'),
            "FilterIterator" | "IteratorIterator" | "OuterIterator" | "Iterator" | "Traversable"
        )
    }

    fn methods(&self) -> Vec<String> {
        [
            "accept",
            "__construct",
            "rewind",
            "valid",
            "key",
            "current",
            "next",
            "getInnerIterator",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect()
    }

    /// Its callback is a Twig arrow function, which only its environment
    /// can call: [`foreach`] traverses it.
    fn traverse(&self) -> Option<Result<Vec<(Value, Value)>, Thrown>> {
        Some(Err(Thrown::new(
            "LogicException",
            "The iterator of the \"filter\" filter can only be traversed by the environment that renders it.",
            0,
        )))
    }
}

/// PHP's `\Iterator` methods, failing with Twig errors (an arrow
/// function's error goes through unchanged).
pub trait TwigIterator {
    fn rewind(&mut self) -> R<()>;
    fn valid(&mut self) -> R<bool>;
    fn current(&mut self) -> R<Value>;
    fn key(&mut self) -> R<Value>;
    fn next(&mut self) -> R<()>;
}

/// An object's own iterator.
struct Php<'a>(Box<dyn PhpIterator + 'a>);

impl TwigIterator for Php<'_> {
    fn rewind(&mut self) -> R<()> {
        Ok(self.0.rewind()?)
    }

    fn valid(&mut self) -> R<bool> {
        Ok(self.0.valid()?)
    }

    fn current(&mut self) -> R<Value> {
        Ok(self.0.current()?)
    }

    fn key(&mut self) -> R<Value> {
        Ok(self.0.key()?)
    }

    fn next(&mut self) -> R<()> {
        Ok(self.0.next()?)
    }
}

/// The iterator of a `\Traversable` value: the Twig iterators with the
/// environment, else the object's own ([`PhpObject::iterator`], or the
/// pairs of [`PhpObject::traverse`]); `None` for anything else.
pub fn php_iterator<'a>(
    env: &'a Environment,
    value: &Value,
) -> R<Option<Box<dyn TwigIterator + 'a>>> {
    let Value::Object(object) = value else {
        return Ok(None);
    };
    if let Some(filter) = object.downcast_ref::<CallbackFilterIterator>() {
        let Some(inner) = php_iterator(env, &filter.inner)? else {
            return Ok(None);
        };
        let inner = Box::new(IteratorIterator::new(inner));
        return Ok(Some(Box::new(CallbackFilter {
            inner: Dual::new(inner),
            arrow: filter.arrow.clone(),
            env,
        })));
    }
    if let Some(iterator) = object.iterator() {
        return Ok(Some(Box::new(Php(iterator?))));
    }
    match object.traverse() {
        Some(pairs) => Ok(Some(Box::new(Php(Box::new(PairsIterator::new(pairs?)))))),
        None => Ok(None),
    }
}

/// The current value and key of an iterator, fetched after each move as
/// the SPL iterators do: `valid()`, then `current()` and `key()`.
struct Dual<'a> {
    inner: Box<dyn TwigIterator + 'a>,
    current: Option<(Value, Value)>,
}

impl<'a> Dual<'a> {
    fn new(inner: Box<dyn TwigIterator + 'a>) -> Self {
        Self {
            inner,
            current: None,
        }
    }

    fn fetch(&mut self) -> R<()> {
        self.current = None;
        if self.inner.valid()? {
            let value = self.inner.current()?;
            let key = self.inner.key()?;
            self.current = Some((key, value));
        }
        Ok(())
    }

    fn value(&self) -> Value {
        self.current
            .as_ref()
            .map_or(Value::Null, |(_, v)| v.clone())
    }

    fn key(&self) -> Value {
        self.current
            .as_ref()
            .map_or(Value::Null, |(k, _)| k.clone())
    }
}

/// `\IteratorIterator`.
struct IteratorIterator<'a>(Dual<'a>);

impl<'a> IteratorIterator<'a> {
    fn new(inner: Box<dyn TwigIterator + 'a>) -> Self {
        Self(Dual::new(inner))
    }
}

impl TwigIterator for IteratorIterator<'_> {
    fn rewind(&mut self) -> R<()> {
        self.0.inner.rewind()?;
        self.0.fetch()
    }

    fn valid(&mut self) -> R<bool> {
        Ok(self.0.current.is_some())
    }

    fn current(&mut self) -> R<Value> {
        Ok(self.0.value())
    }

    fn key(&mut self) -> R<Value> {
        Ok(self.0.key())
    }

    fn next(&mut self) -> R<()> {
        self.0.inner.next()?;
        self.0.fetch()
    }
}

/// `\CallbackFilterIterator` with a Twig arrow function as its callback.
struct CallbackFilter<'a> {
    inner: Dual<'a>,
    arrow: Value,
    env: &'a Environment,
}

impl CallbackFilter<'_> {
    /// Moves to the first value from here that the callback accepts.
    fn accept_fetch(&mut self) -> R<()> {
        loop {
            self.inner.fetch()?;
            let Some((key, value)) = self.inner.current.clone() else {
                return Ok(());
            };
            let accepted = call_arrow(self.env, &self.arrow, &[value, key])?.is_truthy();
            if accepted {
                return Ok(());
            }
            self.inner.inner.next()?;
        }
    }
}

impl TwigIterator for CallbackFilter<'_> {
    fn rewind(&mut self) -> R<()> {
        self.inner.inner.rewind()?;
        self.accept_fetch()
    }

    fn valid(&mut self) -> R<bool> {
        Ok(self.inner.current.is_some())
    }

    fn current(&mut self) -> R<Value> {
        Ok(self.inner.value())
    }

    fn key(&mut self) -> R<Value> {
        Ok(self.inner.key())
    }

    fn next(&mut self) -> R<()> {
        self.inner.inner.next()?;
        self.accept_fetch()
    }
}

/// `new \LimitIterator($iterator, $offset, $limit)`; `None` for `-1`
/// (no limit).
struct LimitIterator<'a> {
    inner: Dual<'a>,
    offset: i64,
    limit: Option<i64>,
    position: i64,
}

impl LimitIterator<'_> {
    fn in_limit(&self, position: i64) -> bool {
        self.limit
            .is_none_or(|limit| position < self.offset.saturating_add(limit))
    }

    /// `seek($position)` on an iterator that is not seekable: the
    /// `\OutOfBoundsException` of a position outside the window, else
    /// `next()` until there.
    fn seek(&mut self, position: i64) -> R<()> {
        if position < self.offset {
            return Err(Error::exception(
                "OutOfBoundsException",
                format!(
                    "Cannot seek to {position} which is below the offset {}",
                    self.offset
                ),
            ));
        }
        if !self.in_limit(position) {
            return Err(Error::exception(
                "OutOfBoundsException",
                format!(
                    "Cannot seek to {position} which is behind offset {} plus count {}",
                    self.offset,
                    self.limit.unwrap_or(-1)
                ),
            ));
        }
        if position < self.position {
            self.rewind_inner()?;
        }
        while position > self.position && self.inner.inner.valid()? {
            self.inner.inner.next()?;
            self.position += 1;
        }
        if self.inner.inner.valid()? {
            self.inner.fetch()?;
        }
        Ok(())
    }

    fn rewind_inner(&mut self) -> R<()> {
        self.inner.current = None;
        self.inner.inner.rewind()?;
        self.position = 0;
        Ok(())
    }
}

impl TwigIterator for LimitIterator<'_> {
    fn rewind(&mut self) -> R<()> {
        self.rewind_inner()?;
        self.seek(self.offset)
    }

    fn valid(&mut self) -> R<bool> {
        Ok(self.in_limit(self.position) && self.inner.current.is_some())
    }

    fn current(&mut self) -> R<Value> {
        Ok(self.inner.value())
    }

    fn key(&mut self) -> R<Value> {
        Ok(self.inner.key())
    }

    fn next(&mut self) -> R<()> {
        self.inner.current = None;
        self.inner.inner.next()?;
        self.position += 1;
        if self.in_limit(self.position) {
            self.inner.fetch()?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Start,
    Running,
    Done,
}

enum Source<'a> {
    Pairs(vec::IntoIter<(Value, Value)>),
    Iterator(Box<dyn TwigIterator + 'a>, Step),
}

/// A running `foreach ($value as $key => $item)`: each item is one turn
/// of the loop (the key is `null` without [`Keys::With`]); an error ends
/// the loop.
pub struct Foreach<'a> {
    source: Source<'a>,
    keys: Keys,
}

impl Foreach<'_> {
    fn turn(iterator: &mut dyn TwigIterator, step: Step, keys: Keys) -> R<Option<(Value, Value)>> {
        if step == Step::Start {
            iterator.rewind()?;
        } else {
            iterator.next()?;
        }
        if !iterator.valid()? {
            return Ok(None);
        }
        let value = iterator.current()?;
        let key = match keys {
            Keys::With => iterator.key()?,
            Keys::Without => Value::Null,
        };
        Ok(Some((key, value)))
    }
}

impl Iterator for Foreach<'_> {
    type Item = R<(Value, Value)>;

    fn next(&mut self) -> Option<Self::Item> {
        match &mut self.source {
            Source::Pairs(pairs) => pairs.next().map(Ok),
            Source::Iterator(_, Step::Done) => None,
            Source::Iterator(iterator, step) => {
                match Self::turn(iterator.as_mut(), *step, self.keys) {
                    Ok(Some(pair)) => {
                        *step = Step::Running;
                        Some(Ok(pair))
                    }
                    Ok(None) => {
                        *step = Step::Done;
                        None
                    }
                    Err(error) => {
                        *step = Step::Done;
                        Some(Err(error))
                    }
                }
            }
        }
    }
}

/// `foreach ($value as $key => $item)` over an array (a copy, as PHP
/// iterates) or a `\Traversable`, one turn at a time; nothing for any
/// other value.
pub fn foreach<'a>(env: &'a Environment, value: &Value, keys: Keys) -> R<Foreach<'a>> {
    let source = match value {
        Value::Array(a) => Source::Pairs(
            a.iter()
                .map(|(k, v)| (k.to_value(), v.clone()))
                .collect::<Vec<_>>()
                .into_iter(),
        ),
        _ => match php_iterator(env, value)? {
            Some(iterator) => Source::Iterator(iterator, Step::Start),
            None => Source::Pairs(Vec::new().into_iter()),
        },
    };
    Ok(Foreach { source, keys })
}

/// Every pair of `foreach ($value as $key => $item)`.
pub fn pairs(env: &Environment, value: &Value) -> R<Vec<(Value, Value)>> {
    foreach(env, value, Keys::With)?.collect()
}

/// The pairs of `new \LimitIterator($iterator, $offset, $limit)`.
///
/// The `next()` after the last one is left out: it would fetch one more item
/// from the source. `None` for the `\OutOfBoundsException` that `slice` turns into
/// an empty array.
pub fn limit(
    env: &Environment,
    value: &Value,
    offset: i64,
    limit: Option<i64>,
    keys: Keys,
) -> R<Option<Vec<(Value, Value)>>> {
    let Some(inner) = php_iterator(env, value)? else {
        return Ok(Some(Vec::new()));
    };
    let iterator = LimitIterator {
        inner: Dual::new(inner),
        offset,
        limit,
        position: 0,
    };
    let turns = Foreach {
        source: Source::Iterator(Box::new(iterator), Step::Start),
        keys,
    };
    let count = limit.map_or(usize::MAX, |limit| usize::try_from(limit).unwrap_or(0));
    match turns.take(count).collect::<R<Vec<_>>>() {
        Ok(pairs) => Ok(Some(pairs)),
        Err(error)
            if error.kind() == ErrorKind::Exception && error.class() == "OutOfBoundsException" =>
        {
            Ok(None)
        }
        Err(error) => Err(error),
    }
}

/// The keys of an `\Iterator`, as the `keys` filter reads them:
/// `rewind()`, then `valid()`, `key()` and `next()` (never `current()`).
pub fn iterator_keys(env: &Environment, value: &Value) -> R<Vec<Value>> {
    let mut keys = Vec::new();
    let Some(mut iterator) = php_iterator(env, value)? else {
        return Ok(keys);
    };
    iterator.rewind()?;
    while iterator.valid()? {
        keys.push(iterator.key()?);
        iterator.next()?;
    }
    Ok(keys)
}

/// `0 === iterator_apply($value, static fn () => false)`: `rewind()`, then
/// `valid()`, so that a generator can still be iterated.
pub fn is_empty(env: &Environment, value: &Value) -> R<bool> {
    let Some(mut iterator) = php_iterator(env, value)? else {
        return Ok(true);
    };
    iterator.rewind()?;
    Ok(!iterator.valid()?)
}

/// `iterator_count($value)`: `rewind()`, then `valid()` and `next()`
/// (never `current()` or `key()`).
pub fn count(env: &Environment, value: &Value) -> R<i64> {
    let mut count: i64 = 0;
    let Some(mut iterator) = php_iterator(env, value)? else {
        return Ok(count);
    };
    iterator.rewind()?;
    while iterator.valid()? {
        count = count.saturating_add(1);
        iterator.next()?;
    }
    Ok(count)
}
