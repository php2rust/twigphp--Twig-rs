//! `CssInlinerExtension::inlineCss()`, and the function compiled templates
//! call for the `inline_css` filter.
//!
//! Upstream: twig/cssinliner-extra extra/cssinliner-extra/CssInlinerExtension.php

use php2rs_compatibility_tools::value::{PhpString, Value};
use php2rs_tijsverkoyen_css_to_inline_styles::CssToInlineStyles;
use twig::Error;
use twig::runtime::{Call, R, to_php_string};

thread_local! {
    /// `static $inliner`: one converter, made on first use.
    static INLINER: CssToInlineStyles = CssToInlineStyles::new();
}

/// `CssInlinerExtension::inlineCss($body, ...$css)`:
/// `$inliner->convert($body, implode("\n", $css))`.
///
/// # Errors
///
/// `DOMDocument::loadHTML()`'s `ValueError` for an empty body, the
/// `RuntimeException` of a body without an element; a `RuntimeException`
/// for HTML compatibility-tools' `dom_html` would refuse (none: css-to-inline-styles
/// makes the body ASCII first).
pub fn inline_css(body: &[u8], css: &[&[u8]]) -> Result<Vec<u8>, Error> {
    let css = css.join(&b'\n');
    INLINER
        .with(|inliner| inliner.convert(body, Some(&css)))
        .map_err(|e| Error::exception(e.php_class().unwrap_or("RuntimeException"), e.to_string()))
}

/// `string $body` and `string ...$css`: PHP's coercion of a scalar or a
/// `Stringable` (without `strict_types`), else its `TypeError`, which
/// names a variadic argument by number only.
fn string_parameter(value: &Value, position: usize) -> R<Vec<u8>> {
    match value {
        Value::String(s) => Ok(s.as_bytes().to_vec()),
        Value::Int(_) | Value::Float(_) | Value::Bool(_) => {
            Ok(to_php_string(value)?.as_bytes().to_vec())
        }
        Value::Object(o) if o.is_stringable() => Ok(to_php_string(value)?.as_bytes().to_vec()),
        other => {
            let name = if position == 1 { " ($body)" } else { "" };
            Err(Error::exception(
                "TypeError",
                format!(
                    "Twig\\Extra\\CssInliner\\CssInlinerExtension::inlineCss(): Argument #{position}{name} must be of type string, {} given",
                    other.debug_type()
                ),
            ))
        }
    }
}

/// The `inline_css` filter: `inlineCss()` of the (pre-escaped) body and
/// the style sheets.
pub fn inline_css_filter(_call: &Call<'_>, arguments: Vec<Value>) -> R {
    let mut strings = Vec::with_capacity(arguments.len());
    for (position, argument) in (1..).zip(arguments) {
        strings.push(string_parameter(&argument, position)?);
    }
    let Some((body, css)) = strings.split_first() else {
        return Err(Error::exception(
            "ArgumentCountError",
            "Too few arguments to function Twig\\Extra\\CssInliner\\CssInlinerExtension::inlineCss(), 0 passed and at least 1 expected",
        ));
    };
    let css: Vec<&[u8]> = css.iter().map(Vec::as_slice).collect();
    Ok(Value::String(PhpString::from(inline_css(body, &css)?)))
}
