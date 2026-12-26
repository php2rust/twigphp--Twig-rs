//! The PHP operations the html-extra classes are written with.
//!
//! Iterables
//! (`is_iterable()`, `foreach`, array unpacking), `(array)` and `(string)`
//! casts, `trim()`, `implode()`, and the parameter types of their methods
//! in coercive typing mode.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown, Value};
use twig::Error;
use twig::markup::Markup;
use twig::runtime::to_php_string;

/// `Traversable`.
pub const TRAVERSABLE: &str = "Traversable";

/// `is_iterable($value)`.
pub fn is_iterable(value: &Value) -> bool {
    match value {
        Value::Array(_) => true,
        Value::Object(o) => o.instance_of(TRAVERSABLE),
        _ => false,
    }
}

/// `is_scalar($value)`.
pub const fn is_scalar(value: &Value) -> bool {
    matches!(
        value,
        Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::String(_)
    )
}

/// What a PHP exception thrown by a method of another class becomes: a
/// Twig `RuntimeError` stays one.
pub fn from_thrown(thrown: Thrown) -> Error {
    if thrown.class == "Twig\\Error\\RuntimeError" {
        Error::runtime(thrown.message.as_bytes().to_vec(), -1, None)
    } else {
        thrown.into()
    }
}

/// `foreach ($iterable as $key => $value)`: the pairs, or `None` when the
/// value is not iterable.
pub fn pairs(value: &Value) -> Option<Result<Vec<(Value, Value)>, Error>> {
    match value {
        Value::Array(a) => Some(Ok(a
            .iter()
            .map(|(k, v)| (k.to_value(), v.clone()))
            .collect())),
        Value::Object(o) if o.instance_of(TRAVERSABLE) => Some(match o.traverse() {
            Some(result) => result.map_err(from_thrown),
            None => Ok(Vec::new()),
        }),
        _ => None,
    }
}

/// The key `$array[$key] = ...` uses for a key a `Traversable` gave.
pub fn array_key(key: &Value) -> Result<Key, Error> {
    Key::from_value(key).ok_or_else(|| {
        Error::exception(
            "TypeError",
            format!("Cannot access offset of type {} on array", key.debug_type()),
        )
    })
}

/// `$array[] = $value`.
pub fn push(array: &mut PhpArray, value: Value) -> Result<(), Error> {
    array.push(value).map(|_| ()).map_err(|_| {
        Error::exception(
            "Error",
            "Cannot add element to the array as the next element is already occupied",
        )
    })
}

/// `[...$a, ...$b, ...]` (PHP 8.1): integer keys are renumbered, string
/// keys kept (a later one replaces an earlier one in its place).
pub fn spread(parts: &[&Value]) -> Result<PhpArray, Error> {
    let mut result = PhpArray::new();
    for part in parts {
        let Some(pairs) = pairs(part) else {
            return Err(Error::exception(
                "Error",
                "Only arrays and Traversables can be unpacked",
            ));
        };
        for (key, value) in pairs? {
            match key {
                Value::Int(_) => push(&mut result, value)?,
                Value::String(s) => result.insert(Key::from_bytes(s.as_bytes()), value),
                other => {
                    return Err(Error::exception(
                        "Error",
                        format!(
                            "Keys must be of type int|string during array unpacking, {} given",
                            other.debug_type()
                        ),
                    ));
                }
            }
        }
    }
    Ok(result)
}

/// `(array) $value`.
pub fn to_array(value: &Value) -> PhpArray {
    match value {
        Value::Array(a) => a.clone(),
        Value::Null => PhpArray::new(),
        Value::Object(o) => o.properties(),
        other => PhpArray::list([other.clone()]),
    }
}

/// `(string) $value`.
pub fn string(value: &Value) -> Result<Vec<u8>, Error> {
    Ok(to_php_string(value)?.as_bytes().to_vec())
}

/// `trim($string)` with PHP's default characters, or `trim($string, $chars)`.
pub fn trim<'a>(s: &'a [u8], chars: &[u8]) -> &'a [u8] {
    let start = s.iter().position(|b| !chars.contains(b)).unwrap_or(s.len());
    let end = s
        .iter()
        .rposition(|b| !chars.contains(b))
        .map_or(start, |i| i + 1);
    &s[start..end]
}

/// The characters `trim()` removes by default.
pub const TRIM: &[u8] = b" \t\n\r\0\x0B";

/// `implode($separator, $values)`.
pub fn implode<'a>(
    separator: &[u8],
    values: impl IntoIterator<Item = &'a Value>,
) -> Result<Vec<u8>, Error> {
    let mut out = Vec::new();
    for (i, value) in values.into_iter().enumerate() {
        if i > 0 {
            out.extend_from_slice(separator);
        }
        out.extend_from_slice(&string(value)?);
    }
    Ok(out)
}

/// `array_unique($strings)`: the first of each string, in order.
pub fn unique(strings: Vec<Vec<u8>>) -> Vec<Vec<u8>> {
    let mut seen: Vec<Vec<u8>> = Vec::with_capacity(strings.len());
    for s in strings {
        if !seen.contains(&s) {
            seen.push(s);
        }
    }
    seen
}

/// `TypeError` for an argument of a PHP method:
/// `{function}(): Argument #{position} ($name) must be of type {type},
/// {given} given`; a variadic argument has no name in the text.
pub fn type_error(
    function: &str,
    position: usize,
    name: Option<&str>,
    ty: &str,
    given: &Value,
) -> Error {
    let name = name.map_or_else(String::new, |n| format!(" (${n})"));
    Error::exception(
        "TypeError",
        format!(
            "{function}(): Argument #{position}{name} must be of type {ty}, {} given",
            given.debug_type()
        ),
    )
}

/// A `string` parameter in coercive typing mode: scalars and `Stringable`
/// objects become strings; `None` for another value (`null` too).
pub fn string_parameter(value: &Value) -> Option<Vec<u8>> {
    match value {
        Value::String(s) => Some(s.as_bytes().to_vec()),
        Value::Int(_) | Value::Float(_) | Value::Bool(_) => string(value).ok(),
        Value::Object(o) if o.is_stringable() => o.to_php_string().map(|s| s.as_bytes().to_vec()),
        _ => None,
    }
}

/// A value as a `Twig\Markup` (`$value instanceof Markup`).
pub fn is_markup(value: &Value) -> bool {
    Markup::is(value)
}

/// A PHP string value.
pub fn s(bytes: impl Into<PhpString>) -> Value {
    Value::String(bytes.into())
}
