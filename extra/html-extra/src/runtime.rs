//! Port of `HtmlExtension`'s methods.
//!
//! `dataUri()`, `htmlClasses()`, `htmlCva()`, `htmlAttrType()`,
//! `htmlAttrMerge()`, `htmlAttr()` and `htmlAttrValue()`, and the Rust
//! functions compiled templates call for the extension's filters and
//! functions, which check the arguments as PHP's coercive typing mode does.
//!
//! Upstream: twig/html-extra HtmlExtension.php

use std::fs::{self, OpenOptions};
use std::io::{self, Write as _};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::{env, process};

use php2rs_compatibility_tools::value::json::{self, EncodeFailure, JSON_THROW_ON_ERROR};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value, base64, url};
use symfony_mime::{MimeTypeGuesser, MimeTypes};
use twig::runtime::{Call, R};
use twig::{Environment, Error};

use crate::cva::Cva;
use crate::extension::{EXTENSION, HtmlExtension};
use crate::html_attr::{self, InlineStyle, SeparatedTokenList, is_attribute_value, is_mergeable};
use crate::php::{self, TRIM, is_iterable, is_scalar, pairs, spread, type_error};

const CLASS: &str = "Twig\\Extra\\Html\\HtmlExtension";

fn runtime_error(message: impl Into<Vec<u8>>) -> Error {
    Error::runtime(message, -1, None)
}

fn s(bytes: Vec<u8>) -> Value {
    Value::String(PhpString::from(bytes))
}

fn mime_error(e: &symfony_mime::Error) -> Error {
    Error::exception(e.class().name(), e.message())
}

/// `tempnam(sys_get_temp_dir(), 'mime')` and `file_put_contents()`: a new
/// file holding the data.
fn temporary_file(data: &[u8]) -> Result<PathBuf, Error> {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let dir = env::temp_dir();
    for _ in 0..100 {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = dir.join(format!("mime{:x}{n:x}", process::id()));
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut file) => {
                file.write_all(data).map_err(|e| {
                    Error::exception("ErrorException", format!("file_put_contents(): {e}"))
                })?;
                return Ok(path);
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => {
                return Err(Error::exception(
                    "ErrorException",
                    format!("tempnam(): {e}"),
                ));
            }
        }
    }
    Err(Error::exception(
        "ErrorException",
        "tempnam(): file created in the system's temporary directory",
    ))
}

/// `$this->mimeTypes->guessMimeType($tmp)` on a temporary file holding the
/// data, `text/plain` when no guesser knows it.
fn guess_mime_type(mime_types: &MimeTypes, data: &[u8]) -> Result<Vec<u8>, Error> {
    let path = temporary_file(data)?;
    let guessed = mime_types.guess_mime_type(path.as_os_str().as_encoded_bytes());
    let _ = fs::remove_file(&path);
    Ok(guessed
        .map_err(|e| mime_error(&e))?
        .map_or_else(|| b"text/plain".to_vec(), String::into_bytes))
}

/// `rawurlencode($value)` of a parameter: a `string` parameter of an
/// internal function (`null` is `''`, with PHP's deprecation notice).
fn rawurlencode_parameter(value: &Value) -> Result<Vec<u8>, Error> {
    if matches!(value, Value::Null) {
        return Ok(Vec::new());
    }
    php::string_parameter(value)
        .map(|s| url::rawurlencode(&s))
        .ok_or_else(|| type_error("rawurlencode", 1, Some("string"), "string", value))
}

/// `dataUri($data, $mime, $parameters)`: a data URI (RFC 2397), the MIME
/// type guessed from the data when it is not given.
///
/// # Errors
///
/// `rawurlencode()`'s `TypeError` for a parameter that is not a string,
/// what guessing the MIME type throws.
pub fn data_uri(
    extension: Option<&HtmlExtension>,
    data: &[u8],
    mime: Option<&[u8]>,
    parameters: &PhpArray,
) -> Result<Vec<u8>, Error> {
    let mut repr = b"data:".to_vec();

    let mime = match mime {
        Some(mime) => mime.to_vec(),
        None => match extension {
            Some(extension) => guess_mime_type(extension.mime_types(), data)?,
            None => guess_mime_type(&MimeTypes::default(), data)?,
        },
    };
    repr.extend_from_slice(&mime);

    for (key, value) in parameters.iter() {
        repr.push(b';');
        repr.extend_from_slice(&key.bytes());
        repr.push(b'=');
        repr.extend_from_slice(&rawurlencode_parameter(value)?);
    }

    if mime.starts_with(b"text/") {
        repr.push(b',');
        repr.extend_from_slice(&url::rawurlencode(data));
    } else {
        repr.extend_from_slice(b";base64,");
        repr.extend_from_slice(base64::encode(data).as_bytes());
    }

    Ok(repr)
}

/// The `data_uri` filter.
pub fn data_uri_filter(call: &Call<'_>, arguments: Vec<Value>) -> R {
    const METHOD: &str = "Twig\\Extra\\Html\\HtmlExtension::dataUri";
    let mut arguments = arguments.into_iter();
    let data = arguments.next().unwrap_or(Value::Null);
    let Some(data) = php::string_parameter(&data) else {
        return Err(type_error(METHOD, 1, Some("data"), "string", &data));
    };
    let mime = arguments.next().unwrap_or(Value::Null);
    let mime = match mime {
        Value::Null => None,
        mime => match php::string_parameter(&mime) {
            Some(mime) => Some(mime),
            None => return Err(type_error(METHOD, 2, Some("mime"), "?string", &mime)),
        },
    };
    let parameters = match arguments.next() {
        None => PhpArray::new(),
        Some(Value::Array(a)) => a,
        Some(other) => {
            return Err(type_error(METHOD, 3, Some("parameters"), "array", &other));
        }
    };
    let extension = call.env.extension(EXTENSION)?;
    let extension = extension
        .as_any()
        .and_then(|any| any.downcast_ref::<HtmlExtension>());
    Ok(s(data_uri(extension, &data, mime.as_deref(), &parameters)?))
}

/// `htmlClasses(...$args)`: the class names of the strings and of the
/// keys whose value is truthy, each once.
///
/// # Errors
///
/// Upstream's `RuntimeError` for an argument that is not a string, a
/// `Twig\Markup` or an array, and for an integer key.
pub fn html_classes(args: &[Value]) -> Result<Vec<u8>, Error> {
    let mut classes: Vec<Vec<u8>> = Vec::new();
    for (i, arg) in args.iter().enumerate() {
        match arg {
            Value::String(s) => classes.push(s.as_bytes().to_vec()),
            Value::Object(_) if php::is_markup(arg) => classes.push(php::string(arg)?),
            Value::Array(array) => {
                for (class, condition) in array.iter() {
                    let Key::Str(class) = class else {
                        let key = class.as_int().unwrap_or_default();
                        return Err(runtime_error(format!(
                            "The \"html_classes\" function argument {i} (key {key}) should be a string, got \"int\"."
                        )));
                    };
                    if !condition.is_truthy() {
                        continue;
                    }
                    classes.push(class.as_bytes().to_vec());
                }
            }
            other => {
                return Err(runtime_error(format!(
                    "The \"html_classes\" function argument {i} should be either a string or an array, got \"{}\".",
                    other.debug_type()
                )));
            }
        }
    }

    Ok(php::unique(classes.into_iter().filter(|c| !c.is_empty()).collect()).join(&b' '))
}

/// The `html_classes` function.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn html_classes_function(_call: &Call<'_>, arguments: Vec<Value>) -> R {
    Ok(s(html_classes(&arguments)?))
}

/// `htmlCva($base, $variants, $compoundVariants, $defaultVariant)`.
#[must_use]
pub fn html_cva(
    base: &Value,
    variants: PhpArray,
    compound_variants: PhpArray,
    default_variant: PhpArray,
) -> Cva {
    Cva::new(base, variants, compound_variants, default_variant)
}

/// The `html_cva` function.
pub fn html_cva_function(_call: &Call<'_>, arguments: Vec<Value>) -> R {
    const METHOD: &str = "Twig\\Extra\\Html\\HtmlExtension::htmlCva";
    let mut arguments = arguments.into_iter();
    let base = match arguments.next() {
        None => Value::Array(PhpArray::new()),
        Some(value @ (Value::Array(_) | Value::String(_))) => value,
        Some(value) => match php::string_parameter(&value) {
            Some(s) => Value::String(PhpString::from(s)),
            _ => return Err(type_error(METHOD, 1, Some("base"), "array|string", &value)),
        },
    };
    let mut array = |position: usize, name: &str| match arguments.next() {
        None => Ok(PhpArray::new()),
        Some(Value::Array(a)) => Ok(a),
        Some(other) => Err(type_error(METHOD, position, Some(name), "array", &other)),
    };
    let variants = array(2, "variants")?;
    let compound_variants = array(3, "compoundVariants")?;
    let default_variant = array(4, "defaultVariant")?;
    Ok(Value::new_object(html_cva(
        &base,
        variants,
        compound_variants,
        default_variant,
    )))
}

/// `htmlAttrType($value, $type)`: the value as a `SeparatedTokenList`
/// (`sst`: space separated, `cst`: comma separated) or an `InlineStyle`
/// (`style`).
///
/// # Errors
///
/// Upstream's `RuntimeError` for another type and the classes' own.
pub fn html_attr_type(value: &Value, ty: &[u8]) -> Result<Value, Error> {
    match ty {
        b"sst" => Ok(Value::new_object(SeparatedTokenList::new(value, b" ")?)),
        b"cst" => Ok(Value::new_object(SeparatedTokenList::new(value, b", ")?)),
        b"style" => Ok(Value::new_object(InlineStyle::new(value)?)),
        _ => Err(runtime_error(format!(
            "Unknown attribute type \"{}\" The only supported types are \"sst\", \"cst\" and \"style\".",
            String::from_utf8_lossy(ty)
        ))),
    }
}

/// The `html_attr_type` filter.
pub fn html_attr_type_filter(_call: &Call<'_>, arguments: Vec<Value>) -> R {
    let mut arguments = arguments.into_iter();
    let value = arguments.next().unwrap_or(Value::Null);
    let ty = match arguments.next() {
        None => b"sst".to_vec(),
        Some(ty) => match php::string_parameter(&ty) {
            Some(ty) => ty,
            _ => {
                return Err(type_error(
                    &format!("{CLASS}::htmlAttrType"),
                    2,
                    Some("type"),
                    "string",
                    &ty,
                ));
            }
        },
    };
    html_attr_type(&value, &ty)
}

/// An `iterable|string|false|null` argument of `htmlAttrMerge()` in
/// coercive typing mode: scalars and `Stringable` objects (that are not
/// `Traversable`) become strings.
fn merge_argument(value: Value, method: &str, position: usize) -> Result<Value, Error> {
    Ok(match value {
        Value::Array(_) | Value::String(_) | Value::Null | Value::Bool(false) => value,
        Value::Object(ref o) if o.instance_of(php::TRAVERSABLE) => value,
        other => match php::string_parameter(&other) {
            Some(s) => Value::String(PhpString::from(s)),
            _ => {
                return Err(type_error(
                    &format!("{CLASS}::{method}"),
                    position,
                    None,
                    "Traversable|array|string|false|null",
                    &other,
                ));
            }
        },
    })
}

/// `htmlAttrMerge(...$arrays)`: the attributes of the arrays, a later
/// value merged with an earlier one (`MergeableInterface`, iterables
/// combined) or replacing it.
///
/// # Errors
///
/// Upstream's `RuntimeError` for a non-empty string argument and for
/// values that cannot be merged, what a `MergeableInterface` throws.
pub fn html_attr_merge(arrays: &[Value]) -> Result<PhpArray, Error> {
    let mut result = PhpArray::new();

    for array in arrays {
        if !array.is_truthy() {
            continue;
        }

        if matches!(array, Value::String(_)) {
            return Err(runtime_error(
                "Only empty strings may be passed as string arguments to html_attr_merge. This is to support the implicit else clause for ternary operators.",
            ));
        }

        let Some(pairs) = pairs(array) else {
            return Err(Error::exception(
                "Error",
                format!(
                    "foreach() argument must be of type array|object, {} given",
                    array.debug_type()
                ),
            ));
        };
        for (key, value) in pairs? {
            let key = php::array_key(&key)?;
            let existing = match result.get(&key) {
                None | Some(Value::Null) => {
                    result.insert(key, value);
                    continue;
                }
                Some(existing) => existing.clone(),
            };

            let merged = if is_mergeable(&value) {
                html_attr::merge_into(&value, &existing)?
            } else if is_mergeable(&existing) {
                html_attr::append_from(&existing, &value)?
            } else if is_iterable(&existing) && is_iterable(&value) {
                Value::Array(spread(&[&existing, &value])?)
            } else if (is_scalar(&existing) || matches!(existing, Value::Object(_)))
                && (is_scalar(&value) || matches!(value, Value::Object(_)))
            {
                value
            } else {
                return Err(runtime_error(format!(
                    "Cannot merge incompatible values for key \"{}\".",
                    String::from_utf8_lossy(&key.bytes())
                )));
            };
            result.insert(key, merged);
        }
    }

    Ok(result)
}

/// The `html_attr_merge` filter.
pub fn html_attr_merge_filter(_call: &Call<'_>, arguments: Vec<Value>) -> R {
    let arguments = arguments
        .into_iter()
        .enumerate()
        .map(|(i, a)| merge_argument(a, "htmlAttrMerge", i + 1))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Value::Array(html_attr_merge(&arguments)?))
}

/// `htmlAttr($env, ...$args)`: the merged attributes as HTML, `name="value"`
/// separated by spaces, escaped (the names with `html_attr_relaxed`, the
/// values with `html`).
///
/// # Errors
///
/// [`html_attr_merge()`]'s and [`html_attr_value()`]'s errors, the
/// escaper's for a name that is not valid UTF-8.
pub fn html_attr(env: &Environment, args: &[Value]) -> Result<Vec<u8>, Error> {
    let attr = html_attr_merge(args)?;

    let mut result = Vec::new();
    for (name, value) in attr.iter() {
        let name = name.bytes();
        let Some(value) = html_attr_value(&name, value)? else {
            continue;
        };

        let escaper = env.escaper();
        let name = escaper.escape(&s(name.to_vec()), b"html_attr_relaxed", None, false)?;
        let value = escaper.escape(&s(value), b"html", None, false)?;
        result.extend_from_slice(&php::string(&name)?);
        result.extend_from_slice(b"=\"");
        result.extend_from_slice(&php::string(&value)?);
        result.extend_from_slice(b"\" ");
    }

    Ok(php::trim(&result, TRIM).to_vec())
}

/// The `html_attr` function.
pub fn html_attr_function(call: &Call<'_>, arguments: Vec<Value>) -> R {
    let arguments = arguments
        .into_iter()
        .enumerate()
        .map(|(i, a)| merge_argument(a, "htmlAttr", i + 2))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(s(html_attr(call.env, &arguments)?))
}

/// `htmlAttrValue($name, $value)`: the value of the attribute as
/// `html_attr` prints it, not escaped; `None` when the attribute is left
/// out.
///
/// # Errors
///
/// Upstream's `RuntimeError` for a `data-*` value `json_encode()` cannot
/// write and for an object that is not `Stringable`.
pub fn html_attr_value(name: &[u8], value: &Value) -> Result<Option<Vec<u8>>, Error> {
    let mut value = value.clone();
    if let Value::Object(o) = &value
        && o.instance_of("BackedEnum")
    {
        value = o
            .properties()
            .get(&Key::from("value"))
            .cloned()
            .unwrap_or(Value::Null);
    }

    if name.starts_with(b"aria-") {
        // For aria-*, convert booleans to "true" and "false" strings
        if let Value::Bool(b) = value {
            value = Value::from(if b { "true" } else { "false" });
        }
    }

    if name.starts_with(b"data-") {
        let stringable = matches!(&value, Value::Object(o) if o.is_stringable());
        if !is_attribute_value(&value)
            && !stringable
            && !matches!(value, Value::Null)
            && !is_scalar(&value)
        {
            // ... encode non-null non-scalars as JSON, but leave the string representation
            // of a Stringable alone, as it is already the value the object asks to render as
            value = match json::encode(&value, JSON_THROW_ON_ERROR, 512) {
                Ok(encoded) => encoded.json.map_or(Value::Bool(false), Value::from),
                Err(EncodeFailure::Thrown(thrown)) => return Err(thrown.into()),
                Err(EncodeFailure::Json { error, .. }) => {
                    return Err(runtime_error(format!(
                        "The \"{}\" attribute value cannot be JSON encoded.",
                        String::from_utf8_lossy(name)
                    ))
                    .with_previous(Error::exception("JsonException", format!("{error}"))));
                }
            };
        } else if matches!(value, Value::Bool(true)) {
            // ... and convert boolean true to a 'true'  string.
            value = Value::from("true");
        }
    }

    // Convert iterable values to token lists
    if !is_attribute_value(&value) && is_iterable(&value) {
        value = if name == b"style" {
            Value::new_object(InlineStyle::new(&value)?)
        } else {
            Value::new_object(SeparatedTokenList::new(&value, b" ")?)
        };
    }

    if is_attribute_value(&value) {
        value = html_attr::get_value(&value)?;
    }

    // In general, ...
    if matches!(value, Value::Bool(true)) {
        // ... use attribute="" for boolean true
        value = Value::from("");
    }

    if matches!(value, Value::Null | Value::Bool(false)) {
        // omit null-valued and false attributes completely (note aria-* has been processed before)
        return Ok(None);
    }

    if let Value::Object(o) = &value
        && !o.is_stringable()
    {
        return Err(runtime_error(format!(
            "The \"{}\" attribute value should be a scalar, an iterable, or an object implementing \"Stringable\", got \"{}\".",
            String::from_utf8_lossy(name),
            value.debug_type()
        )));
    }

    Ok(Some(php::string(&value)?))
}
