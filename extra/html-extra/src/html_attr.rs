//! Port of the `HtmlAttr` value classes: `AttributeValueInterface`,
//! `MergeableInterface`, `SeparatedTokenList` and `InlineStyle`.
//!
//! The two classes are PHP objects (`php2rs_compatibility_tools::value::PhpObject`), so templates
//! hold them as `html_attr_type` returns them and can call their public
//! methods. A PHP object of another class takes part through the two
//! interfaces when it says it implements them (`instance_of()`), by its
//! `getValue()`, `mergeInto()` and `appendFrom()` methods.
//!
//! Upstream: twig/html-extra HtmlAttr/AttributeValueInterface.php HtmlAttr/MergeableInterface.php HtmlAttr/SeparatedTokenList.php HtmlAttr/InlineStyle.php

use std::slice;

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Thrown, Value, numeric};
use twig::Error;

use crate::php::{self, TRIM, is_iterable, spread};

/// `Twig\Extra\Html\HtmlAttr\AttributeValueInterface`.
pub const ATTRIBUTE_VALUE_INTERFACE: &str = "Twig\\Extra\\Html\\HtmlAttr\\AttributeValueInterface";
/// `Twig\Extra\Html\HtmlAttr\MergeableInterface`.
pub const MERGEABLE_INTERFACE: &str = "Twig\\Extra\\Html\\HtmlAttr\\MergeableInterface";
/// `SeparatedTokenList::class`.
pub const SEPARATED_TOKEN_LIST: &str = "Twig\\Extra\\Html\\HtmlAttr\\SeparatedTokenList";
/// `InlineStyle::class`.
pub const INLINE_STYLE: &str = "Twig\\Extra\\Html\\HtmlAttr\\InlineStyle";

fn runtime_error(message: &str) -> Error {
    Error::runtime(message, -1, None)
}

/// An error of a method, as the exception PHP code catches.
pub fn to_thrown(error: &Error) -> Thrown {
    Thrown::new(error.class(), error.raw_message().to_vec(), 0)
}

fn implements(value: &Value, interface: &str) -> bool {
    matches!(value, Value::Object(o) if o.instance_of(interface))
}

/// `$value instanceof AttributeValueInterface`.
pub fn is_attribute_value(value: &Value) -> bool {
    implements(value, ATTRIBUTE_VALUE_INTERFACE)
}

/// `$value instanceof MergeableInterface`.
pub fn is_mergeable(value: &Value) -> bool {
    implements(value, MERGEABLE_INTERFACE)
}

fn call(value: &Value, method: &str, arguments: &[Value]) -> Result<Value, Error> {
    let Value::Object(o) = value else {
        return Err(runtime_error("not an object"));
    };
    if let Some(list) = o.downcast_ref::<SeparatedTokenList>() {
        return list.call(method, arguments);
    }
    if let Some(style) = o.downcast_ref::<InlineStyle>() {
        return style.call(method, arguments);
    }
    match o.call_method(method, arguments) {
        Some(result) => result.map_err(php::from_thrown),
        None => Err(Error::exception(
            "Error",
            format!("Call to undefined method {}::{method}()", o.class()),
        )),
    }
}

/// `AttributeValueInterface::getValue()` of the value.
pub fn get_value(value: &Value) -> Result<Value, Error> {
    call(value, "getValue", &[])
}

/// `MergeableInterface::mergeInto($previous)` of the value.
pub fn merge_into(value: &Value, previous: &Value) -> Result<Value, Error> {
    call(value, "mergeInto", slice::from_ref(previous))
}

/// `MergeableInterface::appendFrom($newValue)` of the value.
pub fn append_from(value: &Value, new_value: &Value) -> Result<Value, Error> {
    call(value, "appendFrom", slice::from_ref(new_value))
}

fn first(arguments: &[Value]) -> Value {
    arguments.first().cloned().unwrap_or(Value::Null)
}

fn string_or_null(value: Option<Vec<u8>>) -> Value {
    value.map_or(Value::Null, |v| Value::String(PhpString::from(v)))
}

/// `SeparatedTokenList`: a list of tokens printed with a separator (`' '`
/// for `class`, `', '` for `srcset`).
#[derive(Debug, Clone)]
pub struct SeparatedTokenList {
    value: PhpArray,
    separator: Vec<u8>,
}

impl SeparatedTokenList {
    /// `new SeparatedTokenList($value, $separator)`.
    ///
    /// # Errors
    ///
    /// Upstream's `RuntimeError` for a value that is neither iterable nor
    /// scalar.
    pub fn new(value: &Value, separator: &[u8]) -> Result<Self, Error> {
        let value = if is_iterable(value) {
            spread(&[value])?
        } else if php::is_scalar(value) {
            PhpArray::list([value.clone()])
        } else {
            return Err(runtime_error(
                "SeparatedTokenList can only be constructed from iterable or scalar values.",
            ));
        };
        Ok(Self {
            value,
            separator: separator.to_vec(),
        })
    }

    /// The tokens.
    pub const fn tokens(&self) -> &PhpArray {
        &self.value
    }

    /// `mergeInto($previous)`.
    ///
    /// # Errors
    ///
    /// Upstream's `RuntimeError` for a previous value that cannot be merged.
    pub fn merge_into(&self, previous: &Value) -> Result<Value, Error> {
        if let Value::Object(o) = previous
            && let Some(previous) = o.downcast_ref::<Self>()
            && previous.separator == self.separator
        {
            return Ok(self.with(spread(&[
                &Value::Array(previous.value.clone()),
                &Value::Array(self.value.clone()),
            ])?));
        }
        if is_iterable(previous) {
            return Ok(self.with(spread(&[previous, &Value::Array(self.value.clone())])?));
        }
        Err(runtime_error(
            "SeparatedTokenList can only be merged with iterables or other SeparatedTokenList instances using the same separator.",
        ))
    }

    /// `appendFrom($newValue)`.
    ///
    /// # Errors
    ///
    /// Upstream's `RuntimeError` for a value that is not iterable.
    pub fn append_from(&self, new_value: &Value) -> Result<Value, Error> {
        if !is_iterable(new_value) {
            return Err(runtime_error(
                "Only iterable values can be appended to SeparatedTokenList.",
            ));
        }
        Ok(self.with(spread(&[&Value::Array(self.value.clone()), new_value])?))
    }

    fn with(&self, value: PhpArray) -> Value {
        Value::new_object(Self {
            value,
            separator: self.separator.clone(),
        })
    }

    /// `getValue()`: the tokens joined, `None` when every token is `null`
    /// or `false`; `true` tokens are not printed.
    ///
    /// # Errors
    ///
    /// A token that cannot be converted to a string.
    pub fn get_value(&self) -> Result<Option<Vec<u8>>, Error> {
        let filtered: Vec<&Value> = self
            .value
            .values()
            .filter(|v| !matches!(v, Value::Null | Value::Bool(false)))
            .collect();
        if filtered.is_empty() {
            return Ok(None);
        }
        let printed = php::implode(
            &self.separator,
            filtered
                .into_iter()
                .filter(|v| !matches!(v, Value::Bool(true))),
        )?;
        Ok(Some(php::trim(&printed, TRIM).to_vec()))
    }

    fn call(&self, method: &str, arguments: &[Value]) -> Result<Value, Error> {
        match method.to_ascii_lowercase().as_str() {
            "getvalue" => Ok(string_or_null(self.get_value()?)),
            "mergeinto" => self.merge_into(&first(arguments)),
            "appendfrom" => self.append_from(&first(arguments)),
            _ => Err(Error::exception(
                "Error",
                format!("Call to undefined method {SEPARATED_TOKEN_LIST}::{method}()"),
            )),
        }
    }
}

impl PhpObject for SeparatedTokenList {
    fn class(&self) -> &str {
        SEPARATED_TOKEN_LIST
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        [ATTRIBUTE_VALUE_INTERFACE, MERGEABLE_INTERFACE]
            .iter()
            .any(|c| c.eq_ignore_ascii_case(class))
    }

    fn methods(&self) -> Vec<String> {
        ["__construct", "mergeInto", "appendFrom", "getValue"]
            .map(str::to_owned)
            .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if name.eq_ignore_ascii_case("__construct") {
            return None;
        }
        Some(self.call(name, arguments).map_err(|e| to_thrown(&e)))
    }
}

/// `InlineStyle`: CSS declarations for the `style` attribute, by property
/// name (a later one replaces an earlier one) or as numbered declarations.
#[derive(Debug, Clone)]
pub struct InlineStyle {
    value: PhpArray,
}

impl InlineStyle {
    /// `new InlineStyle($value)`.
    ///
    /// # Errors
    ///
    /// Upstream's `RuntimeError` for a value that is not iterable.
    pub fn new(value: &Value) -> Result<Self, Error> {
        if !is_iterable(value) {
            return Err(runtime_error(
                "InlineStyle can only be created from iterable values.",
            ));
        }
        Ok(Self {
            value: spread(&[value])?,
        })
    }

    /// The declarations.
    pub const fn declarations(&self) -> &PhpArray {
        &self.value
    }

    /// `mergeInto($previous)`.
    ///
    /// # Errors
    ///
    /// Upstream's `RuntimeError` for a previous value that cannot be merged.
    pub fn merge_into(&self, previous: &Value) -> Result<Value, Error> {
        if let Value::Object(o) = previous
            && let Some(previous) = o.downcast_ref::<Self>()
        {
            return Ok(Self::with(spread(&[
                &Value::Array(previous.value.clone()),
                &Value::Array(self.value.clone()),
            ])?));
        }
        if is_iterable(previous) {
            return Ok(Self::with(spread(&[
                previous,
                &Value::Array(self.value.clone()),
            ])?));
        }
        Err(runtime_error(
            "Attributes using InlineStyle can only be merged with iterables or other InlineStyle instances.",
        ))
    }

    /// `appendFrom($newValue)`.
    ///
    /// # Errors
    ///
    /// Upstream's `RuntimeError` for a value that is not iterable.
    pub fn append_from(&self, new_value: &Value) -> Result<Value, Error> {
        if !is_iterable(new_value) {
            return Err(runtime_error(
                "Only iterable values can be appended to InlineStyle.",
            ));
        }
        Ok(Self::with(spread(&[
            &Value::Array(self.value.clone()),
            new_value,
        ])?))
    }

    fn with(value: PhpArray) -> Value {
        Value::new_object(Self { value })
    }

    /// `getValue()`: `name: value; ` for each named declaration, the
    /// declaration itself for a numbered one; `null`, `false`, `true`, `''`
    /// and `[]` values are skipped. `None` when nothing (or `"0"`) is left.
    ///
    /// # Errors
    ///
    /// A value that cannot be converted to a string.
    pub fn get_value(&self) -> Result<Option<Vec<u8>>, Error> {
        let mut style = Vec::new();
        for (name, value) in self.value.iter() {
            let skip = match value {
                Value::Null | Value::Bool(_) => true,
                Value::String(s) => s.is_empty(),
                Value::Array(a) => a.is_empty(),
                _ => false,
            };
            if skip {
                continue;
            }
            let name = name.bytes();
            if numeric::is_numeric(&name) {
                style.extend_from_slice(php::trim(&php::string(value)?, b"; "));
            } else {
                style.extend_from_slice(&name);
                style.extend_from_slice(b": ");
                style.extend_from_slice(&php::string(value)?);
            }
            style.extend_from_slice(b"; ");
        }
        let style = php::trim(&style, TRIM);
        Ok((!style.is_empty() && style != b"0").then(|| style.to_vec()))
    }

    fn call(&self, method: &str, arguments: &[Value]) -> Result<Value, Error> {
        match method.to_ascii_lowercase().as_str() {
            "getvalue" => Ok(string_or_null(self.get_value()?)),
            "mergeinto" => self.merge_into(&first(arguments)),
            "appendfrom" => self.append_from(&first(arguments)),
            _ => Err(Error::exception(
                "Error",
                format!("Call to undefined method {INLINE_STYLE}::{method}()"),
            )),
        }
    }
}

impl PhpObject for InlineStyle {
    fn class(&self) -> &str {
        INLINE_STYLE
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        [MERGEABLE_INTERFACE, ATTRIBUTE_VALUE_INTERFACE]
            .iter()
            .any(|c| c.eq_ignore_ascii_case(class))
    }

    fn methods(&self) -> Vec<String> {
        ["__construct", "mergeInto", "appendFrom", "getValue"]
            .map(str::to_owned)
            .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if name.eq_ignore_ascii_case("__construct") {
            return None;
        }
        Some(self.call(name, arguments).map_err(|e| to_thrown(&e)))
    }
}
