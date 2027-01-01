//! PHP's coercive typing mode for the parameters of the ported methods.
//!
//! Templates are not `strict_types`, so PHP coerces: what a scalar
//! parameter accepts and how it converts, and the `TypeError` text, without
//! the ", called in <file> on line <n>" part compiled templates have no
//! counterpart for.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::{Thrown, Value};

/// `TypeError`: `{function}(): Argument #{position} ($name) must be of
/// type {ty}, {given} given`; a variadic argument has no name in the
/// text.
pub fn type_error(
    function: &str,
    position: usize,
    name: Option<&str>,
    ty: &str,
    given: &Value,
) -> Thrown {
    let name = name.map_or_else(String::new, |n| format!(" (${n})"));
    Thrown::new(
        "TypeError",
        format!(
            "{function}(): Argument #{position}{name} must be of type {ty}, {} given",
            given.debug_type()
        ),
        0,
    )
}

/// A `string` parameter: strings, the other scalars converted, and
/// `Stringable` objects; `None` for any other value (`null` too).
pub fn string(value: &Value) -> Option<Vec<u8>> {
    match value {
        Value::String(s) => Some(s.as_bytes().to_vec()),
        Value::Int(_) | Value::Float(_) | Value::Bool(_) => {
            value.to_php_string().map(|s| s.as_bytes().to_vec())
        }
        Value::Object(o) => o.to_php_string().map(|s| s.as_bytes().to_vec()),
        Value::Null | Value::Array(_) | Value::Resource(_) => None,
    }
}

/// A `bool` parameter: bools, and the other scalars by PHP's truth rules;
/// `None` for any other value (`null` too).
pub fn bool(value: &Value) -> Option<bool> {
    match value {
        Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::String(_) => {
            Some(value.is_truthy())
        }
        _ => None,
    }
}
