//! Port of `StringExtension`'s methods.
//!
//! `createUnicodeString()`, `createSlug()`, `plural()`, `singular()` and
//! `getInflector()`, and the Rust functions compiled templates call for
//! the extension's filters, which check the arguments as PHP's coercive
//! typing mode does.
//!
//! Upstream: twig/string-extra extra/string-extra/StringExtension.php

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use symfony_string::object::{StringObject, thrown};
use symfony_string::slugger::{AsciiSlugger, SluggerInterface};
use symfony_string::{
    EnglishInflector, FrenchInflector, Inflector, SpanishInflector, UnicodeString,
};
use twig::Error;
use twig::runtime::{Call, R};

use crate::extension::{EXTENSION, StringExtension};
use crate::php::{self, type_error};

const CLASS: &str = "Twig\\Extra\\String\\StringExtension";

fn argument(arguments: &[Value], i: usize) -> Value {
    arguments.get(i).cloned().unwrap_or(Value::Null)
}

/// `createUnicodeString($text)`: `new UnicodeString($text ?? '')`.
///
/// # Errors
///
/// The `InvalidArgumentException` for a string that is not UTF-8.
pub fn create_unicode_string(text: Option<&[u8]>) -> Result<UnicodeString, Error> {
    UnicodeString::from_bytes(text.unwrap_or_default()).map_err(|e| thrown(e).into())
}

/// The `u` filter.
///
/// # Errors
///
/// A `TypeError` for an argument that is not `?string`, or what
/// `createUnicodeString()` throws.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn create_unicode_string_filter(_call: &Call<'_>, arguments: Vec<Value>) -> R {
    let text = argument(&arguments, 0);
    let text = match &text {
        Value::Null => None,
        other => match php::string(other) {
            Some(text) => Some(text),
            None => {
                return Err(type_error(
                    &format!("{CLASS}::createUnicodeString"),
                    1,
                    Some("text"),
                    "?string",
                    other,
                )
                .into());
            }
        },
    };
    Ok(StringObject::value(create_unicode_string(text.as_deref())?))
}

/// `createSlug($string, $separator, $locale)`, by the extension's slugger.
///
/// # Errors
///
/// The `InvalidArgumentException` for a string or a separator that is not
/// UTF-8, or what the slugger throws.
pub fn create_slug(
    slugger: &dyn SluggerInterface,
    string: &[u8],
    separator: &[u8],
    locale: Option<&[u8]>,
) -> Result<UnicodeString, Error> {
    // `SluggerInterface` takes `&str`: bytes that are not UTF-8 give PHP's
    // exception here, before the slugger.
    let string = UnicodeString::from_bytes(string).map_err(thrown)?;
    UnicodeString::from_bytes(separator).map_err(thrown)?;
    let separator = String::from_utf8_lossy(separator);
    let locale = locale.map(String::from_utf8_lossy);
    slugger
        .slug(string.as_str(), &separator, locale.as_deref())
        .map_err(|e| thrown(e).into())
}

/// The `slug` filter.
///
/// # Errors
///
/// A `TypeError` for an argument of another type, or what `createSlug()`
/// throws.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn create_slug_filter(call: &Call<'_>, arguments: Vec<Value>) -> R {
    let function = format!("{CLASS}::createSlug");
    let string = argument(&arguments, 0);
    let Some(string) = php::string(&string) else {
        return Err(type_error(&function, 1, Some("string"), "string", &string).into());
    };
    let separator = arguments
        .get(1)
        .cloned()
        .unwrap_or_else(|| Value::from("-"));
    let Some(separator) = php::string(&separator) else {
        return Err(type_error(&function, 2, Some("separator"), "string", &separator).into());
    };
    let locale = match argument(&arguments, 2) {
        Value::Null => None,
        other => match php::string(&other) {
            Some(locale) => Some(locale),
            None => {
                return Err(type_error(&function, 3, Some("locale"), "?string", &other).into());
            }
        },
    };
    let extension = call.env.extension(EXTENSION)?;
    let slug = |slugger: &dyn SluggerInterface| {
        create_slug(slugger, &string, &separator, locale.as_deref()).map(StringObject::value)
    };
    match extension
        .as_any()
        .and_then(|e| e.downcast_ref::<StringExtension>())
    {
        Some(extension) => slug(extension.slugger()),
        None => slug(&AsciiSlugger::default()),
    }
}

/// `getInflector($locale)`.
///
/// # Errors
///
/// `InvalidArgumentException` for a locale other than `en`, `es` and
/// `fr`.
pub fn inflector(locale: &[u8]) -> Result<Box<dyn Inflector>, Error> {
    match locale {
        b"en" => Ok(Box::new(EnglishInflector::new())),
        b"es" => Ok(Box::new(SpanishInflector::new())),
        b"fr" => Ok(Box::new(FrenchInflector::new())),
        other => Err(Error::exception(
            "InvalidArgumentException",
            format!(
                "Locale \"{}\" is not supported.",
                String::from_utf8_lossy(other)
            ),
        )),
    }
}

/// `plural($value, $locale, $all)`: every plural form, or the first.
///
/// # Errors
///
/// What `getInflector()` and the inflector throw.
pub fn plural(value: &[u8], locale: &[u8], all: bool) -> R {
    let forms = inflector(locale)?
        .pluralize(value)
        .map_err(|e| Error::from(thrown(e)))?;
    Ok(forms_value(forms, all))
}

/// `singular($value, $locale, $all)`: every singular form, or the first.
///
/// # Errors
///
/// What `getInflector()` and the inflector throw.
pub fn singular(value: &[u8], locale: &[u8], all: bool) -> R {
    let forms = inflector(locale)?
        .singularize(value)
        .map_err(|e| Error::from(thrown(e)))?;
    Ok(forms_value(forms, all))
}

/// The inflector's list, or `$list[0]` (`null` for an empty list, with
/// PHP's "Undefined array key" warning, which this does not print).
fn forms_value(forms: Vec<Vec<u8>>, all: bool) -> Value {
    let mut forms = forms.into_iter().map(|f| Value::String(PhpString::from(f)));
    if all {
        Value::Array(PhpArray::list(forms))
    } else {
        forms.next().unwrap_or(Value::Null)
    }
}

/// The arguments of `plural()` and `singular()`: `string $value, string
/// $locale = 'en', bool $all = false`.
fn inflection_arguments(
    method: &str,
    arguments: &[Value],
) -> Result<(Vec<u8>, Vec<u8>, bool), Error> {
    let function = format!("{CLASS}::{method}");
    let value = argument(arguments, 0);
    let Some(value) = php::string(&value) else {
        return Err(type_error(&function, 1, Some("value"), "string", &value).into());
    };
    let locale = arguments
        .get(1)
        .cloned()
        .unwrap_or_else(|| Value::from("en"));
    let Some(locale) = php::string(&locale) else {
        return Err(type_error(&function, 2, Some("locale"), "string", &locale).into());
    };
    let all = arguments.get(2).cloned().unwrap_or(Value::Bool(false));
    let Some(all) = php::bool(&all) else {
        return Err(type_error(&function, 3, Some("all"), "bool", &all).into());
    };
    Ok((value, locale, all))
}

/// The `plural` filter.
///
/// # Errors
///
/// A `TypeError` for an argument of another type, or what `plural()`
/// throws.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn plural_filter(_call: &Call<'_>, arguments: Vec<Value>) -> R {
    let (value, locale, all) = inflection_arguments("plural", &arguments)?;
    plural(&value, &locale, all)
}

/// The `singular` filter.
///
/// # Errors
///
/// A `TypeError` for an argument of another type, or what `singular()`
/// throws.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn singular_filter(_call: &Call<'_>, arguments: Vec<Value>) -> R {
    let (value, locale, all) = inflection_arguments("singular", &arguments)?;
    singular(&value, &locale, all)
}
