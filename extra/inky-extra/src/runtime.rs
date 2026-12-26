//! `InkyExtension::inky()`, and the function compiled templates call for
//! the `inky_to_html` filter.
//!
//! Upstream: twig/inky-extra extra/inky-extra/InkyExtension.php

use php2rs_compatibility_tools::value::{PhpString, Value};
use twig::Error;
use twig::runtime::{Call, R, to_php_string};

use crate::pinky::{self, php_dom_html as html};

/// `InkyExtension::inky($body)`: `Pinky\transformString($body)->saveHTML()`.
///
/// # Errors
///
/// `DOMDocument::loadHTML()`'s `ValueError` for an empty body; a
/// `RuntimeException` for a `<meta>` charset `saveHTML()` would convert to
/// with iconv (docs/differences.md).
pub fn inky(body: &[u8]) -> Result<Vec<u8>, Error> {
    let doc = pinky::transform_string(body)
        .map_err(|_| Error::exception("ValueError", pinky::EmptySource::MESSAGE))?;
    html::save_html(&doc, false).map_err(|e| Error::exception("RuntimeException", e.to_string()))
}

/// `string $body`: PHP's coercion of a scalar or a `Stringable` (without
/// `strict_types`), else its `TypeError`.
fn string_parameter(value: &Value) -> R<Vec<u8>> {
    match value {
        Value::String(s) => Ok(s.as_bytes().to_vec()),
        Value::Int(_) | Value::Float(_) | Value::Bool(_) => {
            Ok(to_php_string(value)?.as_bytes().to_vec())
        }
        Value::Object(o) if o.is_stringable() => Ok(to_php_string(value)?.as_bytes().to_vec()),
        other => Err(Error::exception(
            "TypeError",
            format!(
                "Twig\\Extra\\Inky\\InkyExtension::inky(): Argument #1 ($body) must be of type string, {} given",
                other.debug_type()
            ),
        )),
    }
}

/// `[InkyExtension::class, 'inky']`, the `inky_to_html` filter. PHP
/// ignores the arguments past the first.
pub fn inky_filter(_call: &Call<'_>, arguments: Vec<Value>) -> R {
    let body = string_parameter(&arguments.into_iter().next().unwrap_or(Value::Null))?;
    Ok(Value::String(PhpString::from(inky(&body)?)))
}
