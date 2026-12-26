//! Port of Twig\Markup.php: a string that is safe to output as is.
//!
//! Upstream: twig/twig src/Markup.php

#[expect(
    clippy::disallowed_types,
    reason = "shared PHP object handles and template sources (see the items that use it)"
)]
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Thrown, Value};

use crate::runtime::{escaper, string};

/// `Twig\Markup`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Markup {
    content: PhpString,
    charset: PhpString,
    /// The strategies the content is safe for, `all` for all of them.
    safe_strategies: Vec<PhpString>,
}

impl Markup {
    pub const CLASS: &'static str = "Twig\\Markup";

    /// `new Markup($content, $charset)` for a content already cast to a
    /// string.
    pub fn new(content: impl Into<PhpString>, charset: impl Into<PhpString>) -> Self {
        Self {
            content: content.into(),
            charset: charset.into(),
            safe_strategies: vec![PhpString::from("all")],
        }
    }

    /// The third argument of `new Markup($content, $charset,
    /// $safeStrategies)`.
    #[must_use]
    pub fn safe_for(mut self, strategies: &[&str]) -> Self {
        self.safe_strategies = strategies.iter().map(|&s| PhpString::from(s)).collect();
        self
    }

    /// `withContent()`: the same strategies and charset for another
    /// content.
    #[must_use]
    pub fn with_content(&self, content: impl Into<PhpString>) -> Self {
        Self {
            content: content.into(),
            ..self.clone()
        }
    }

    /// `isSafeFor($strategy)`.
    #[must_use]
    pub fn is_safe_for(&self, strategy: &[u8]) -> bool {
        self.safe_strategies
            .iter()
            .any(|declared| escaper::implies(declared.as_bytes(), strategy))
    }

    /// `new Markup(...)` as a value.
    #[expect(
        clippy::disallowed_types,
        reason = "php-value's Object is Arc<dyn PhpObject>: PHP object handles are shared"
    )]
    pub fn value(content: impl Into<PhpString>, charset: impl Into<PhpString>) -> Value {
        Value::Object(Arc::new(Self::new(content, charset)))
    }

    /// `__toString()`.
    #[must_use]
    pub const fn content(&self) -> &PhpString {
        &self.content
    }

    /// `getCharset()`.
    #[must_use]
    pub const fn charset(&self) -> &PhpString {
        &self.charset
    }

    /// `count()`: `mb_strlen($content, $charset)`.
    #[must_use]
    pub fn count(&self) -> i64 {
        string::mb_strlen(self.content.as_bytes(), self.charset.as_bytes())
    }

    /// Whether a value is a `Markup`.
    #[must_use]
    pub fn is(value: &Value) -> bool {
        matches!(value, Value::Object(o) if o.downcast_ref::<Self>().is_some())
    }
}

impl PhpObject for Markup {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn to_php_string(&self) -> Option<PhpString> {
        Some(self.content.clone())
    }

    fn json_serialize(&self) -> Option<Result<Value, Thrown>> {
        Some(Ok(Value::String(self.content.clone())))
    }

    fn instance_of(&self, class: &str) -> bool {
        matches!(
            class.trim_start_matches('\\'),
            "Countable" | "JsonSerializable" | "Stringable"
        )
    }

    fn methods(&self) -> Vec<String> {
        [
            "__construct",
            "__toString",
            "getCharset",
            "count",
            "withContent",
            "isSafeFor",
            "jsonSerialize",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "__tostring" | "jsonserialize" => Value::String(self.content.clone()),
            "getcharset" => Value::String(self.charset.clone()),
            "count" => Value::Int(self.count()),
            "issafefor" => {
                let strategy = arguments.first().and_then(Value::to_php_string);
                Value::Bool(self.is_safe_for(strategy.unwrap_or_default().as_bytes()))
            }
            "withcontent" => {
                let content = arguments.first().and_then(Value::to_php_string);
                Value::new_object(self.with_content(content.unwrap_or_default()))
            }
            _ => return None,
        }))
    }

    fn php_count(&self) -> Option<Result<i64, Thrown>> {
        Some(Ok(self.count()))
    }
}
