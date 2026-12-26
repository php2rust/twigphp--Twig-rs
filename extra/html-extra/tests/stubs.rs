//! The test classes of Tests/HtmlAttrTest.php and
//! Tests/HtmlAttrMergeTest.php (`StringableStub`,
//! `StringableTraversableStub`, `StringableJsonSerializableStub`,
//! `AttributeValueStub`, `MergeableStub`) as PHP objects. Their
//! properties are their private ones, as the recorder writes them.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Thrown, Value};
use twig::runtime::to_php_string;
use twig_html_extra::html_attr::{ATTRIBUTE_VALUE_INTERFACE, MERGEABLE_INTERFACE};

fn value_property(value: &Value) -> PhpArray {
    let mut properties = PhpArray::new();
    properties.insert("value", value.clone());
    properties
}

fn string(value: &Value) -> Vec<u8> {
    to_php_string(value).map_or_else(|_| Vec::new(), |s| s.as_bytes().to_vec())
}

fn is(class: &str, names: &[&str]) -> bool {
    let class = class.trim_start_matches('\\');
    names.iter().any(|n| n.eq_ignore_ascii_case(class))
}

/// `StringableStub`.
#[derive(Debug)]
pub struct StringableStub(pub Value);

impl PhpObject for StringableStub {
    fn class(&self) -> &'static str {
        "Twig\\Extra\\Html\\Tests\\StringableStub"
    }

    fn properties(&self) -> PhpArray {
        value_property(&self.0)
    }

    fn to_php_string(&self) -> Option<PhpString> {
        Some(PhpString::from(string(&self.0)))
    }

    fn instance_of(&self, class: &str) -> bool {
        is(class, &["Stringable"])
    }
}

/// `StringableTraversableStub`.
#[derive(Debug)]
pub struct StringableTraversableStub;

impl PhpObject for StringableTraversableStub {
    fn class(&self) -> &'static str {
        "Twig\\Extra\\Html\\Tests\\StringableTraversableStub"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn to_php_string(&self) -> Option<PhpString> {
        Some(PhpString::from("from-toString"))
    }

    fn instance_of(&self, class: &str) -> bool {
        is(class, &["Stringable", "IteratorAggregate", "Traversable"])
    }

    fn traverse(&self) -> Option<Result<Vec<(Value, Value)>, Thrown>> {
        Some(Ok(vec![
            (Value::Int(0), Value::from("a")),
            (Value::Int(1), Value::from("b")),
        ]))
    }
}

/// `StringableJsonSerializableStub`.
#[derive(Debug)]
pub struct StringableJsonSerializableStub(pub Value);

impl PhpObject for StringableJsonSerializableStub {
    fn class(&self) -> &'static str {
        "Twig\\Extra\\Html\\Tests\\StringableJsonSerializableStub"
    }

    fn properties(&self) -> PhpArray {
        value_property(&self.0)
    }

    fn to_php_string(&self) -> Option<PhpString> {
        Some(PhpString::from(string(&self.0)))
    }

    fn json_serialize(&self) -> Option<Result<Value, Thrown>> {
        Some(Ok(Value::Array(value_property(&self.0))))
    }

    fn instance_of(&self, class: &str) -> bool {
        is(class, &["Stringable", "JsonSerializable"])
    }
}

/// `AttributeValueStub`.
#[derive(Debug)]
pub struct AttributeValueStub(pub Value);

impl PhpObject for AttributeValueStub {
    fn class(&self) -> &'static str {
        "Twig\\Extra\\Html\\Tests\\AttributeValueStub"
    }

    fn properties(&self) -> PhpArray {
        value_property(&self.0)
    }

    fn instance_of(&self, class: &str) -> bool {
        is(class, &[ATTRIBUTE_VALUE_INTERFACE])
    }

    fn methods(&self) -> Vec<String> {
        vec!["__construct".to_owned(), "getValue".to_owned()]
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        name.eq_ignore_ascii_case("getValue")
            .then(|| Ok(self.0.clone()))
    }
}

/// `MergeableStub`.
#[derive(Debug)]
pub struct MergeableStub(pub Value);

impl MergeableStub {
    fn of(value: &Value) -> Option<&Self> {
        match value {
            Value::Object(o) => o.downcast_ref::<Self>(),
            _ => None,
        }
    }
}

impl PhpObject for MergeableStub {
    fn class(&self) -> &'static str {
        "Twig\\Extra\\Html\\Tests\\MergeableStub"
    }

    fn properties(&self) -> PhpArray {
        value_property(&self.0)
    }

    fn to_php_string(&self) -> Option<PhpString> {
        Some(PhpString::from(string(&self.0)))
    }

    fn instance_of(&self, class: &str) -> bool {
        is(class, &[MERGEABLE_INTERFACE, "Stringable"])
    }

    fn methods(&self) -> Vec<String> {
        ["__construct", "mergeInto", "appendFrom", "__toString"]
            .map(str::to_owned)
            .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let argument = arguments.first().cloned().unwrap_or(Value::Null);
        let mut text = Vec::new();
        if name.eq_ignore_ascii_case("mergeInto") {
            let previous = Self::of(&argument).map_or_else(|| argument.clone(), |p| p.0.clone());
            text.extend_from_slice(b"merged: ");
            text.extend_from_slice(&string(&previous));
            text.extend_from_slice(b" + ");
            text.extend_from_slice(&string(&self.0));
        } else if name.eq_ignore_ascii_case("appendFrom") {
            let new_value = match &argument {
                Value::Array(a) => {
                    let parts: Vec<Vec<u8>> = a.values().map(string).collect();
                    parts.join(&b", "[..])
                }
                other => Self::of(other).map_or_else(|| string(other), |m| string(&m.0)),
            };
            text.extend_from_slice(b"appended: ");
            text.extend_from_slice(&string(&self.0));
            text.extend_from_slice(b" + ");
            text.extend_from_slice(&new_value);
        } else {
            return None;
        }
        Some(Ok(Value::new_object(Self(Value::String(PhpString::from(
            text,
        ))))))
    }
}
