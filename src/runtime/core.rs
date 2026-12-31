//! Port of the runtime methods of Twig\Extension\CoreExtension.php.
//!
//! The core filters, functions and tests, `getAttribute()`, and the helpers
//! the compiled templates call (`ensureTraversable()`, `toArray()`,
//! `inFilter()`, `compare()`, `matches()`).
//!
//! Each filter, function and test is a [`crate::runtime::Callable`]: it
//! gets the call and the arguments in PHP order, without the
//! charset, environment and context (they come from the call). PHP's own
//! functions the core extension maps to (`abs`, `json_encode`, `max`,
//! `min`, `range`, `is_iterable`) are here too.
//!
//! Dates (`date`, `date_modify`, the `date` function) use compatibility-tools' `date`.
//!
//! `convert_encoding` uses php2rs-ext-iconv. The sandbox checks of
//! `getAttribute()` and the string-coercion checks call
//! [`crate::runtime::sandbox`].
//!
//! Upstream: twig/twig src/Extension/CoreExtension.php

// The callables share one signature (`fn(&Call, Vec<Value>) -> R`), so
// they take the arguments by value even when they only read them; the
// short names follow the PHP code.
#![allow(clippy::needless_pass_by_value, clippy::many_single_char_names)]

use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::HashMap;
use std::collections::hash_map::RandomState;
use std::f64::consts::PI;
use std::fmt::Write as _;
use std::rc::Rc;
use std::sync::{Arc, Weak};
use std::{iter, ptr, str};

use php2rs_compatibility_tools::date;
use php2rs_compatibility_tools::date::object::DateTime;
use php2rs_compatibility_tools::date::{
    DateError, DateTimeImmutable, DateTimeZone, object as date_object,
};
use php2rs_compatibility_tools::regex::{Pcre, PcreError};
use php2rs_compatibility_tools::value::constants::{PHP_EOL, Registry};
use php2rs_compatibility_tools::value::date_interval::DateInterval;
use php2rs_compatibility_tools::value::iteration::Keys;
use php2rs_compatibility_tools::value::json::EncodeFailure;
use php2rs_compatibility_tools::value::object::{self, ArrayObject};
use php2rs_compatibility_tools::value::strip_tags::strip_tags;
use php2rs_compatibility_tools::value::url::QueryEncoding;
use php2rs_compatibility_tools::value::{
    Key, Number, Object, PhpArray, PhpObject, PhpString, Thrown, Value, args, compare, json,
    numeric, ops, url,
};

use super::{Call, R, iteration, string as mb};
use crate::environment::Environment;
use crate::error::{Error, ErrorKind};
use crate::markup::Markup;
use crate::sandbox;
use crate::source::Source;
use crate::template::{ARRAY_CALL, METHOD_CALL};

/// The options of the core extension: `setDateFormat()`,
/// `setNumberFormat()`, `setTimezone()`.
#[derive(Debug, Clone)]
pub struct CoreOptions {
    pub date_formats: [Vec<u8>; 2],
    /// Decimals, decimal point, thousands separator.
    pub number_format: (i64, Vec<u8>, Vec<u8>),
    pub timezone: Option<String>,
    /// The constants of the application's own classes (`Foo::BAR`), which
    /// `constant()` and `getAttribute()` read after PHP's built-in ones:
    /// Rust has no PHP class constants to look up.
    pub constants: Vec<(Vec<u8>, Value)>,
    /// The application's enums, for `enum()`, `enum_cases()` and their
    /// `Class::CASE` constants.
    pub enums: Registry,
}

impl Default for CoreOptions {
    fn default() -> Self {
        Self {
            date_formats: [b"F j, Y H:i".to_vec(), b"%d days".to_vec()],
            number_format: (0, b".".to_vec(), b",".to_vec()),
            timezone: None,
            constants: Vec::new(),
            enums: Registry::empty(),
        }
    }
}

/// `CoreExtension::ARRAY_LIKE_CLASSES`.
pub const ARRAY_LIKE_CLASSES: [&str; 11] = [
    "ArrayIterator",
    "ArrayObject",
    "CachingIterator",
    "RecursiveArrayIterator",
    "RecursiveCachingIterator",
    "SplDoublyLinkedList",
    "SplFixedArray",
    "SplObjectStorage",
    "SplQueue",
    "SplStack",
    "WeakMap",
];

const DEFAULT_TRIM_CHARS: &[u8] = b" \t\n\r\0\x0B";

/// An arrow function of a compiled template, as a `\Closure` value: the
/// environment keeps the function (`Environment::register_arrow`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Arrow(usize);

impl Arrow {
    #[must_use]
    pub const fn id(self) -> usize {
        self.0
    }

    /// The arrow as a value.
    #[must_use]
    #[expect(
        clippy::disallowed_types,
        reason = "php-value's Object is Arc<dyn PhpObject>: PHP object handles are shared"
    )]
    pub fn value(id: usize) -> Value {
        Value::Object(Arc::new(Self(id)))
    }
}

impl PhpObject for Arrow {
    fn class(&self) -> &'static str {
        "Closure"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec![
            "bind".into(),
            "bindTo".into(),
            "call".into(),
            "fromCallable".into(),
        ]
    }
}

fn runtime(message: impl Into<Vec<u8>>) -> Error {
    Error::runtime(message, -1, None)
}

fn type_error(message: impl Into<Vec<u8>>) -> Error {
    Error::exception("TypeError", message)
}

fn value_error(message: impl Into<Vec<u8>>) -> Error {
    Error::exception("ValueError", message)
}

fn arg(args: &[Value], i: usize) -> Value {
    args.get(i).cloned().unwrap_or(Value::Null)
}

fn arg_or(args: &[Value], i: usize, default: Value) -> Value {
    args.get(i).cloned().unwrap_or(default)
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn string_of(value: &Value) -> R<Vec<u8>> {
    super::bytes(value)
}

/// `$value ?? ''` cast to a string.
fn string_or_empty(value: &Value) -> R<Vec<u8>> {
    if value.is_null() {
        return Ok(Vec::new());
    }
    string_of(value)
}

fn count_i64(n: usize) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

/// The string of a template name argument (`string|TemplateWrapper|array`
/// parameters: scalars are coerced).
pub fn string_argument(value: &Value) -> R<PhpString> {
    match value {
        Value::String(s) => Ok(s.clone()),
        Value::Int(_) | Value::Float(_) | Value::Bool(_) => super::to_php_string(value),
        Value::Object(o) if o.is_stringable() => super::to_php_string(value),
        other => Err(type_error(format!(
            "Twig\\Template::load(): Argument #1 ($template) must be of type Twig\\TemplateWrapper|array|string, {} given",
            other.debug_type()
        ))),
    }
}

/// `is_iterable($value)`.
#[must_use]
pub fn is_iterable_value(value: &Value) -> bool {
    match value {
        Value::Array(_) => true,
        Value::Object(o) => o.instance_of("Traversable"),
        _ => false,
    }
}

fn is_traversable(value: &Value) -> bool {
    matches!(value, Value::Object(o) if o.instance_of("Traversable"))
}

/// Every pair of `foreach ($value as $key => $item)`.
fn traverse(env: &Environment, value: &Value) -> R<Vec<(Value, Value)>> {
    iteration::pairs(env, value)
}

fn key_of(key: &Value) -> R<Key> {
    Key::from_value(key).ok_or_else(|| {
        type_error(format!(
            "Cannot access offset of type {} on array",
            key.debug_type()
        ))
    })
}

/// `iterator_to_array($value, $preserveKeys)`.
pub(crate) fn iterator_to_array(
    env: &Environment,
    value: &Value,
    preserve_keys: bool,
) -> R<PhpArray> {
    let keys = if preserve_keys {
        Keys::With
    } else {
        Keys::Without
    };
    let mut out = PhpArray::new();
    for pair in iteration::foreach(env, value, keys)? {
        let (k, v) = pair?;
        if preserve_keys {
            out.insert(key_of(&k)?, v);
        } else {
            let _ = out.push(v);
        }
    }
    Ok(out)
}

fn values_of(array: &PhpArray) -> PhpArray {
    PhpArray::list(array.values().cloned())
}

/// `ensureTraversable()`.
#[must_use]
pub fn ensure_traversable(seq: Value) -> Value {
    if is_iterable_value(&seq) {
        return seq;
    }
    Value::Array(PhpArray::new())
}

/// `toArray($seq, $preserveKeys)`.
pub fn to_array(env: &Environment, seq: &Value, preserve_keys: bool) -> R {
    if is_traversable(seq) {
        return Ok(Value::Array(iterator_to_array(env, seq, preserve_keys)?));
    }
    match seq {
        Value::Array(a) if !preserve_keys => Ok(Value::Array(values_of(a))),
        other => Ok(other.clone()),
    }
}

/// `toArray()` of a value that must give an array.
fn array_of(env: &Environment, seq: &Value, preserve_keys: bool) -> R<PhpArray> {
    match to_array(env, seq, preserve_keys)? {
        Value::Array(a) => Ok(a),
        other => Ok(object::to_array(&other)),
    }
}

/// `CoreExtension::compare()`: PHP 8's `<=>` with the string to number
/// comparison rules of PHP 8 applied to PHP 7 too.
#[must_use]
pub fn compare(a: &Value, b: &Value) -> i64 {
    const WS: &[u8] = b" \t\n\r\x0B\x0C";
    let trim = |s: &[u8]| -> Vec<u8> {
        let start = s.iter().position(|c| !WS.contains(c)).unwrap_or(s.len());
        let end = s
            .iter()
            .rposition(|c| !WS.contains(c))
            .map_or(start, |e| e + 1);
        s[start..end.max(start)].to_vec()
    };
    let int_cmp = |x: i64, s: &[u8], swap: bool| -> i64 {
        let t = trim(s);
        let tv = Value::String(PhpString::from(t.clone()));

        if numeric::is_numeric(&t) {
            let as_int = numeric::string_to_int(&t);
            if compare::loose_equals(&Value::Int(as_int), &tv) {
                if swap {
                    as_int.cmp(&x) as i64
                } else {
                    x.cmp(&as_int) as i64
                }
            } else {
                let f = numeric::string_to_float(&t);
                #[allow(clippy::cast_precision_loss)]
                let xf = x as f64;
                let (l, r) = if swap { (f, xf) } else { (xf, f) };
                l.partial_cmp(&r).map_or(1, |o| o as i64)
            }
        } else {
            let l = Value::String(PhpString::from(x.to_string()));
            let rr = Value::String(PhpString::from(s));
            if swap {
                ops::spaceship(&rr, &l)
            } else {
                ops::spaceship(&l, &rr)
            }
        }
    };
    let float_cmp = |x: f64, s: &[u8], swap: bool| -> i64 {
        if x.is_nan() {
            return 1;
        }
        let t = trim(s);
        if !numeric::is_numeric(&t) {
            let l = Value::String(PhpString::from(numeric::float_to_string(x)));
            let rr = Value::String(PhpString::from(s));
            return if swap {
                ops::spaceship(&rr, &l)
            } else {
                ops::spaceship(&l, &rr)
            };
        }
        let f = numeric::string_to_float(&t);
        let (l, r) = if swap { (f, x) } else { (x, f) };
        l.partial_cmp(&r).map_or(1, |o| o as i64)
    };
    match (a, b) {
        (Value::Int(x), Value::String(s)) => int_cmp(*x, s.as_bytes(), false),
        (Value::String(s), Value::Int(x)) => int_cmp(*x, s.as_bytes(), true),
        (Value::Float(x), Value::String(s)) => float_cmp(*x, s.as_bytes(), false),
        (Value::String(s), Value::Float(x)) => float_cmp(*x, s.as_bytes(), true),
        _ => ops::spaceship(a, b),
    }
}

/// `inFilter($value, $compare)`.
pub fn in_filter(env: &Environment, value: &Value, compare_to: &Value) -> R<bool> {
    let unwrap = |v: &Value| -> Value {
        match v {
            Value::Object(o) => match o.downcast_ref::<Markup>() {
                Some(m) => Value::String(m.content().clone()),
                None => v.clone(),
            },
            other => other.clone(),
        }
    };
    let value = unwrap(value);
    let compare_to = unwrap(compare_to);
    if let Value::String(haystack) = &compare_to {
        return Ok(match &value {
            Value::String(_) | Value::Int(_) | Value::Float(_) => {
                let needle = string_of(&value)?;
                needle.is_empty() || contains(haystack.as_bytes(), &needle)
            }
            _ => false,
        });
    }
    if !is_iterable_value(&compare_to) {
        return Ok(false);
    }
    let object = matches!(value, Value::Object(_));
    for pair in iteration::foreach(env, &compare_to, Keys::Without)? {
        let (_, item) = pair?;
        let found = if object {
            item.identical(&value)
        } else {
            compare(&value, &item) == 0
        };
        if found {
            return Ok(true);
        }
    }
    Ok(false)
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    needle.is_empty() || haystack.windows(needle.len()).any(|w| w == needle)
}

/// `matches($regexp, $str)`.
pub fn matches(regexp: &Value, subject: &Value) -> R {
    let pattern = string_of(regexp)?;
    let subject = string_or_empty(subject)?;
    let regex = Pcre::new(&pattern).map_err(|e| {
        let (PcreError::Compile(message) | PcreError::Unsupported(message)) = e;
        runtime(format!(
            "Regexp \"{}\" passed to \"matches\" is not valid: {message}",
            text(&pattern)
        ))
    })?;
    let found = regex.is_match(&subject).map_err(|e| {
        runtime(format!(
            "Regexp \"{}\" passed to \"matches\" failed: {}.",
            text(&pattern),
            e.0
        ))
    })?;
    Ok(Value::Int(i64::from(found)))
}

/// `testEmpty($value)`.
pub fn test_empty_value(env: &Environment, value: &Value) -> R<bool> {
    if let Value::Object(o) = value {
        if let Some(count) = o.php_count() {
            return Ok(count? == 0);
        }
        if o.instance_of("Traversable") {
            return iteration::is_empty(env, value);
        }
        if o.is_stringable() {
            return Ok(string_of(value)?.is_empty());
        }
        return Ok(false);
    }
    Ok(match value {
        Value::String(s) => s.is_empty(),
        Value::Bool(b) => !b,
        Value::Null => true,
        Value::Array(a) => a.is_empty(),
        _ => false,
    })
}

fn sequence_value(env: &Environment, value: &Value) -> R<Option<PhpArray>> {
    if let Value::Object(o) = value {
        if o.class() == "ArrayObject"
            && let Some(Ok(Value::Array(a))) = o.call_method("getArrayCopy", &[])
        {
            return Ok(Some(a));
        }
        if o.instance_of("Traversable") {
            return Ok(Some(iterator_to_array(env, value, true)?));
        }
        return Ok(None);
    }
    Ok(value.as_array().cloned())
}

// ---------------------------------------------------------------------
// tests

/// The `empty` test.
pub fn test_empty(call: &Call<'_>, args: Vec<Value>) -> R {
    Ok(Value::Bool(test_empty_value(call.env, &arg(&args, 0))?))
}

/// The `iterable` test (`is_iterable`).
#[expect(
    clippy::unnecessary_wraps,
    reason = "a template callable: the runtime calls it through a fixed signature"
)]
pub fn is_iterable(_: &Call<'_>, args: Vec<Value>) -> R {
    Ok(Value::Bool(is_iterable_value(&arg(&args, 0))))
}

/// The `sequence` test.
pub fn test_sequence(call: &Call<'_>, args: Vec<Value>) -> R {
    Ok(Value::Bool(
        sequence_value(call.env, &arg(&args, 0))?.is_some_and(|a| a.is_list()),
    ))
}

/// The `mapping` test.
pub fn test_mapping(call: &Call<'_>, args: Vec<Value>) -> R {
    let mut value = arg(&args, 0);
    if let Value::Object(o) = &value {
        if let Some(a) = o.downcast_ref::<ArrayObject>() {
            value = Value::Array(a.storage());
        } else if o.instance_of("Traversable") {
            value = to_array(call.env, &value, true)?;
        }
    }
    Ok(Value::Bool(match &value {
        Value::Array(a) => !a.is_list(),
        Value::Object(_) => true,
        _ => false,
    }))
}

// ---------------------------------------------------------------------
// filters

/// The `default` filter.
pub fn default(call: &Call<'_>, args: Vec<Value>) -> R {
    let value = arg(&args, 0);
    if test_empty_value(call.env, &value)? {
        return Ok(arg_or(&args, 1, Value::String(PhpString::default())));
    }
    Ok(value)
}

/// The `abs` filter (`abs()`).
pub fn abs(_: &Call<'_>, args: Vec<Value>) -> R {
    let value = arg(&args, 0);
    let number = match &value {
        Value::Int(_) | Value::Float(_) => value.clone(),
        Value::Bool(_) | Value::Null => Value::Int(ops::to_int(&value)),
        Value::String(s) if numeric::is_numeric(s.as_bytes()) => ops::pos(&value)?,
        other => {
            return Err(type_error(format!(
                "abs(): Argument #1 ($num) must be of type int|float, {} given",
                other.debug_type()
            )));
        }
    };
    Ok(match number {
        Value::Int(i) if i == i64::MIN =>
        {
            #[allow(clippy::cast_precision_loss)]
            Value::Float(-(i as f64))
        }
        Value::Int(i) => Value::Int(i.abs()),
        Value::Float(f) => Value::Float(f.abs()),
        other => other,
    })
}

/// PHP's `round($value, $places)` (round half away from zero on the
/// shortest decimal form of the float).
pub fn php_round(value: f64, places: i64) -> f64 {
    if !value.is_finite() || value == 0.0 {
        return value;
    }
    let places = places.clamp(-308, 308);
    let repr = format!("{:e}", value.abs());
    let (mantissa, exponent) = repr.split_once('e').unwrap_or((&repr, "0"));
    let exponent: i64 = exponent.parse().unwrap_or(0);
    let digits: Vec<u8> = mantissa
        .bytes()
        .filter(u8::is_ascii_digit)
        .map(|d| d - b'0')
        .collect();
    // value = 0.d1d2d3... * 10^(exponent + 1)
    let point = exponent + 1;
    let keep = point + places;
    if keep < 0 {
        return 0.0_f64.copysign(value);
    }
    let keep = usize::try_from(keep).unwrap_or(usize::MAX);
    if keep >= digits.len() {
        return value;
    }
    let mut kept: Vec<u8> = digits[..keep].to_vec();
    let mut carry = digits[keep] >= 5;
    let mut i = kept.len();
    while carry && i > 0 {
        i -= 1;
        if kept[i] == 9 {
            kept[i] = 0;
        } else {
            kept[i] += 1;
            carry = false;
        }
    }
    let mut point = point;
    if carry {
        kept.insert(0, 1);
        point += 1;
    }
    let mut text = String::from("0.");
    if kept.is_empty() {
        text.push('0');
    }
    for d in &kept {
        text.push(char::from(b'0' + d));
    }
    let _ = write!(text, "e{point}");
    let rounded: f64 = text.parse().unwrap_or_else(|_| value.abs());
    rounded.copysign(value)
}

/// The `round` filter.
pub fn round(_: &Call<'_>, args: Vec<Value>) -> R {
    let value = ops::to_float(&arg(&args, 0));
    let precision = arg_or(&args, 1, Value::Int(0));
    let method = string_of(&arg_or(&args, 2, Value::from("common")))?;
    if method == b"common" {
        return Ok(Value::Float(php_round(value, ops::to_int(&precision))));
    }
    if method != b"ceil" && method != b"floor" {
        return Err(runtime(
            "The \"round\" filter only supports the \"common\", \"ceil\", and \"floor\" methods.",
        ));
    }
    let factor = ops::pow(&Value::Int(10), &precision)?;
    let scaled = ops::mul(&Value::Float(value), &factor)?;
    let f = ops::to_float(&scaled);
    let r = if method == b"ceil" {
        f.ceil()
    } else {
        f.floor()
    };
    ops::div(&Value::Float(r), &factor).map_err(Into::into)
}

/// PHP's `number_format()`.
#[must_use]
pub fn number_format(number: f64, decimals: i64, point: &[u8], separator: &[u8]) -> Vec<u8> {
    let decimals = decimals.max(0);
    let rounded = php_round(number, decimals);
    let places = usize::try_from(decimals).unwrap_or(0);
    let formatted = format!("{:.places$}", rounded.abs());
    let (int_part, frac_part) = formatted.split_once('.').unwrap_or((&formatted, ""));
    let mut out = Vec::new();
    let is_zero = rounded == 0.0;
    if rounded < 0.0 && !is_zero {
        out.push(b'-');
    }
    let int_bytes = int_part.as_bytes();
    for (i, d) in int_bytes.iter().enumerate() {
        if i > 0 && (int_bytes.len() - i) % 3 == 0 {
            out.extend_from_slice(separator);
        }
        out.push(*d);
    }
    if places > 0 {
        out.extend_from_slice(point);
        out.extend_from_slice(frac_part.as_bytes());
    }
    out
}

/// The `number_format` filter (`formatNumber()`).
pub fn format_number(call: &Call<'_>, args: Vec<Value>) -> R {
    let defaults = call.env.core_options().number_format.clone();
    let decimals = match arg(&args, 1) {
        Value::Null => defaults.0,
        v => ops::to_int(&v),
    };
    let point = match arg(&args, 2) {
        Value::Null => defaults.1,
        v => string_of(&v)?,
    };
    let separator = match arg(&args, 3) {
        Value::Null => defaults.2,
        v => string_of(&v)?,
    };
    let number = ops::to_float(&arg(&args, 0));
    Ok(Value::String(PhpString::from(number_format(
        number, decimals, &point, &separator,
    ))))
}

/// A date error as the exception PHP throws.
#[must_use]
pub fn date_error(e: &DateError) -> Error {
    Error::exception(e.class(), e.message().as_bytes().to_vec())
}

/// `getTimezone()`: the zone set with `setTimezone()`, else PHP's
/// default zone, which the extension keeps from its first use on (a later
/// `date_default_timezone_set()` does not reach it).
///
/// # Errors
///
/// The exception of an invalid zone name.
pub fn get_timezone(env: &Environment) -> R<DateTimeZone> {
    let name = env.core_options().timezone.clone();
    if let Some(name) = name {
        return DateTimeZone::new(&name).map_err(|e| date_error(&e));
    }
    let zone = date::date_default_timezone_get();
    env.core_options_mut().timezone = Some(zone.get_name());
    Ok(zone)
}

/// The `$timezone` argument of `convertDate()`: `None` for `false` (leave
/// the zone as it is), the extension's zone for null, a `DateTimeZone`
/// object, or `new \DateTimeZone($timezone)`.
fn timezone_argument(call: &Call<'_>, timezone: &Value) -> R<Option<DateTimeZone>> {
    match timezone {
        Value::Bool(false) => Ok(None),
        Value::Null => get_timezone(call.env).map(Some),
        other => match date_object::zone_of(other) {
            Some(zone) => Ok(Some(zone)),
            None => DateTimeZone::new(&text(&string_of(other)?))
                .map(Some)
                .map_err(|e| date_error(&e)),
        },
    }
}

/// `new \DateTime($text, $zone)`.
fn new_datetime(text: &str, zone: Option<&DateTimeZone>) -> R<DateTimeImmutable> {
    DateTimeImmutable::new(text, zone).map_err(|e| date_error(&e))
}

/// `convertDate()`, as a date and whether PHP gives a `DateTime` (a new
/// object, or for `modify()` the clone to change) or the
/// `DateTimeImmutable` itself.
#[expect(
    clippy::disallowed_types,
    reason = "php-value's Object is Arc<dyn PhpObject>: PHP object handles are shared"
)]
fn converted(call: &Call<'_>, date: &Value, timezone: &Value) -> R<Value> {
    use php2rs_compatibility_tools::date::object::DateTime;
    let zone = timezone_argument(call, timezone)?;
    if let Value::Object(o) = date {
        if let Some(immutable) = o.downcast_ref::<DateTimeImmutable>() {
            return Ok(match &zone {
                Some(zone) => Value::Object(Arc::new(immutable.set_timezone(zone))),
                None => date.clone(),
            });
        }
        if let Some(mutable) = o.downcast_ref::<DateTime>() {
            let copy = mutable.deep_clone();
            if let Some(zone) = &zone {
                copy.set_timezone(zone);
            }
            return Ok(Value::Object(Arc::new(copy)));
        }
        // A date of php-value (what the databases of Doctrine give), or of
        // a class that extends a date class.
        if let Some(other) = date_object::date_of(date) {
            let class = date.debug_type();
            let other = match &zone {
                Some(zone) => other.set_timezone(zone),
                None => other,
            };
            return Ok(if class.eq_ignore_ascii_case("DateTimeImmutable") {
                Value::Object(Arc::new(other))
            } else {
                DateTime::object(other)
            });
        }
    }
    let now = match date {
        Value::Null => true,
        Value::String(s) => s.as_bytes() == b"now",
        _ => false,
    };
    if now {
        let zone = match zone {
            Some(zone) => zone,
            None => get_timezone(call.env)?,
        };
        return Ok(DateTime::object(new_datetime("now", Some(&zone))?));
    }
    let as_string = match date {
        // whole seconds alone would lose the microseconds
        Value::Float(f) if f.is_finite() => {
            format!("@{}", text(&number_format(*f, 6, b".", b"")))
        }
        _ => text(&string_of(date)?),
    };
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let timestamp = digits(&as_string) || as_string.strip_prefix('-').is_some_and(digits);
    let parsed = if timestamp {
        new_datetime(&format!("@{as_string}"), None)?
    } else {
        new_datetime(&as_string, None)?
    };
    let parsed = match &zone {
        Some(zone) => parsed.set_timezone(zone),
        None => parsed,
    };
    Ok(DateTime::object(parsed))
}

/// The `date` function (`convertDate($date = null, $timezone = null)`).
///
/// A `DateTime` or `DateTimeImmutable` for a date, a timestamp, a date
/// text or null (now), in `$timezone` (null: the extension's zone; false:
/// the date's own).
pub fn convert_date(call: &Call<'_>, args: Vec<Value>) -> R {
    converted(call, &arg(&args, 0), &arg(&args, 1))
}

/// The `date` filter (`formatDate($date, $format = null, $timezone =
/// null)`). A `DateInterval` is formatted as it is (no zone).
pub fn format_date(call: &Call<'_>, args: Vec<Value>) -> R {
    let date = arg(&args, 0);
    let interval = match &date {
        Value::Object(o) => o.downcast_ref::<DateInterval>(),
        _ => None,
    };
    let format = match arg(&args, 1) {
        Value::Null => {
            call.env.core_options().date_formats[usize::from(interval.is_some())].clone()
        }
        v => string_of(&v)?,
    };
    let format = text(&format);
    if let Some(interval) = interval {
        return Ok(Value::String(PhpString::from(interval.format(&format))));
    }
    let converted = converted(call, &date, &arg(&args, 2))?;
    let formatted = date_object::date_of(&converted).map_or_default(|d| d.format(&format));
    Ok(Value::String(PhpString::from(formatted)))
}

/// The `date_modify` filter (`modifyDate($date, $modifier)`): the date
/// converted without a zone change, then `modify()`: a new
/// `DateTimeImmutable`, or the converted `DateTime` changed in place.
pub fn modify_date(call: &Call<'_>, args: Vec<Value>) -> R {
    let converted = converted(call, &arg(&args, 0), &Value::Bool(false))?;
    let modifier = text(&string_of(&arg(&args, 1))?);
    let Value::Object(o) = &converted else {
        return Ok(converted);
    };
    if let Some(mutable) = o.downcast_ref::<DateTime>() {
        mutable.modify(&modifier).map_err(|e| date_error(&e))?;
        return Ok(converted);
    }
    match o.call_method("modify", &[Value::String(PhpString::from(modifier))]) {
        Some(result) => {
            result.map_err(|t| Error::exception(t.class, t.message.as_bytes().to_vec()))
        }
        None => Ok(converted),
    }
}

/// The `url_encode` filter.
pub fn urlencode(_: &Call<'_>, args: Vec<Value>) -> R {
    let url = arg(&args, 0);
    if let Value::Array(a) = &url {
        let query = url::http_build_query_with(a, b"&", QueryEncoding::Rfc3986).unwrap_or_default();
        return Ok(Value::String(PhpString::from(query)));
    }
    Ok(Value::String(PhpString::from(url::rawurlencode(
        &string_or_empty(&url)?,
    ))))
}

/// The `json_encode` filter (`json_encode()`).
pub fn json_encode(_: &Call<'_>, args: Vec<Value>) -> R {
    let flags = ops::to_int(&arg_or(&args, 1, Value::Int(0)));
    let depth = usize::try_from(ops::to_int(&arg_or(&args, 2, Value::Int(512)))).unwrap_or(512);
    match json::encode(&arg(&args, 0), flags, depth) {
        Ok(encoded) => Ok(encoded
            .json
            .map_or(Value::Bool(false), |j| Value::String(PhpString::from(j)))),
        Err(EncodeFailure::Thrown(t)) => Err(t.into()),
        Err(EncodeFailure::Json { error, .. }) => Err(Error::exception(
            "JsonException",
            format!("{error}").into_bytes(),
        )),
    }
}

/// The `title` filter (`titleCase()`).
pub fn title_case(call: &Call<'_>, args: Vec<Value>) -> R {
    let s = string_or_empty(&arg(&args, 0))?;
    Ok(Value::String(PhpString::from(mb::mb_title_case(
        &s,
        &call.charset(),
    ))))
}

/// The `capitalize` filter.
pub fn capitalize(call: &Call<'_>, args: Vec<Value>) -> R {
    let s = string_or_empty(&arg(&args, 0))?;
    let charset: &[u8] = &call.charset();
    let mut out = mb::mb_strtoupper(&mb::mb_substr(&s, 0, Some(1), charset), charset);
    out.extend(mb::mb_strtolower(
        &mb::mb_substr(&s, 1, None, charset),
        charset,
    ));
    Ok(Value::String(PhpString::from(out)))
}

/// The `upper` filter.
pub fn upper(call: &Call<'_>, args: Vec<Value>) -> R {
    let s = string_or_empty(&arg(&args, 0))?;
    Ok(Value::String(PhpString::from(mb::mb_strtoupper(
        &s,
        &call.charset(),
    ))))
}

/// The `lower` filter.
pub fn lower(call: &Call<'_>, args: Vec<Value>) -> R {
    let s = string_or_empty(&arg(&args, 0))?;
    Ok(Value::String(PhpString::from(mb::mb_strtolower(
        &s,
        &call.charset(),
    ))))
}

/// `convert_encoding`: `iconv($from, $to, $string ?? '')`.
///
/// php2rs-ext-iconv converts as glibc does; PHP's `false` from `iconv()` is
/// the `TypeError` of the `string` return type. A charset php2rs-ext-iconv
/// does not convert is refused (a logic error).
pub fn convert_encoding(_: &Call<'_>, args: Vec<Value>) -> R {
    let string = string_or_empty(&arg(&args, 0))?;
    let to = string_of(&arg(&args, 1))?;
    let from = string_of(&arg(&args, 2))?;
    Ok(Value::String(PhpString::from(iconv_string(
        &string, &to, &from,
    )?)))
}

/// `CoreExtension::convertEncoding($string, $to, $from)` on a string.
pub(super) fn iconv_string(string: &[u8], to: &[u8], from: &[u8]) -> Result<Vec<u8>, Error> {
    match php_iconv::iconv(
        &String::from_utf8_lossy(from),
        &String::from_utf8_lossy(to),
        string,
    ) {
        Ok(out) => Ok(out),
        Err(php_iconv::Error::Unsupported(_)) => Err(Error::logic(format!(
            "The \"convert_encoding\" filter from \"{}\" to \"{}\" is not supported.",
            String::from_utf8_lossy(from),
            String::from_utf8_lossy(to)
        ))),
        Err(_) => Err(type_error(
            "Twig\\Extension\\CoreExtension::convertEncoding(): Return value must be of type string, false returned",
        )),
    }
}

/// The environment's charset when it is not UTF-8 (`'UTF-8' !== $charset`):
/// `reverse`, `shuffle` and `random` then convert a string to UTF-8 to
/// split it into characters, and convert the result back.
fn other_charset(call: &Call<'_>) -> Option<Vec<u8>> {
    let charset = call.charset();
    (&*charset != b"UTF-8").then(|| charset.to_vec())
}

/// The characters of `s` in UTF-8, from the charset `from` when it is set.
fn utf8_characters(s: &[u8], from: Option<&[u8]>, name: &str) -> Result<Vec<Vec<u8>>, Error> {
    match from {
        Some(charset) => mb::split_into_characters(&iconv_string(s, b"UTF-8", charset)?, name),
        None => mb::split_into_characters(s, name),
    }
}

/// A UTF-8 string in the charset `to` when it is set.
fn from_utf8(s: Vec<u8>, to: Option<&[u8]>) -> Result<Vec<u8>, Error> {
    match to {
        Some(charset) => iconv_string(&s, charset, b"UTF-8"),
        None => Ok(s),
    }
}

/// `striptags`: `strip_tags($string ?? '', $allowableTags)`; an array is a
/// list of tag names.
pub fn striptags(_: &Call<'_>, args: Vec<Value>) -> R {
    let s = string_or_empty(&arg(&args, 0))?;
    let allowed = match arg(&args, 1) {
        Value::Null => Vec::new(),
        Value::Array(tags) => tags
            .values()
            .map(|tag| Ok([b"<", string_of(tag)?.as_slice(), b">"].concat()))
            .collect::<R<Vec<_>>>()?
            .concat(),
        tags => string_of(&tags)?,
    };
    Ok(Value::String(PhpString::from(strip_tags(&s, &allowed))))
}

/// The `trim` filter.
pub fn trim(call: &Call<'_>, args: Vec<Value>) -> R {
    let value = arg(&args, 0);
    let mask_value = arg(&args, 1);
    let mask = if mask_value.is_null() {
        DEFAULT_TRIM_CHARS.to_vec()
    } else {
        string_of(&mask_value)?
    };
    let side = string_of(&arg_or(&args, 2, Value::from("both")))?;
    let s = string_or_empty(&value)?;
    let mask = charmask(&mask);
    let trimmed = match side.as_slice() {
        b"both" => trim_bytes(&s, &mask, TrimSide::Both),
        b"left" => trim_bytes(&s, &mask, TrimSide::Left),
        b"right" => trim_bytes(&s, &mask, TrimSide::Right),
        _ => {
            return Err(runtime(
                "Trimming side must be \"left\", \"right\" or \"both\".",
            ));
        }
    };
    let _ = call;
    // `DEFAULT_TRIM_CHARS === $characterMask`: null or that exact string
    let default_mask = match &mask_value {
        Value::Null => true,
        Value::String(m) => m.as_bytes() == DEFAULT_TRIM_CHARS,
        _ => false,
    };
    if let Value::Object(o) = &value
        && let Some(markup) = o.downcast_ref::<Markup>()
        && default_mask
    {
        return Ok(Value::new_object(markup.with_content(trimmed)));
    }
    Ok(Value::String(PhpString::from(trimmed)))
}

/// PHP's character mask (`a..z` ranges).
fn charmask(chars: &[u8]) -> [bool; 256] {
    let mut mask = [false; 256];
    let mut i = 0;
    while i < chars.len() {
        if i + 3 < chars.len()
            && chars.get(i + 1) == Some(&b'.')
            && chars.get(i + 2) == Some(&b'.')
            && i + 3 < chars.len()
            && chars[i + 3] >= chars[i]
        {
            for c in chars[i]..=chars[i + 3] {
                mask[usize::from(c)] = true;
            }
            i += 4;
        } else {
            mask[usize::from(chars[i])] = true;
            i += 1;
        }
    }
    mask
}

/// Which ends `trim_bytes()` trims: `trim()`, `ltrim()` or `rtrim()`.
#[derive(Clone, Copy, PartialEq, Eq)]
enum TrimSide {
    Both,
    Left,
    Right,
}

fn trim_bytes(s: &[u8], mask: &[bool; 256], side: TrimSide) -> Vec<u8> {
    let mut start = 0;
    let mut end = s.len();
    if side != TrimSide::Right {
        while start < end && mask[usize::from(s[start])] {
            start += 1;
        }
    }
    if side != TrimSide::Left {
        while end > start && mask[usize::from(s[end - 1])] {
            end -= 1;
        }
    }
    s[start..end].to_vec()
}

/// The `nl2br` filter.
pub fn nl2br(_: &Call<'_>, args: Vec<Value>) -> R {
    let s = string_or_empty(&arg(&args, 0))?;
    let mut out = Vec::with_capacity(s.len());
    let mut i = 0;
    while i < s.len() {
        match (s[i], s.get(i + 1)) {
            (b'\r', Some(b'\n')) | (b'\n', Some(b'\r')) => {
                out.extend_from_slice(b"<br />");
                out.push(s[i]);
                out.push(s[i + 1]);
                i += 2;
            }
            (b'\r' | b'\n', _) => {
                out.extend_from_slice(b"<br />");
                out.push(s[i]);
                i += 1;
            }
            (c, _) => {
                out.push(c);
                i += 1;
            }
        }
    }
    Ok(Value::String(PhpString::from(out)))
}

/// The `spaceless` filter.
pub fn spaceless(_: &Call<'_>, args: Vec<Value>) -> R {
    let s = string_or_empty(&arg(&args, 0))?;
    let mut out = Vec::with_capacity(s.len());
    let mut i = 0;
    while i < s.len() {
        if s[i] == b'>' {
            let mut j = i + 1;
            while j < s.len() && matches!(s[j], b' ' | b'\t' | b'\n' | b'\r' | b'\x0B' | b'\x0C') {
                j += 1;
            }
            if j > i + 1 && j < s.len() && s[j] == b'<' {
                out.push(b'>');
                i = j;
                continue;
            }
        }
        out.push(s[i]);
        i += 1;
    }
    let mask = charmask(DEFAULT_TRIM_CHARS);
    Ok(Value::String(PhpString::from(trim_bytes(
        &out,
        &mask,
        TrimSide::Both,
    ))))
}

/// The `join` filter.
pub fn join(call: &Call<'_>, args: Vec<Value>) -> R {
    let mut value = arg(&args, 0);
    if !is_iterable_value(&value) {
        value = Value::Array(match value {
            Value::Null => PhpArray::new(),
            other => PhpArray::list([other]),
        });
    }
    let values: Vec<Value> = array_of(call.env, &value, false)?
        .values()
        .cloned()
        .collect();
    let glue = string_of(&arg_or(&args, 1, Value::from("")))?;
    let and = arg(&args, 2);
    if values.is_empty() {
        return Ok(Value::from(""));
    }
    let parts: Vec<Vec<u8>> = values.iter().map(string_of).collect::<R<_>>()?;
    let and_bytes = if and.is_null() {
        None
    } else {
        Some(string_of(&and)?)
    };
    match and_bytes {
        Some(and) if and != glue => {
            if parts.len() == 1 {
                return Ok(Value::String(PhpString::from(parts.concat())));
            }
            let mut out = parts[..parts.len() - 1].join(glue.as_slice());
            out.extend_from_slice(&and);
            out.extend_from_slice(&parts[parts.len() - 1]);
            Ok(Value::String(PhpString::from(out)))
        }
        _ => Ok(Value::String(PhpString::from(parts.join(glue.as_slice())))),
    }
}

/// PHP's `explode($delimiter, $string, $limit)`.
fn explode(delimiter: &[u8], s: &[u8], limit: Option<i64>) -> Vec<Vec<u8>> {
    let mut parts: Vec<Vec<u8>> = Vec::new();
    let mut start = 0;
    let mut i = 0;
    while i + delimiter.len() <= s.len() {
        if &s[i..i + delimiter.len()] == delimiter {
            parts.push(s[start..i].to_vec());
            i += delimiter.len();
            start = i;
        } else {
            i += 1;
        }
    }
    parts.push(s[start..].to_vec());
    match limit {
        Some(l) if l > 0 => {
            let l = usize::try_from(l).unwrap_or(usize::MAX);
            if parts.len() > l {
                let tail = parts[l - 1..].join(delimiter);
                parts.truncate(l - 1);
                parts.push(tail);
            }
            parts
        }
        Some(l) if l < 0 => {
            let drop = usize::try_from(l.unsigned_abs()).unwrap_or(usize::MAX);
            if drop >= parts.len() {
                Vec::new()
            } else {
                parts.truncate(parts.len() - drop);
                parts
            }
        }
        Some(_) => vec![parts.join(delimiter)],
        None => parts,
    }
}

/// The `split` filter.
pub fn split(call: &Call<'_>, args: Vec<Value>) -> R {
    let value = string_or_empty(&arg(&args, 0))?;
    let delimiter = string_of(&arg(&args, 1))?;
    let limit = arg(&args, 2);
    let limit = if limit.is_null() {
        None
    } else {
        Some(ops::to_int(&limit))
    };
    let list = |parts: Vec<Vec<u8>>| {
        Value::Array(PhpArray::list(
            parts.into_iter().map(|p| Value::String(PhpString::from(p))),
        ))
    };
    if !delimiter.is_empty() {
        return Ok(list(explode(&delimiter, &value, limit)));
    }
    let limit = limit.unwrap_or(0);
    if limit <= 1 {
        return Ok(list(mb::split_into_characters(&value, "split")?));
    }
    let charset: &[u8] = &call.charset();
    let length = mb::mb_strlen(&value, charset);
    if length < limit {
        return Ok(list(vec![value]));
    }
    let mut parts = Vec::new();
    let mut i = 0;
    while i < length {
        parts.push(mb::mb_substr(&value, i, Some(limit), charset));
        i += limit;
    }
    Ok(list(parts))
}

/// The `merge` filter.
pub fn merge(call: &Call<'_>, args: Vec<Value>) -> R {
    Ok(Value::Array(merge_arrays(call.env, &args)?))
}

/// `CoreExtension::merge(...$arrays)`.
pub fn merge_arrays(env: &Environment, arrays: &[Value]) -> R<PhpArray> {
    let known = |array: &Value| match array {
        Value::Array(array) => array.len(),
        _ => 0,
    };
    let mut result = PhpArray::with_capacity(arrays.iter().map(known).sum());
    for (n, array) in arrays.iter().enumerate() {
        if !is_iterable_value(array) {
            return Err(runtime(format!(
                "The \"merge\" filter expects a sequence or a mapping, got \"{}\" for argument {}.",
                array.debug_type(),
                n + 1
            )));
        }
        let Value::Array(array) = array else {
            merge_traversable(env, &mut result, array, "merge")?;
            continue;
        };
        for (key, value) in array.iter() {
            match key {
                Key::Int(_) => {
                    let _ = result.push(value.clone());
                }
                Key::Str(_) => result.insert(key.clone(), value.clone()),
            }
        }
    }
    Ok(result)
}

/// `mergeTraversable()`: appends the items of a traversable like
/// `array_merge()` without losing the ones yielded under repeated integer
/// keys.
fn merge_traversable(
    env: &Environment,
    result: &mut PhpArray,
    traversable: &Value,
    filter: &str,
) -> R<()> {
    let mut deprecated = false;
    for pair in iteration::foreach(env, traversable, Keys::With)? {
        let (key, value) = pair?;
        if !matches!(key, Value::Int(_) | Value::String(_)) && !deprecated {
            deprecated = true;
            symfony_deprecation_contracts::trigger_deprecation(
                b"twig/twig",
                b"3.32",
                format!(
                    "Passing a traversable that yields a key of type \"{}\" to the \"{filter}\" filter is deprecated; only integer and string keys are supported in Twig 4.0.",
                    key.debug_type()
                )
                .as_bytes(),
            );
        }
        let key = match key {
            Value::Bool(_) | Value::Float(_) => Key::Int(0),
            other => key_of(&other)?,
        };
        match key {
            Key::Int(_) => {
                let _ = result.push(value);
            }
            Key::Str(_) => result.insert(key, value),
        }
    }
    Ok(())
}

/// The `replace` filter.
pub fn replace(call: &Call<'_>, args: Vec<Value>) -> R {
    let from = arg(&args, 1);
    if !is_iterable_value(&from) {
        return Err(runtime(format!(
            "The \"replace\" filter expects a sequence or a mapping, got \"{}\".",
            from.debug_type()
        )));
    }
    let s = string_or_empty(&arg(&args, 0))?;
    let pairs: Vec<(Vec<u8>, Vec<u8>)> = array_of(call.env, &from, true)?
        .iter()
        .map(|(k, v)| Ok((k.bytes().into_owned(), string_of(v)?)))
        .collect::<R<_>>()?;
    Ok(Value::String(PhpString::from(strtr(&s, &pairs))))
}

/// PHP's `strtr($string, $pairs)`: longest match first, no rescanning.
#[must_use]
pub fn strtr(s: &[u8], pairs: &[(Vec<u8>, Vec<u8>)]) -> Vec<u8> {
    let pairs: Vec<&(Vec<u8>, Vec<u8>)> = pairs.iter().filter(|(k, _)| !k.is_empty()).collect();
    if pairs.is_empty() {
        return s.to_vec();
    }
    let mut out = Vec::with_capacity(s.len());
    let mut i = 0;
    while i < s.len() {
        let best = pairs
            .iter()
            .filter(|(k, _)| s[i..].starts_with(k))
            .max_by_key(|(k, _)| k.len());
        if let Some((k, v)) = best {
            out.extend_from_slice(v);
            i += k.len();
        } else {
            out.push(s[i]);
            i += 1;
        }
    }
    out
}

/// `array_slice($array, $offset, $length, $preserveKeys)`.
fn array_slice(
    array: &PhpArray,
    offset: i64,
    length: Option<i64>,
    preserve_keys: bool,
) -> PhpArray {
    let len = count_i64(array.len());
    let mut start = if offset < 0 {
        (len + offset).max(0)
    } else {
        offset.min(len)
    };
    let end = match length {
        None => len,
        Some(l) if l < 0 => (len + l).max(0),
        Some(l) => start.saturating_add(l).min(len),
    };
    if end < start {
        start = end;
    }
    let mut out = PhpArray::new();
    for (i, (k, v)) in array.iter().enumerate() {
        let i = count_i64(i);
        if i < start || i >= end {
            continue;
        }
        match k {
            Key::Int(_) if !preserve_keys => {
                let _ = out.push(v.clone());
            }
            _ => out.insert(k.clone(), v.clone()),
        }
    }
    out
}

/// `slice($charset, $item, $start, $length, $preserveKeys)`.
pub fn slice_value(
    env: &Environment,
    charset: &[u8],
    item: &Value,
    start: i64,
    length: Option<i64>,
    preserve_keys: bool,
) -> R {
    let mut item = item.clone();
    if is_traversable(&item) {
        if start >= 0 && length.is_none_or(|l| l >= 0) {
            // `iterator_to_array(new \LimitIterator($item, $start, $length ?? -1), $preserveKeys)`,
            // `[]` for its `\OutOfBoundsException`
            let keys = if preserve_keys {
                Keys::With
            } else {
                Keys::Without
            };
            let pairs = iteration::limit(env, &item, start, length, keys)?.unwrap_or_default();
            let mut out = PhpArray::new();
            for (k, v) in pairs {
                if preserve_keys {
                    out.insert(key_of(&k)?, v);
                } else {
                    let _ = out.push(v);
                }
            }
            return Ok(Value::Array(out));
        }
        item = Value::Array(iterator_to_array(env, &item, preserve_keys)?);
    }
    if let Value::Array(a) = &item {
        return Ok(Value::Array(array_slice(a, start, length, preserve_keys)));
    }
    let s = string_of(&item)?;
    Ok(Value::String(PhpString::from(mb::mb_substr(
        &s, start, length, charset,
    ))))
}

/// The `slice` filter.
pub fn slice(call: &Call<'_>, args: Vec<Value>) -> R {
    let length = arg(&args, 2);
    slice_value(
        call.env,
        &call.charset(),
        &arg(&args, 0),
        ops::to_int(&arg(&args, 1)),
        if length.is_null() {
            None
        } else {
            Some(ops::to_int(&length))
        },
        arg(&args, 3).is_truthy(),
    )
}

fn first_of(elements: Value) -> Value {
    match elements {
        Value::String(_) => elements,
        Value::Array(a) => a.first().map_or(Value::Bool(false), |(_, v)| v.clone()),
        other => other,
    }
}

/// The `first` filter.
pub fn first(call: &Call<'_>, args: Vec<Value>) -> R {
    if let Some(Value::Array(a)) = args.first() {
        return Ok(a.values().next().cloned().unwrap_or(Value::Bool(false)));
    }
    Ok(first_of(slice_value(
        call.env,
        &call.charset(),
        &arg(&args, 0),
        0,
        Some(1),
        false,
    )?))
}

/// The `last` filter.
pub fn last(call: &Call<'_>, args: Vec<Value>) -> R {
    if let Some(Value::Array(a)) = args.first() {
        return Ok(a.last().map_or(Value::Bool(false), |(_, v)| v.clone()));
    }
    Ok(first_of(slice_value(
        call.env,
        &call.charset(),
        &arg(&args, 0),
        -1,
        Some(1),
        false,
    )?))
}

/// The `keys` filter.
pub fn keys(call: &Call<'_>, args: Vec<Value>) -> R {
    let value = arg(&args, 0);
    if is_traversable(&value) {
        return Ok(Value::Array(PhpArray::list(iteration::iterator_keys(
            call.env, &value,
        )?)));
    }
    match value {
        Value::Array(a) => Ok(Value::Array(PhpArray::list(a.keys().map(Key::to_value)))),
        _ => Ok(Value::Array(PhpArray::new())),
    }
}

/// The `invoke` filter.
pub fn invoke(call: &Call<'_>, args: Vec<Value>) -> R {
    let mut args = args.into_iter();
    let arrow = args.next().unwrap_or(Value::Null);
    // `invoke(\Closure $arrow, ...$arguments)`
    if !matches!(&arrow, Value::Object(o) if o.class() == "Closure") {
        return Err(type_error(format!(
            "Twig\\Extension\\CoreExtension::invoke(): Argument #1 ($arrow) must be of type Closure, {} given",
            arrow.debug_type()
        )));
    }
    let rest: Vec<Value> = args.collect();
    super::call_arrow(call.env, &arrow, &rest)
}

fn reverse_array(array: &PhpArray, preserve_keys: bool) -> PhpArray {
    let mut out = PhpArray::new();
    let items: Vec<(&Key, &Value)> = array.iter().collect();
    for (k, v) in items.into_iter().rev() {
        match k {
            Key::Int(_) if !preserve_keys => {
                let _ = out.push(v.clone());
            }
            _ => out.insert(k.clone(), v.clone()),
        }
    }
    out
}

/// The `reverse` filter.
pub fn reverse(call: &Call<'_>, args: Vec<Value>) -> R {
    let item = arg(&args, 0);
    let preserve_keys = arg(&args, 1).is_truthy();
    if is_traversable(&item) {
        let array = if preserve_keys {
            iterator_to_array(call.env, &item, true)?
        } else {
            let mut array = PhpArray::new();
            merge_traversable(call.env, &mut array, &item, "reverse")?;
            array
        };
        return Ok(Value::Array(reverse_array(&array, preserve_keys)));
    }
    if let Value::Array(a) = &item {
        return Ok(Value::Array(reverse_array(a, preserve_keys)));
    }
    let s = string_of(&item)?;
    let charset = other_charset(call);
    let mut chars = utf8_characters(&s, charset.as_deref(), "reverse")?;
    chars.reverse();
    Ok(Value::String(PhpString::from(from_utf8(
        chars.concat(),
        charset.as_deref(),
    )?)))
}

fn random_index(len: usize) -> usize {
    use std::hash::{BuildHasher, Hasher};
    if len == 0 {
        return 0;
    }
    let mut hasher = RandomState::new().build_hasher();
    hasher.write_usize(len);
    usize::try_from(hasher.finish() % (len as u64)).unwrap_or(0)
}

fn shuffle_vec<T>(items: &mut [T]) {
    for i in (1..items.len()).rev() {
        let j = random_index(i + 1);
        items.swap(i, j);
    }
}

/// The `shuffle` filter.
pub fn shuffle(call: &Call<'_>, args: Vec<Value>) -> R {
    let item = arg(&args, 0);
    if let Value::String(s) = &item {
        let charset = other_charset(call);
        let mut chars = utf8_characters(s.as_bytes(), charset.as_deref(), "shuffle")?;
        shuffle_vec(&mut chars);
        return Ok(Value::String(PhpString::from(from_utf8(
            chars.concat(),
            charset.as_deref(),
        )?)));
    }
    if is_iterable_value(&item) {
        let mut values: Vec<Value> = array_of(call.env, &item, false)?
            .values()
            .cloned()
            .collect();
        shuffle_vec(&mut values);
        return Ok(Value::Array(PhpArray::list(values)));
    }
    Ok(item)
}

/// The `length` filter.
pub fn length(call: &Call<'_>, args: Vec<Value>) -> R {
    let thing = arg(&args, 0);
    let charset: &[u8] = &call.charset();
    Ok(Value::Int(match &thing {
        Value::Null => 0,
        Value::Array(a) => count_i64(a.len()),
        Value::Object(o) => {
            if let Some(count) = o.php_count() {
                count?
            } else if o.instance_of("Traversable") {
                iteration::count(call.env, &thing)?
            } else if o.is_stringable() {
                mb::mb_strlen(&string_of(&thing)?, charset)
            } else {
                1
            }
        }
        scalar => mb::mb_strlen(&string_of(scalar)?, charset),
    }))
}

/// PHP's `asort()`/`uasort()` comparison result of an arrow.
fn sort_pairs(env: &Environment, array: &PhpArray, arrow: Option<&Value>) -> R<PhpArray> {
    let mut items: Vec<(Key, Value)> = array.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
    let mut error: Option<Error> = None;
    items.sort_by(|(_, a), (_, b)| {
        if error.is_some() {
            return Ordering::Equal;
        }
        match arrow {
            None => ops::compare(a, b),
            Some(arrow) => match super::call_arrow(env, arrow, &[a.clone(), b.clone()]) {
                Ok(r) => ops::to_int(&r).cmp(&0),
                Err(e) => {
                    error = Some(e);
                    Ordering::Equal
                }
            },
        }
    });
    if let Some(e) = error {
        return Err(e);
    }
    let mut out = PhpArray::new();
    for (k, v) in items {
        out.insert(k, v);
    }
    Ok(out)
}

/// The `sort` filter.
pub fn sort(call: &Call<'_>, args: Vec<Value>) -> R {
    let array = arg(&args, 0);
    let array = if is_traversable(&array) {
        iterator_to_array(call.env, &array, true)?
    } else if let Value::Array(a) = array {
        a
    } else {
        return Err(runtime(format!(
            "The \"sort\" filter expects a sequence or a mapping, got \"{}\".",
            array.debug_type()
        )));
    };
    let arrow = arg(&args, 1);
    let arrow = if arrow.is_null() {
        None
    } else {
        check_arrow(call.env, call.source(), &arrow, "sort", "filter")?;
        Some(&arrow)
    };
    Ok(Value::Array(sort_pairs(call.env, &array, arrow)?))
}

/// The `batch` filter.
pub fn batch(call: &Call<'_>, args: Vec<Value>) -> R {
    let items = arg(&args, 0);
    if !is_iterable_value(&items) {
        return Err(runtime(format!(
            "The \"batch\" filter expects a sequence or a mapping, got \"{}\".",
            items.debug_type()
        )));
    }
    let size = ops::to_float(&arg(&args, 1)).ceil();
    let fill = arg(&args, 2);
    let preserve_keys = arg_or(&args, 3, Value::Bool(true)).is_truthy();
    let size = ops::float_to_int(size);
    if size < 1 {
        return Err(value_error(
            "array_chunk(): Argument #2 ($length) must be greater than 0",
        ));
    }
    let size_usize = usize::try_from(size).unwrap_or(usize::MAX);
    let array = array_of(call.env, &items, preserve_keys)?;
    let mut result: Vec<PhpArray> = Vec::new();
    for (k, v) in array.iter() {
        if result.last().is_none_or(|c| c.len() >= size_usize) {
            result.push(PhpArray::new());
        }
        if let Some(chunk) = result.last_mut() {
            if preserve_keys {
                chunk.insert(k.clone(), v.clone());
            } else {
                let _ = chunk.push(v.clone());
            }
        }
    }
    if !fill.is_null()
        && let Some(last) = result.last_mut()
    {
        let missing = size_usize.saturating_sub(last.len());
        for _ in 0..missing {
            let _ = last.push(fill.clone());
        }
    }
    Ok(Value::Array(PhpArray::list(
        result.into_iter().map(Value::Array),
    )))
}

/// The `column` filter (`array_column()`).
pub fn column(call: &Call<'_>, args: Vec<Value>) -> R {
    let array = arg(&args, 0);
    if !is_iterable_value(&array) {
        return Err(runtime(format!(
            "The \"column\" filter expects a sequence or a mapping, got \"{}\".",
            array.debug_type()
        )));
    }
    // the keys of a traversable are not used, and can be repeated
    let array = match array {
        Value::Array(a) => a,
        other => iterator_to_array(call.env, &other, false)?,
    };
    let name = arg(&args, 1);
    let index = arg(&args, 2);
    if super::sandbox::is_sandboxed(call.env, call.source()) {
        // the policy itself: the sandbox state is the call site's
        let policy = super::sandbox::checker(call.env)?.security_policy();
        for item in array.values() {
            if let Value::Object(o) = item {
                policy.check_property_allowed(&**o, &string_of(&name)?)?;
                if !index.is_null() {
                    policy.check_property_allowed(&**o, &string_of(&index)?)?;
                }
            }
        }
    }
    let read = |row: &Value, key: &Value| -> Option<Value> {
        match row {
            Value::Array(a) => Key::from_value(key).and_then(|k| a.get(&k).cloned()),
            Value::Object(o) => {
                let k = string_of(key).ok()?;
                o.property(&k)
            }
            _ => None,
        }
    };
    let mut out = PhpArray::new();
    for row in array.values() {
        let value = if name.is_null() {
            Some(row.clone())
        } else {
            read(row, &name)
        };
        let Some(value) = value else {
            continue;
        };
        let key = if index.is_null() {
            None
        } else {
            read(row, &index)
        };
        match key.and_then(|k| Key::from_value(&k)) {
            Some(k) => out.insert(k, value),
            None => {
                let _ = out.push(value);
            }
        }
    }
    Ok(Value::Array(out))
}

/// `checkArrow()`: a callable that is not a `\Closure` is refused in a
/// sandbox, and deprecated elsewhere.
#[expect(
    clippy::disallowed_types,
    reason = "the template Source is shared by its tokens, nodes, errors and template, like the PHP object"
)]
fn check_arrow(
    env: &Environment,
    source: &Arc<Source>,
    arrow: &Value,
    thing: &str,
    kind: &str,
) -> R<()> {
    let is_closure = matches!(arrow, Value::Object(o) if o.class() == "Closure");
    if is_closure {
        return Ok(());
    }
    if super::sandbox::is_sandboxed(env, source) {
        return Err(runtime(format!(
            "The callable passed to the \"{thing}\" {kind} must be a Closure in sandbox mode."
        )));
    }
    symfony_deprecation_contracts::trigger_deprecation(
        b"twig/twig",
        b"3.15",
        format!("Passing a callable that is not a PHP \\Closure as an argument to the \"{thing}\" {kind} is deprecated.").as_bytes(),
    );
    Ok(())
}

/// The `filter` filter.
pub fn filter(call: &Call<'_>, args: Vec<Value>) -> R {
    let array = arg(&args, 0);
    let arrow = arg(&args, 1);
    if !is_iterable_value(&array) {
        return Err(runtime(format!(
            "The \"filter\" filter expects a sequence/mapping or \"Traversable\", got \"{}\".",
            array.debug_type()
        )));
    }
    check_arrow(call.env, call.source(), &arrow, "filter", "filter")?;
    let Value::Array(items) = &array else {
        // `new \CallbackFilterIterator(new \IteratorIterator($array), $arrow)`
        return Ok(iteration::CallbackFilterIterator::object(array, arrow));
    };
    let mut out = PhpArray::new();
    for (k, v) in items.iter() {
        if super::call_arrow(call.env, &arrow, &[v.clone(), k.to_value()])?.is_truthy() {
            out.insert(k.clone(), v.clone());
        }
    }
    Ok(Value::Array(out))
}

/// The `find` filter.
pub fn find_filter(call: &Call<'_>, args: Vec<Value>) -> R {
    let array = arg(&args, 0);
    let arrow = arg(&args, 1);
    if !is_iterable_value(&array) {
        return Err(runtime(format!(
            "The \"find\" filter expects a sequence or a mapping, got \"{}\".",
            array.debug_type()
        )));
    }
    check_arrow(call.env, call.source(), &arrow, "find", "filter")?;
    for pair in iteration::foreach(call.env, &array, Keys::With)? {
        let (k, v) = pair?;
        if super::call_arrow(call.env, &arrow, &[v.clone(), k])?.is_truthy() {
            return Ok(v);
        }
    }
    Ok(Value::Null)
}

/// The `map` filter.
pub fn map(call: &Call<'_>, args: Vec<Value>) -> R {
    let array = arg(&args, 0);
    let arrow = arg(&args, 1);
    if !is_iterable_value(&array) {
        return Err(runtime(format!(
            "The \"map\" filter expects a sequence or a mapping, got \"{}\".",
            array.debug_type()
        )));
    }
    check_arrow(call.env, call.source(), &arrow, "map", "filter")?;
    let mut out = PhpArray::new();
    for pair in iteration::foreach(call.env, &array, Keys::With)? {
        let (k, v) = pair?;
        let mapped = super::call_arrow(call.env, &arrow, &[v, k.clone()])?;
        out.insert(key_of(&k)?, mapped);
    }
    Ok(Value::Array(out))
}

/// The `reduce` filter.
pub fn reduce(call: &Call<'_>, args: Vec<Value>) -> R {
    let array = arg(&args, 0);
    let arrow = arg(&args, 1);
    if !is_iterable_value(&array) {
        return Err(runtime(format!(
            "The \"reduce\" filter expects a sequence or a mapping, got \"{}\".",
            array.debug_type()
        )));
    }
    check_arrow(call.env, call.source(), &arrow, "reduce", "filter")?;
    let mut accumulator = arg(&args, 2);
    for pair in iteration::foreach(call.env, &array, Keys::With)? {
        let (k, v) = pair?;
        accumulator = super::call_arrow(call.env, &arrow, &[accumulator, v, k])?;
    }
    Ok(accumulator)
}

/// The `has some` operator (`arraySome()`).
#[expect(
    clippy::disallowed_types,
    reason = "the template Source is shared by its tokens, nodes, errors and template, like the PHP object"
)]
pub fn array_some(
    env: &Environment,
    source: &Arc<Source>,
    array: &Value,
    arrow: &Value,
) -> R<bool> {
    if !is_iterable_value(array) {
        return Err(runtime(format!(
            "The \"has some\" test expects a sequence or a mapping, got \"{}\".",
            array.debug_type()
        )));
    }
    check_arrow(env, source, arrow, "has some", "operator")?;
    for pair in iteration::foreach(env, array, Keys::With)? {
        let (k, v) = pair?;
        if super::call_arrow(env, arrow, &[v, k])?.is_truthy() {
            return Ok(true);
        }
    }
    Ok(false)
}

/// The `has every` operator (`arrayEvery()`).
#[expect(
    clippy::disallowed_types,
    reason = "the template Source is shared by its tokens, nodes, errors and template, like the PHP object"
)]
pub fn array_every(
    env: &Environment,
    source: &Arc<Source>,
    array: &Value,
    arrow: &Value,
) -> R<bool> {
    if !is_iterable_value(array) {
        return Err(runtime(format!(
            "The \"has every\" test expects a sequence or a mapping, got \"{}\".",
            array.debug_type()
        )));
    }
    check_arrow(env, source, arrow, "has every", "operator")?;
    for pair in iteration::foreach(env, array, Keys::With)? {
        let (k, v) = pair?;
        if !super::call_arrow(env, arrow, &[v, k])?.is_truthy() {
            return Ok(false);
        }
    }
    Ok(true)
}

/// PHP's `sprintf()`.
#[allow(clippy::too_many_lines)]
pub fn php_sprintf(format: &[u8], values: &[Value]) -> R<Vec<u8>> {
    let mut out = Vec::new();
    let mut i = 0;
    let mut next_arg = 0usize;
    let too_few = |n: usize| {
        Error::exception(
            "ArgumentCountError",
            format!(
                "{} arguments are required, {} given",
                n + 1,
                values.len() + 1
            )
            .into_bytes(),
        )
    };
    while i < format.len() {
        if format[i] != b'%' {
            out.push(format[i]);
            i += 1;
            continue;
        }
        i += 1;
        if format.get(i) == Some(&b'%') {
            out.push(b'%');
            i += 1;
            continue;
        }
        // argnum
        let mut argnum: Option<usize> = None;
        let mut j = i;
        while j < format.len() && format[j].is_ascii_digit() {
            j += 1;
        }
        if j > i && format.get(j) == Some(&b'$') {
            let n: usize = str::from_utf8(&format[i..j])
                .ok()
                .and_then(|t| t.parse().ok())
                .unwrap_or(0);
            if n == 0 {
                return Err(value_error(
                    "Argument number specifier must be greater than zero and less than 2147483647",
                ));
            }
            argnum = Some(n - 1);
            i = j + 1;
        }
        // flags
        let mut left = false;
        let mut plus = false;
        let mut pad = b' ';
        loop {
            match format.get(i) {
                Some(b'-') => left = true,
                Some(b'+') => plus = true,
                Some(b'0') => pad = b'0',
                Some(b' ') => pad = b' ',
                Some(b'\'') => {
                    i += 1;
                    if let Some(&c) = format.get(i) {
                        pad = c;
                    }
                }
                _ => break,
            }
            i += 1;
        }
        let mut width = 0usize;
        while let Some(d) = format.get(i).filter(|d| d.is_ascii_digit()) {
            width = width * 10 + usize::from(d - b'0');
            i += 1;
        }
        let precision = if format.get(i) == Some(&b'.') {
            i += 1;
            let mut p = 0usize;
            while let Some(d) = format.get(i).filter(|d| d.is_ascii_digit()) {
                p = p * 10 + usize::from(d - b'0');
                i += 1;
            }
            Some(p)
        } else {
            None
        };
        let Some(&spec) = format.get(i) else {
            return Err(value_error("Missing format specifier at end of string"));
        };
        i += 1;
        let index = if let Some(n) = argnum {
            n
        } else {
            let n = next_arg;
            next_arg += 1;
            n
        };
        let value = values.get(index).ok_or_else(|| too_few(index + 1))?;
        let mut body: Vec<u8> = match spec {
            b's' => {
                let s = string_of(value)?;
                match precision {
                    Some(p) if p < s.len() => s[..p].to_vec(),
                    _ => s,
                }
            }
            b'd' => {
                let n = ops::to_int(value);
                let mut s = n.to_string().into_bytes();
                if plus && n >= 0 {
                    s.insert(0, b'+');
                }
                s
            }
            b'u' => {
                #[allow(clippy::cast_sign_loss)]
                let n = ops::to_int(value) as u64;
                n.to_string().into_bytes()
            }
            b'f' | b'F' => {
                let f = ops::to_float(value);
                let p = precision.unwrap_or(6);
                let mut s =
                    format!("{:.p$}", php_round(f, i64::try_from(p).unwrap_or(6))).into_bytes();
                if plus && f >= 0.0 {
                    s.insert(0, b'+');
                }
                s
            }
            b'e' | b'E' => {
                let f = ops::to_float(value);
                let p = precision.unwrap_or(6);
                let s = format!("{f:.p$e}");
                let (m, e) = s.split_once('e').unwrap_or((&s, "0"));
                let e: i64 = e.parse().unwrap_or(0);
                let mut t = format!("{m}e{}{}", if e < 0 { "-" } else { "+" }, e.abs());
                if spec == b'E' {
                    t = t.to_uppercase();
                }
                t.into_bytes()
            }
            b'g' | b'G' => {
                let f = ops::to_float(value);
                let mut s = numeric::format_g(f, precision, spec == b'G').into_bytes();
                if plus && f >= 0.0 {
                    s.insert(0, b'+');
                }
                s
            }
            b'x' => format!("{:x}", ops::to_int(value)).into_bytes(),
            b'X' => format!("{:X}", ops::to_int(value)).into_bytes(),
            b'o' => format!("{:o}", ops::to_int(value)).into_bytes(),
            b'b' => format!("{:b}", ops::to_int(value)).into_bytes(),
            b'c' => {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let c = ops::to_int(value) as u8;
                vec![c]
            }
            other => {
                return Err(value_error(format!(
                    "Unknown format specifier \"{}\"",
                    char::from(other)
                )));
            }
        };
        if body.len() < width {
            let fill = width - body.len();
            if left {
                body.extend(iter::repeat_n(if pad == b'0' { b' ' } else { pad }, fill));
            } else if pad == b'0' && matches!(body.first(), Some(b'-' | b'+')) && spec != b's' {
                let sign = body.remove(0);
                let mut padded = vec![sign];
                padded.extend(iter::repeat_n(b'0', fill));
                padded.extend(body);
                body = padded;
            } else {
                let mut padded: Vec<u8> = iter::repeat_n(pad, fill).collect();
                padded.extend(body);
                body = padded;
            }
        }
        out.extend(body);
    }
    Ok(out)
}

/// The `format` filter (`sprintf()`).
pub fn sprintf(_: &Call<'_>, args: Vec<Value>) -> R {
    let mut args = args.into_iter();
    let format = args.next().unwrap_or(Value::Null);
    let format = string_or_empty(&format)?;
    let values: Vec<Value> = args.collect();
    Ok(Value::String(PhpString::from(php_sprintf(
        &format, &values,
    )?)))
}

// ---------------------------------------------------------------------
// functions

fn max_min(args: &[Value], name: &str, want: Ordering) -> R {
    let values: Vec<Value> = if args.len() == 1 {
        match &args[0] {
            Value::Array(a) => {
                if a.is_empty() {
                    return Err(value_error(format!(
                        "{name}(): Argument #1 ($value) must contain at least one element"
                    )));
                }
                a.values().cloned().collect()
            }
            other => {
                return Err(type_error(format!(
                    "{name}(): Argument #1 ($value) must be of type array, {} given",
                    other.debug_type()
                )));
            }
        }
    } else {
        args.to_vec()
    };
    let mut best = values[0].clone();
    for v in &values[1..] {
        let better = match want {
            Ordering::Greater => ops::compare(&best, v) == Ordering::Less,
            _ => ops::compare(v, &best) == Ordering::Less,
        };
        if better {
            best = v.clone();
        }
    }
    Ok(best)
}

/// The `max` function (`max()`).
pub fn max(_: &Call<'_>, args: Vec<Value>) -> R {
    if args.is_empty() {
        return Err(Error::exception(
            "ArgumentCountError",
            "max() expects at least 1 argument, 0 given",
        ));
    }
    max_min(&args, "max", Ordering::Greater)
}

/// The `min` function (`min()`).
pub fn min(_: &Call<'_>, args: Vec<Value>) -> R {
    if args.is_empty() {
        return Err(Error::exception(
            "ArgumentCountError",
            "min() expects at least 1 argument, 0 given",
        ));
    }
    max_min(&args, "min", Ordering::Less)
}

/// PHP's `range($start, $end, $step)`.
pub fn range_values(start: &Value, end: &Value, step: &Value) -> R {
    let step_f = ops::to_float(step);
    let step_is_float = matches!(step, Value::Float(f) if f.fract() != 0.0);
    let char_range = |v: &Value| matches!(v, Value::String(s) if !s.is_empty() && !numeric::is_numeric(s.as_bytes()));
    if char_range(start) && char_range(end) && !step_is_float {
        let (Value::String(a), Value::String(b)) = (start, end) else {
            unreachable!();
        };
        let (a, b) = (a.as_bytes()[0], b.as_bytes()[0]);
        let step = ops::to_int(step).unsigned_abs();
        if step == 0 {
            return Err(value_error("range(): Argument #3 ($step) cannot be 0"));
        }
        let step = u8::try_from(step).unwrap_or(u8::MAX);
        let mut out = Vec::new();
        let mut c = a;
        if a <= b {
            loop {
                out.push(Value::String(PhpString::from(vec![c])));
                match c.checked_add(step) {
                    Some(n) if n <= b => c = n,
                    _ => break,
                }
            }
        } else {
            loop {
                out.push(Value::String(PhpString::from(vec![c])));
                match c.checked_sub(step) {
                    Some(n) if n >= b => c = n,
                    _ => break,
                }
            }
        }
        return Ok(Value::Array(PhpArray::list(out)));
    }
    let number = |v: &Value| -> Value {
        match v {
            Value::String(s) => match numeric::numeric_value(s.as_bytes()) {
                Some(Number::Int(i)) => Value::Int(i),
                Some(Number::Float(f)) => Value::Float(f),
                None => Value::Int(0),
            },
            Value::Float(f) => Value::Float(*f),
            other => Value::Int(ops::to_int(other)),
        }
    };
    let (s, e) = (number(start), number(end));
    if step_f == 0.0 {
        return Err(value_error("range(): Argument #3 ($step) cannot be 0"));
    }
    let is_float = matches!(s, Value::Float(_)) || matches!(e, Value::Float(_)) || step_is_float;
    if is_float {
        let (a, b) = (ops::to_float(&s), ops::to_float(&e));
        let step = step_f.abs();
        if (b - a).abs() < step && (b - a).abs() > 0.0 {
            return Err(value_error(
                "range(): Argument #3 ($step) must not exceed the specified range",
            ));
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let n = ((b - a).abs() / step + 1e-9).floor() as usize;
        let mut out = Vec::with_capacity(n + 1);
        for i in 0..=n {
            #[allow(clippy::cast_precision_loss)]
            let k = i as f64;
            out.push(Value::Float(if a <= b {
                a + k * step
            } else {
                a - k * step
            }));
        }
        return Ok(Value::Array(PhpArray::list(out)));
    }
    let (a, b) = (ops::to_int(&s), ops::to_int(&e));
    let step = ops::to_int(step).unsigned_abs();
    if step == 0 {
        return Err(value_error("range(): Argument #3 ($step) cannot be 0"));
    }
    if a.abs_diff(b) < step && a != b {
        return Err(value_error(
            "range(): Argument #3 ($step) must not exceed the specified range",
        ));
    }
    let mut out = Vec::new();
    let mut c = a;
    loop {
        out.push(Value::Int(c));
        let step_i = i64::try_from(step).unwrap_or(i64::MAX);
        let next = if a <= b {
            c.checked_add(step_i)
        } else {
            c.checked_sub(step_i)
        };
        match next {
            Some(n) if (a <= b && n <= b) || (a > b && n >= b) => c = n,
            _ => break,
        }
    }
    Ok(Value::Array(PhpArray::list(out)))
}

/// The `range` function and the `..` operator.
pub fn range(_: &Call<'_>, args: Vec<Value>) -> R {
    range_values(
        &arg(&args, 0),
        &arg(&args, 1),
        &arg_or(&args, 2, Value::Int(1)),
    )
}

/// The `cycle` function.
pub fn cycle(call: &Call<'_>, args: Vec<Value>) -> R {
    let values = arg(&args, 0);
    let position = ops::to_int(&arg(&args, 1));
    let non_empty = || runtime("The \"cycle\" function expects a non-empty sequence.");
    let list: PhpArray = match &values {
        Value::Array(a) => a.clone(),
        Value::Object(o) if o.instance_of("ArrayAccess") => {
            if let Some(count) = o.php_count() {
                // `$values[$position % count($values)]`: `offsetGet()`
                let count = count?;
                if count == 0 {
                    return Err(non_empty());
                }
                let offset = Value::Int(position.wrapping_rem(count));
                return Ok(o.offset_get(&offset).transpose()?.unwrap_or(Value::Null));
            }
            symfony_deprecation_contracts::trigger_deprecation(
                b"twig/twig",
                b"3.12",
                b"Passing a non-countable sequence of values to \"Twig\\Extension\\CoreExtension::cycle()\" is deprecated.",
            );
            if !is_traversable(&values) {
                // `toArray()` gives the object back, and `count()` refuses it
                return Err(Error::exception(
                    "TypeError",
                    format!(
                        "count(): Argument #1 ($value) must be of type Countable|array, {} given",
                        values.debug_type()
                    ),
                ));
            }
            let mut list = PhpArray::new();
            for (_, v) in traverse(call.env, &values)? {
                let _ = list.push(v);
            }
            list
        }
        _ => {
            return Err(runtime(
                "The \"cycle\" function expects an array or \"ArrayAccess\" as first argument.",
            ));
        }
    };
    if list.is_empty() {
        return Err(non_empty());
    }
    let index = position.wrapping_rem(count_i64(list.len()));
    Ok(list.get(&Key::Int(index)).cloned().unwrap_or(Value::Null))
}

/// The `random` function.
pub fn random(call: &Call<'_>, args: Vec<Value>) -> R {
    let values = arg(&args, 0);
    let max = arg(&args, 1);
    let rand_between = |min: i64, max: i64| -> R {
        if max < min {
            return Err(value_error(
                "mt_rand(): Argument #2 ($max) must be greater than or equal to argument #1 ($min)",
            ));
        }
        let span = u64::try_from(i128::from(max) - i128::from(min) + 1).unwrap_or(u64::MAX);
        let offset = random_index(usize::try_from(span).unwrap_or(usize::MAX));
        Ok(Value::Int(
            min.saturating_add(i64::try_from(offset).unwrap_or(0)),
        ))
    };
    match &values {
        Value::Null => {
            if max.is_null() {
                rand_between(0, i64::from(i32::MAX))
            } else {
                rand_between(0, ops::to_int(&max))
            }
        }
        Value::Int(_) | Value::Float(_) => {
            let v = ops::to_int(&values);
            if max.is_null() {
                if v < 0 {
                    rand_between(v, 0)
                } else {
                    rand_between(0, v)
                }
            } else {
                rand_between(v, ops::to_int(&max))
            }
        }
        Value::String(s) => {
            if s.is_empty() {
                return Ok(Value::from(""));
            }
            let charset = other_charset(call);
            let chars = utf8_characters(s.as_bytes(), charset.as_deref(), "random")?
                .into_iter()
                .map(|c| from_utf8(c, charset.as_deref()))
                .collect::<Result<Vec<_>, _>>()?;
            let i = random_index(chars.len());
            Ok(Value::String(PhpString::from(
                chars.get(i).cloned().unwrap_or_default(),
            )))
        }
        other if !is_iterable_value(other) => Ok(other.clone()),
        other => {
            let array = array_of(call.env, other, false)?;
            if array.is_empty() {
                return Err(runtime(
                    "The \"random\" function cannot pick from an empty sequence or mapping.",
                ));
            }
            let i = random_index(array.len());
            Ok(array.values().nth(i).cloned().unwrap_or(Value::Null))
        }
    }
}

/// The constants the `constant` function and test can read: PHP's
/// predefined constants that templates use.
#[must_use]
pub fn php_constant(env: &Environment, name: &[u8]) -> Option<Value> {
    if let Some(value) = builtin_constant(name) {
        return Some(value);
    }
    let name = name.trim_prefix(b"\\");
    let options = env.core_options();
    options
        .constants
        .iter()
        .find(|(n, _)| n.as_slice() == name)
        .map(|(_, v)| v.clone())
        .or_else(|| {
            options
                .enums
                .constant(&String::from_utf8_lossy(name))
                .cloned()
        })
}

/// [`php_constant`] for `$class::$name`. The usual answer is that there is no
/// such constant, and it makes no name.
fn class_constant(env: &Environment, class: &str, name: &[u8]) -> Option<Value> {
    let options = env.core_options();
    let is_name = |held: &[u8]| {
        held.strip_prefix(class.trim_prefix('\\').as_bytes())
            .and_then(|rest| rest.strip_prefix(b"::"))
            == Some(name)
    };
    let can_be_known = class == "ArrayObject"
        || !options.enums.is_empty()
        || options.constants.iter().any(|(held, _)| is_name(held));
    if !can_be_known {
        return None;
    }
    let constant = [class.as_bytes(), b"::", name].concat();
    php_constant(env, &constant)
}

/// `Class::CASE` for an enum case the compiler checked.
pub fn enum_constant(env: &Environment, name: &[u8]) -> R {
    php_constant(env, name).ok_or_else(|| {
        Error::exception(
            "Error",
            format!("Undefined constant {}", text(name)).into_bytes(),
        )
    })
}

/// `Class::cases()` for an enum the compiler checked.
pub fn enum_cases_of(env: &Environment, class: &[u8]) -> Value {
    let options = env.core_options();
    let cases = options.enums.cases(&text(class)).unwrap_or_default();
    Value::Array(PhpArray::list(cases.iter().cloned().map(Value::Object)))
}

/// The `enum_cases` function (`enumCases($enum)`).
pub fn enum_cases(call: &Call<'_>, args: Vec<Value>) -> R {
    let class = text(&string_of(&arg(&args, 0))?);
    if !call.env.core_options().enums.enum_exists(&class) {
        return Err(runtime(format!("Enum \"{class}\" does not exist.")));
    }
    Ok(enum_cases_of(call.env, class.as_bytes()))
}

/// The `enum` function (`enum($enum)`): the enum's first case.
pub fn enum_first(call: &Call<'_>, args: Vec<Value>) -> R {
    let class = text(&string_of(&arg(&args, 0))?);
    let options = call.env.core_options();
    let Some(cases) = options.enums.cases(&class) else {
        return Err(runtime(format!("\"{class}\" is not an enum.")));
    };
    match cases.first() {
        Some(case) => Ok(Value::Object(case.clone())),
        None => Err(runtime(format!("\"{class}\" is an empty enum."))),
    }
}

/// The PHP constants the port knows, with the values of PHP 8.4
/// (`tests/data/constants.json`; add a new name to its recorder too).
#[allow(clippy::match_same_arms)] // a table of names
fn builtin_constant(name: &[u8]) -> Option<Value> {
    Some(match name {
        b"PHP_EOL" => Value::from(PHP_EOL),
        b"PHP_INT_MAX" => Value::Int(i64::MAX),
        b"PHP_INT_MIN" => Value::Int(i64::MIN),
        b"PHP_INT_SIZE" => Value::Int(8),
        b"PHP_VERSION_ID" => Value::Int(80427),
        b"M_PI" => Value::Float(PI),
        // PHP 8.4 leaves the deprecated E_STRICT out of E_ALL.
        b"E_ALL" => Value::Int(30719),
        b"E_ERROR" => Value::Int(1),
        b"E_WARNING" => Value::Int(2),
        b"E_PARSE" => Value::Int(4),
        b"E_NOTICE" => Value::Int(8),
        b"E_CORE_ERROR" => Value::Int(16),
        b"E_CORE_WARNING" => Value::Int(32),
        b"E_COMPILE_ERROR" => Value::Int(64),
        b"E_COMPILE_WARNING" => Value::Int(128),
        b"E_USER_ERROR" => Value::Int(256),
        b"E_USER_WARNING" => Value::Int(512),
        b"E_USER_NOTICE" => Value::Int(1024),
        b"E_RECOVERABLE_ERROR" => Value::Int(4096),
        b"E_DEPRECATED" => Value::Int(8192),
        b"E_USER_DEPRECATED" => Value::Int(16384),
        b"DATE_W3C" | b"DATE_ATOM" | b"DATE_RFC3339" => Value::from("Y-m-d\\TH:i:sP"),
        b"JSON_HEX_TAG" => Value::Int(1),
        b"JSON_HEX_AMP" => Value::Int(2),
        b"JSON_HEX_APOS" => Value::Int(4),
        b"JSON_HEX_QUOT" => Value::Int(8),
        b"JSON_FORCE_OBJECT" => Value::Int(16),
        b"JSON_NUMERIC_CHECK" => Value::Int(32),
        b"JSON_UNESCAPED_SLASHES" => Value::Int(64),
        b"JSON_PRETTY_PRINT" => Value::Int(128),
        b"JSON_UNESCAPED_UNICODE" => Value::Int(256),
        b"JSON_PARTIAL_OUTPUT_ON_ERROR" => Value::Int(512),
        b"JSON_PRESERVE_ZERO_FRACTION" => Value::Int(1024),
        b"JSON_UNESCAPED_LINE_TERMINATORS" => Value::Int(2048),
        b"JSON_OBJECT_AS_ARRAY" => Value::Int(1),
        b"JSON_BIGINT_AS_STRING" => Value::Int(2),
        b"JSON_INVALID_UTF8_IGNORE" => Value::Int(1_048_576),
        b"JSON_INVALID_UTF8_SUBSTITUTE" => Value::Int(2_097_152),
        b"JSON_THROW_ON_ERROR" => Value::Int(4_194_304),
        b"ENT_COMPAT" => Value::Int(2),
        b"ENT_QUOTES" => Value::Int(3),
        b"ENT_NOQUOTES" => Value::Int(0),
        b"ENT_IGNORE" => Value::Int(4),
        b"ENT_SUBSTITUTE" => Value::Int(8),
        b"ENT_DISALLOWED" => Value::Int(128),
        b"ENT_HTML401" => Value::Int(0),
        b"ENT_XML1" => Value::Int(16),
        b"ENT_XHTML" => Value::Int(32),
        b"ENT_HTML5" => Value::Int(48),
        b"ArrayObject::STD_PROP_LIST" => Value::Int(1),
        b"ArrayObject::ARRAY_AS_PROPS" => Value::Int(2),
        _ => return None,
    })
}

/// `constant($constant, $object, $checkDefined)`.
pub fn constant_value(
    env: &Environment,
    constant: &Value,
    object: &Value,
    check_defined: bool,
) -> R {
    let mut name = string_of(constant)?;
    if let Value::Object(o) = object {
        if name == b"class" {
            return Ok(if check_defined {
                Value::Bool(true)
            } else {
                Value::from(o.class())
            });
        }
        let mut full = o.class().as_bytes().to_vec();
        full.extend_from_slice(b"::");
        full.extend_from_slice(&name);
        name = full;
    }
    match php_constant(env, &name) {
        Some(v) => Ok(if check_defined { Value::Bool(true) } else { v }),
        None if check_defined => Ok(Value::Bool(false)),
        None => {
            if name.len() >= 7 && name[name.len() - 7..].eq_ignore_ascii_case(b"::class") {
                return Err(runtime(format!(
                    "You cannot use the Twig function \"constant\" to access \"{}\". You could provide an object and call constant(\"class\", $object) or use the class name directly as a string.",
                    text(&name)
                )));
            }
            Err(runtime(format!(
                "Constant \"{}\" is undefined.",
                text(&name)
            )))
        }
    }
}

/// The `constant` function.
pub fn constant(call: &Call<'_>, args: Vec<Value>) -> R {
    constant_value(
        call.env,
        &arg(&args, 0),
        &arg(&args, 1),
        arg(&args, 2).is_truthy(),
    )
}

/// `include($env, $context, $template, $variables, $withContext,
/// $ignoreMissing)`.
#[expect(
    clippy::fn_params_excessive_bools,
    reason = "mirrors the PHP method's bool parameters"
)]
pub fn include_template(
    env: &Environment,
    context: &PhpArray,
    template: &Value,
    variables: &Value,
    with_context: bool,
    ignore_missing: bool,
) -> R {
    let mut variables = match variables {
        Value::Array(a) => a.clone(),
        other => {
            return Err(type_error(format!(
                "Twig\\Extension\\CoreExtension::include(): Argument #4 ($variables) must be of type array, {} given",
                other.debug_type()
            )));
        }
    };
    if with_context {
        variables = merge_arrays(
            env,
            &[Value::Array(context.clone()), Value::Array(variables)],
        )?;
    }
    let names = match template {
        Value::Array(a) => a.clone(),
        other => PhpArray::list([other.clone()]),
    };
    let loaded = match env.resolve_template(&names) {
        Ok(t) => t,
        Err(e) if e.kind() == ErrorKind::Loader && ignore_missing => return Ok(Value::from("")),
        Err(e) => return Err(e),
    };
    let rendered = loaded.render(env, variables)?;
    if rendered.is_empty() {
        return Ok(Value::from(""));
    }
    Ok(Markup::value(rendered, env.charset_string()))
}

/// The `include` function.
pub fn include(call: &Call<'_>, args: Vec<Value>) -> R {
    if args.len() >= 5 {
        let message: &[u8] = if args[4].is_truthy() {
            b"The \"sandboxed\" argument of the \"include\" function is deprecated, use the \"render_sandboxed\" function to render untrusted templates instead."
        } else {
            b"The \"sandboxed\" argument of the \"include\" function is deprecated, remove the argument as \"false\" has no effect."
        };
        symfony_deprecation_contracts::trigger_deprecation(b"twig/twig", b"3.29", message);
    }
    // a sandboxed section, for the included template
    let sandbox = match call.env.sandbox() {
        Some(s) if arg(&args, 4).is_truthy() => Some(s.checker()),
        _ => None,
    };
    if let Some(sandbox) = sandbox {
        sandbox.enter_sandbox();
    }
    let result = include_template(
        call.env,
        call.context,
        &arg(&args, 0),
        &arg_or(&args, 1, Value::Array(PhpArray::new())),
        arg_or(&args, 2, Value::Bool(true)).is_truthy(),
        arg(&args, 3).is_truthy(),
    );
    if let Some(sandbox) = sandbox {
        sandbox.leave_sandbox();
    }
    result
}

/// The `include_only` function.
pub fn include_only(call: &Call<'_>, args: Vec<Value>) -> R {
    include_template(
        call.env,
        &PhpArray::new(),
        &arg(&args, 0),
        &arg_or(&args, 1, Value::Array(PhpArray::new())),
        false,
        arg(&args, 2).is_truthy(),
    )
}

/// The `source` function.
pub fn source(call: &Call<'_>, args: Vec<Value>) -> R {
    let name = string_of(&arg(&args, 0))?;
    let ignore_missing = arg(&args, 1).is_truthy();
    let loader = call.env.loader();
    let result = match loader {
        Some(l) => l.source_context(&name),
        None => Err(Error::loader(
            format!("Template \"{}\" is not defined.", text(&name)),
            -1,
            None,
        )),
    };
    match result {
        Ok(source) => Ok(Value::String(PhpString::from(source.code()))),
        Err(e) if e.kind() == ErrorKind::Loader && ignore_missing => Ok(Value::from("")),
        Err(e) => Err(e),
    }
}

/// The `escape` filter (`EscaperRuntime::escape()`).
pub fn escape(call: &Call<'_>, args: Vec<Value>) -> R {
    let mut args = args.into_iter();
    let value = args.next().unwrap_or(Value::Null);
    let strategy = match args.next() {
        Some(strategy) => super::to_php_string(&strategy)?,
        None => PhpString::from("html"),
    };
    let charset = match args.next() {
        None | Some(Value::Null) => None,
        Some(charset) => Some(super::to_php_string(&charset)?),
    };
    let autoescape = args.next().is_some_and(|autoescape| autoescape.is_truthy());
    call.env
        .escaper()
        .escape(&value, &strategy, charset.as_deref(), autoescape)
}

// ---------------------------------------------------------------------
// getAttribute

/// The public methods of an object, as `getAttribute()` finds a method by
/// the item of a template.
///
/// PHP builds a table of every name a method answers to, and keeps it by
/// class name. Objects of one class name can have different methods here (a
/// converted application gives an entity the getters that a page needs), so
/// there is no table: [`ClassMethods::find`] compares the names in place.
pub(crate) struct ClassMethods {
    methods: Vec<String>,
    /// What [`ClassMethods::find`] gave before, by name: the position of the
    /// method.
    found: RefCell<Vec<(Box<str>, Option<usize>)>>,
}

impl ClassMethods {
    /// `get_class_methods($object)`.
    fn of(object: &dyn PhpObject) -> Self {
        let mut methods = object.methods();
        if object.class() == "Closure" {
            methods.push("__invoke".to_owned());
        }
        Self {
            methods,
            found: RefCell::default(),
        }
    }

    /// `$cache[$class][$name]`: the method with this name (as written, or in
    /// lower case); else the first one in the sorted order whose name after
    /// `get`, `is` or `has` it is.
    fn find(&self, name: &str) -> Option<&str> {
        let mut found = self.found.borrow_mut();
        let known = found.iter().find(|(known, _)| **known == *name);
        let position = if let Some((_, position)) = known {
            *position
        } else {
            let method = self.search(name);
            let position = method.and_then(|m| self.methods.iter().position(|held| held == m));
            if found.len() < KNOWN_NAMES {
                found.push((name.into(), position));
            }
            position
        };
        position.map(|position| self.methods[position].as_str())
    }

    fn search(&self, name: &str) -> Option<&str> {
        let name = name.as_bytes();
        let methods = || self.methods.iter().map(String::as_str);
        // a later method replaces an earlier one under its own name
        methods()
            .filter(|method| method.as_bytes() == name || is_lower_case_of(name, method.as_bytes()))
            .max()
            .or_else(|| {
                methods()
                    .filter(|method| self.answers_as(method, name))
                    .min()
            })
    }

    /// Whether `name` is what follows `get`, `is` or `has` in the method's
    /// name, with a lower case first letter or all in lower case. A `has`
    /// method leaves its short name to the `is` method.
    fn answers_as(&self, method: &str, name: &[u8]) -> bool {
        let method = method.as_bytes();
        let starts_with = |prefix: &[u8]| {
            method
                .get(..prefix.len())
                .is_some_and(|start| start.eq_ignore_ascii_case(prefix))
        };
        let is_has = starts_with(b"has");
        let prefix = if starts_with(b"get") || is_has {
            3
        } else if starts_with(b"is") {
            2
        } else {
            return false;
        };
        let short = &method[prefix..];
        let (Some((first, rest)), Some((name_first, name_rest))) =
            (short.split_first(), name.split_first())
        else {
            return false;
        };
        if *name_first != first.to_ascii_lowercase()
            || !(name_rest == rest || is_lower_case_of(name_rest, rest))
        {
            return false;
        }
        !is_has
            || !self.methods.iter().any(|other| {
                let other = other.as_bytes();
                other.len() == short.len() + 2
                    && other[..2].eq_ignore_ascii_case(b"is")
                    && other[2..].eq_ignore_ascii_case(short)
            })
    }
}

/// How many names [`ClassMethods`] keeps the method of.
const KNOWN_NAMES: usize = 32;

/// How many objects [`KnownMethods`] keeps the methods of.
const KNOWN_OBJECTS: usize = 8;

/// The methods of the objects that templates read last, the newest one at
/// the end: a template reads the same object many times (`app`, the
/// variable of a loop), and [`PhpObject::methods`] makes a new list for
/// each call.
#[derive(Default)]
pub(crate) struct KnownMethods {
    objects: RefCell<Vec<KnownObject>>,
    /// The methods of the classes whose objects all have the same ones
    /// ([`PhpObject::methods_are_of_class`]).
    classes: RefCell<HashMap<String, Rc<ClassMethods>>>,
}

/// An object with its methods. The weak handle lets the object go, but
/// keeps its address from another object.
type KnownObject = (Weak<dyn PhpObject>, Rc<ClassMethods>);

impl KnownMethods {
    #[expect(
        clippy::disallowed_types,
        reason = "php-value's Object is Arc<dyn PhpObject>: PHP object handles are shared"
    )]
    fn of(&self, object: &Object) -> Rc<ClassMethods> {
        if object.methods_are_of_class() {
            if let Some(methods) = self.classes.borrow().get(object.class()) {
                return Rc::clone(methods);
            }
            let methods = Rc::new(ClassMethods::of(&**object));
            self.classes
                .borrow_mut()
                .insert(object.class().to_owned(), Rc::clone(&methods));
            return methods;
        }
        let known = |(held, _): &KnownObject| ptr::addr_eq(held.as_ptr(), Arc::as_ptr(object));
        {
            let mut objects = self.objects.borrow_mut();
            if let Some(position) = objects.iter().rposition(known) {
                objects[position..].rotate_left(1);
                if let Some((_, methods)) = objects.last() {
                    return Rc::clone(methods);
                }
            }
        }
        let methods = Rc::new(ClassMethods::of(&**object));
        let mut objects = self.objects.borrow_mut();
        if objects.len() == KNOWN_OBJECTS {
            objects.remove(0);
        }
        objects.push((Arc::downgrade(object), Rc::clone(&methods)));
        methods
    }
}

/// `$name === strtolower($method)`.
fn is_lower_case_of(name: &[u8], method: &[u8]) -> bool {
    name.len() == method.len()
        && name
            .iter()
            .zip(method)
            .all(|(lower, byte)| *lower == byte.to_ascii_lowercase())
}

/// `getAttribute($env, $source, $object, $item, $arguments, $type,
/// $isDefinedTest, $ignoreStrictCheck, $sandboxed, $lineno)`. With
/// `$sandboxed`, the sandbox's property and method policy is checked.
#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
#[expect(
    clippy::disallowed_types,
    reason = "the template Source is shared by its tokens, nodes, errors and template, like the PHP object"
)]
#[expect(
    clippy::fn_params_excessive_bools,
    reason = "mirrors the PHP method's bool parameters"
)]
pub fn get_attribute(
    env: &Environment,
    source: &Arc<Source>,
    object: &Value,
    item: &Value,
    arguments: &PhpArray,
    kind: &str,
    is_defined_test: bool,
    ignore_strict_check: bool,
    sandboxed: bool,
    lineno: i64,
) -> R {
    let error = |message: String| Error::runtime(message, lineno, Some(Arc::clone(source)));
    let lenient = ignore_strict_check || !env.is_strict_variables();
    let checker = if sandboxed {
        Some(super::sandbox::checker(env)?)
    } else {
        None
    };
    if let (Some(checker), Value::Object(i)) = (checker, item)
        && sandbox::instance_of(&**i, "Stringable")
    {
        checker.ensure_to_string_allowed(env, item.clone(), lineno, Some(source))?;
    }
    // a SecurityNotAllowedPropertyError, kept while the methods are tried
    let mut property_error: Option<Error> = None;

    let mut array_item = match item {
        Value::Bool(_) | Value::Float(_) => Value::Int(ops::to_int(item)),
        other => other.clone(),
    };
    if kind != METHOD_CALL {
        if let (Value::Object(i), Value::Object(o)) = (&array_item, object)
            && i.is_stringable()
            && (o.instance_of("ArrayObject")
                || o.instance_of("ArrayIterator")
                || matches!(o.class(), "ArrayObject" | "ArrayIterator"))
        {
            array_item = Value::String(super::to_php_string(&array_item)?);
        }
        if let (Some(checker), Value::Object(o)) = (checker, object)
            && sandbox::instance_of(&**o, "ArrayAccess")
            && !ARRAY_LIKE_CLASSES.contains(&o.class())
            && let Err(e) =
                checker.check_property_value_allowed(&**o, &array_item, lineno, Some(source))
        {
            if e.kind() != ErrorKind::SecurityNotAllowedProperty {
                return Err(e);
            }
            property_error = Some(e);
        }
    }
    if kind != METHOD_CALL && property_error.is_none() {
        if let Value::Array(a) = object {
            array_item = Value::String(super::to_php_string(&array_item)?);
            let key = Key::from_value(&array_item).unwrap_or(Key::Int(0));
            if let Some(value) = a.get(&key) {
                return Ok(if is_defined_test {
                    Value::Bool(true)
                } else {
                    value.clone()
                });
            }
        }
        let exists = match object {
            Value::Object(o) => match o.offset_exists(&array_item) {
                Some(r) => r?,
                None => false,
            },
            _ => false,
        };
        if exists {
            if is_defined_test {
                return Ok(Value::Bool(true));
            }
            return match object {
                Value::Object(o) => match o.offset_get(&array_item) {
                    Some(r) => Ok(r?),
                    None => Ok(Value::Null),
                },
                _ => Ok(Value::Null),
            };
        }
        let is_object = matches!(object, Value::Object(_));
        if kind == ARRAY_CALL || !is_object {
            if is_defined_test {
                return Ok(Value::Bool(false));
            }
            if lenient {
                return Ok(Value::Null);
            }
            let item_text = |v: &Value| -> R<String> { Ok(text(&string_of(v)?)) };
            let message = match object {
                Value::Object(o) if o.instance_of("ArrayAccess") => {
                    if matches!(array_item, Value::Object(_) | Value::Array(_)) {
                        format!(
                            "Key of type \"{}\" does not exist in ArrayAccess-able object of class \"{}\".",
                            array_item.debug_type(),
                            object.debug_type()
                        )
                    } else {
                        format!(
                            "Key \"{}\" does not exist in ArrayAccess-able object of class \"{}\".",
                            item_text(&array_item)?,
                            object.debug_type()
                        )
                    }
                }
                Value::Object(_) => format!(
                    "Impossible to access a key \"{}\" on an object of class \"{}\" that does not implement ArrayAccess interface.",
                    item_text(item)?,
                    object.debug_type()
                ),
                Value::Array(a) => {
                    if a.is_empty() {
                        format!(
                            "Key \"{}\" does not exist as the sequence/mapping is empty.",
                            item_text(&array_item)?
                        )
                    } else {
                        let keys: Vec<String> = a.keys().map(|k| text(&k.bytes())).collect();
                        format!(
                            "Key \"{}\" for sequence/mapping with keys \"{}\" does not exist.",
                            item_text(&array_item)?,
                            keys.join(", ")
                        )
                    }
                }
                Value::Null if kind == ARRAY_CALL => format!(
                    "Impossible to access a key (\"{}\") on a null variable.",
                    item_text(item)?
                ),
                other if kind == ARRAY_CALL => format!(
                    "Impossible to access a key (\"{}\") on a {} variable (\"{}\").",
                    item_text(item)?,
                    other.debug_type(),
                    item_text(other)?
                ),
                Value::Null => format!(
                    "Impossible to access an attribute (\"{}\") on a null variable.",
                    item_text(item)?
                ),
                other => format!(
                    "Impossible to access an attribute (\"{}\") on a {} variable (\"{}\").",
                    item_text(item)?,
                    other.debug_type(),
                    item_text(other)?
                ),
            };
            return Err(error(message));
        }
    }

    let item = super::to_php_string(item)?;
    let item_str = item.to_string_lossy();

    let Value::Object(o) = object else {
        if is_defined_test {
            return Ok(Value::Bool(false));
        }
        if lenient {
            return Ok(Value::Null);
        }
        let message = match object {
            Value::Null => {
                format!("Impossible to invoke a method (\"{item_str}\") on a null variable.")
            }
            Value::Array(_) => {
                format!("Impossible to invoke a method (\"{item_str}\") on a sequence/mapping.")
            }
            other => format!(
                "Impossible to invoke a method (\"{item_str}\") on a {} variable (\"{}\").",
                other.debug_type(),
                text(&string_of(other)?)
            ),
        };
        return Err(error(message));
    };

    if kind != METHOD_CALL
        && property_error.is_none()
        && let Some(checker) = checker
        && let Err(e) = checker.check_property_allowed(&**o, &item, lineno, Some(source))
    {
        if e.kind() != ErrorKind::SecurityNotAllowedProperty {
            return Err(e);
        }
        property_error = Some(e);
    }
    if kind != METHOD_CALL && property_error.is_none() {
        if let Some(value) = o.try_property(&item)? {
            if is_defined_test {
                return Ok(Value::Bool(true));
            }
            return Ok(value);
        }
        // A property that only `property()` gives is not public: a method
        // answers for it.
        if o.has_property(&item) && o.property(&item).is_none() {
            if is_defined_test {
                return Ok(Value::Bool(true));
            }
            return Ok(Value::Null);
        }
        if let Some(value) = class_constant(env, o.class(), &item) {
            if is_defined_test {
                return Ok(Value::Bool(true));
            }
            return Ok(value);
        }
    }

    let methods = env.known_methods().of(o);
    let found = methods
        .find(&item_str)
        .or_else(|| methods.find(&item_str.to_ascii_lowercase()));
    let (method, is_call) = if let Some(method) = found {
        (method, false)
    } else if methods.find("__call").is_some() {
        (&*item_str, true)
    } else {
        if is_defined_test {
            return Ok(Value::Bool(false));
        }
        if let Some(e) = property_error {
            return Err(e);
        }
        if lenient {
            return Ok(Value::Null);
        }
        return Err(error(format!(
            "Neither the property \"{item_str}\" nor one of the methods \"{item_str}()\", \"get{item_str}()\", \"is{item_str}()\", \"has{item_str}()\" or \"__call()\" exist and have public access in class \"{}\".",
            o.class()
        )));
    };
    if let Some(checker) = checker
        && let Err(e) = checker.check_method_allowed(&**o, method.as_bytes(), lineno, Some(source))
    {
        if e.kind() != ErrorKind::SecurityNotAllowedMethod {
            return Err(e);
        }
        if is_defined_test {
            return Ok(Value::Bool(false));
        }
        return Err(property_error.unwrap_or(e));
    }
    if is_defined_test {
        return Ok(Value::Bool(true));
    }
    // `$object->$method(...$arguments)`: named arguments bind by the
    // method's parameters when the object gives them
    let named = arguments.keys().any(|key| matches!(key, Key::Str(_)));
    let arguments: Vec<Value> = match named.then(|| o.method_parameters(method)).flatten() {
        Some(parameters) => {
            args::bind(&format!("{}::{method}", o.class()), &parameters, arguments)?
        }
        None => arguments.values().cloned().collect(),
    };
    // `$closure->__invoke(...)` calls the closure (see `ClassMethods::of()`)
    if o.class() == "Closure" && method.eq_ignore_ascii_case("__invoke") {
        return super::call_arrow(env, object, &arguments);
    }
    if arguments
        .iter()
        .any(|a| matches!(a, Value::Object(o) if o.class() == "Closure"))
        && let Some(result) = env
            .extension_set()
            .extensions()
            .iter()
            .find_map(|e| e.call_method(env, object, method, &arguments))
    {
        return result;
    }
    match o.call_method(method, &arguments) {
        Some(Ok(value)) => Ok(value),
        Some(Err(thrown)) => {
            if is_call && lenient && thrown_is(&thrown, "BadMethodCallException") {
                return Ok(Value::Null);
            }
            Err(thrown.into())
        }
        None => Ok(Value::Null),
    }
}

fn thrown_is(thrown: &Thrown, class: &str) -> bool {
    thrown.class.trim_start_matches('\\') == class
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeSet, HashMap};

    use rstest::rstest;

    use super::*;

    /// An object with these public methods.
    #[derive(Debug)]
    struct Methods(&'static str, Vec<&'static str>);

    impl PhpObject for Methods {
        fn class(&self) -> &str {
            self.0
        }

        fn properties(&self) -> PhpArray {
            PhpArray::new()
        }

        fn methods(&self) -> Vec<String> {
            self.1.iter().map(|&name| name.to_owned()).collect()
        }
    }

    /// The table that PHP's `getAttribute()` makes for a class.
    fn table(mut methods: Vec<&str>) -> HashMap<String, String> {
        methods.sort_unstable();
        let lower: Vec<String> = methods.iter().map(|m| m.to_ascii_lowercase()).collect();
        let mut table = HashMap::new();
        for (method, lower_case) in methods.iter().zip(&lower) {
            table.insert((*method).to_owned(), (*method).to_owned());
            table.insert(lower_case.clone(), (*method).to_owned());
            let prefix = if lower_case.starts_with("get") {
                3
            } else if lower_case.starts_with("is") {
                2
            } else if let Some(rest) = lower_case.strip_prefix("has") {
                if lower.contains(&format!("is{rest}")) {
                    continue;
                }
                3
            } else {
                continue;
            };
            let short = &lower_case[prefix..];
            if !short.is_empty() {
                let name = format!("{}{}", &short[..1], &method[prefix + 1..]);
                for name in [name, short.to_owned()] {
                    table.entry(name).or_insert_with(|| (*method).to_owned());
                }
            }
        }
        table
    }

    #[expect(
        clippy::disallowed_types,
        reason = "php-value's Object is Arc<dyn PhpObject>: PHP object handles are shared"
    )]
    fn object(class: &'static str, methods: Vec<&'static str>) -> Object {
        Arc::new(Methods(class, methods))
    }

    #[test]
    fn the_methods_of_an_object_are_read_once() {
        let known = KnownMethods::default();
        let post = object("App\\Post", vec!["getId"]);
        let first = known.of(&post);
        for _ in 1..KNOWN_OBJECTS {
            let _ = known.of(&object("App\\Post", vec![]));
        }
        assert!(Rc::ptr_eq(&first, &known.of(&post)));
        for _ in 0..KNOWN_OBJECTS {
            let _ = known.of(&object("App\\Post", vec![]));
        }
        assert!(!Rc::ptr_eq(&first, &known.of(&post)));
        assert_eq!(known.objects.borrow().len(), KNOWN_OBJECTS);
    }

    #[rstest]
    #[case::getters("App\\Post", vec!["getTitle", "getId", "isPublished", "hasTags", "title"])]
    #[case::same_short_name("App\\Post", vec!["isActive", "hasActive", "getActive", "hasRole"])]
    #[case::has_and_is_only("App\\Post", vec!["hasActive", "ISactive", "hasA", "isA"])]
    #[case::cases("App\\Post", vec!["GetURL", "getUrl", "geturl", "getURLs", "GETX", "IsX"])]
    #[case::prefix_alone("App\\Post", vec!["get", "is", "has", "issue", "hash", "getter", "g"])]
    #[case::underscores("App\\Post", vec!["getCurrent_route", "get_x", "__call", "__get"])]
    #[case::closure("Closure", vec!["bindTo", "call"])]
    #[case::none("App\\Post", vec![])]
    fn a_method_is_found_as_in_the_table_of_php(
        #[case] class: &'static str,
        #[case] methods: Vec<&'static str>,
    ) {
        let mut all = methods.clone();
        if class == "Closure" {
            all.push("__invoke");
        }
        let expected = table(all.clone());
        let mut names: BTreeSet<String> = expected.keys().cloned().collect();
        for name in &all {
            for start in 0..=name.len() {
                let part = &name[start..];
                names.extend([part.to_owned(), part.to_ascii_lowercase()]);
                names.insert(part.to_ascii_uppercase());
            }
        }
        let object = object(class, methods);
        let methods = ClassMethods::of(&*object);
        let found: HashMap<String, String> = names
            .into_iter()
            .filter_map(|name| methods.find(&name).map(|m| (name.clone(), m.to_owned())))
            .collect();
        assert_eq!(found, expected);
    }

    #[test]
    fn round_half_away_from_zero() {
        assert!((php_round(0.285, 2) - 0.29).abs() < 1e-12);
        assert!((php_round(-1.5, 0) + 2.0).abs() < 1e-12);
        assert!((php_round(1234.5678, -2) - 1200.0).abs() < 1e-9);
        assert!((php_round(2.5, 0) - 3.0).abs() < 1e-12);
    }

    #[test]
    fn number_format_groups() {
        assert_eq!(
            number_format(1234.5678, 2, b",", b" "),
            b"1 234,57".to_vec()
        );
        assert_eq!(number_format(0.0, 0, b".", b","), b"0".to_vec());
    }

    /// T051: `constant('PHP_EOL')` is the platform's end of line, as on
    /// a PHP host (the Linux oracle gives `"\n"`).
    #[test]
    fn php_eol_is_the_platform_end_of_line() {
        let expected = if cfg!(windows) { "\r\n" } else { "\n" };
        assert_eq!(builtin_constant(b"PHP_EOL"), Some(Value::from(expected)));
    }

    #[test]
    fn sprintf_specifiers() {
        let s = php_sprintf(
            b"%s-%05d-%.2f-%x",
            &[
                Value::from("a"),
                Value::Int(42),
                Value::Float(1.005),
                Value::Int(255),
            ],
        )
        .unwrap();
        assert_eq!(s, b"a-00042-1.01-ff".to_vec());
    }
}
