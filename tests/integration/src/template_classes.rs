//! Port of the test classes of tests/TemplateTest.php, as `php_value`
//! objects.
//!
//! They serve `tests/template_attribute_test.rs`. A class's public properties are
//! its [`PhpObject::properties`]; protected and private members are left
//! out, as they are invisible to `getAttribute()`. PHP's magic
//! `__isset()`/`__get()` are [`PhpObject::property`].
//!
//! Upstream: twig/twig tests/TemplateTest.php

#![expect(
    clippy::disallowed_types,
    reason = "php-value's Object is Arc<dyn PhpObject>: PHP object handles are shared"
)]

use std::ptr;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::object::{ArrayIterator, ArrayObject};
use php2rs_compatibility_tools::value::value::{PhpObject, Thrown, Value};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString};

fn s(text: &str) -> Value {
    Value::String(PhpString::from(text.as_bytes().to_vec()))
}

fn array(entries: &[(&str, Value)]) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in entries {
        array.insert(
            Key::from_value(&s(key)).unwrap_or(Key::Int(0)),
            value.clone(),
        );
    }
    array
}

/// `array_key_exists($offset, $array)`; an object or array offset is no
/// key.
fn key_of(offset: &Value) -> Option<Key> {
    Key::from_value(offset)
}

fn is(class: &str, names: &[&str]) -> bool {
    names.contains(&class.trim_start_matches('\\'))
}

fn methods(names: &[&str]) -> Vec<String> {
    names.iter().map(|&n| n.to_owned()).collect()
}

/// The `$attributes` of `TemplateArrayAccessObject`: `'defined' =>
/// 'defined', 'zero' => 0, 'null' => null, '1' => 1, 'bar' => true, ...`.
fn attributes(with_defined: bool) -> PhpArray {
    let mut entries = Vec::new();
    if with_defined {
        entries.push(("defined", s("defined")));
    }
    entries.extend([
        ("zero", Value::Int(0)),
        ("null", Value::Null),
        ("1", Value::Int(1)),
        ("bar", Value::Bool(true)),
        ("foo", Value::Bool(true)),
        ("baz", s("baz")),
        ("baf", s("baf")),
        ("09", s("09")),
        ("+4", s("+4")),
    ]);
    array(&entries)
}

/// `Twig\Tests\TemplateArrayAccessObject`: `ArrayAccess` over its public
/// `$attributes` (`offsetGet()` gives null for a missing key).
#[derive(Debug, Clone)]
pub struct TemplateArrayAccessObject {
    attributes: PhpArray,
}

impl Default for TemplateArrayAccessObject {
    fn default() -> Self {
        Self {
            attributes: attributes(true),
        }
    }
}

impl PhpObject for TemplateArrayAccessObject {
    fn class(&self) -> &'static str {
        "Twig\\Tests\\TemplateArrayAccessObject"
    }

    fn properties(&self) -> PhpArray {
        array(&[("attributes", Value::Array(self.attributes.clone()))])
    }

    fn instance_of(&self, class: &str) -> bool {
        is(class, &["ArrayAccess"])
    }

    fn methods(&self) -> Vec<String> {
        methods(&["offsetExists", "offsetGet", "offsetSet", "offsetUnset"])
    }

    fn offset_get(&self, offset: &Value) -> Option<Result<Value, Thrown>> {
        Some(Ok(key_of(offset)
            .and_then(|k| self.attributes.get(&k).cloned())
            .unwrap_or(Value::Null)))
    }

    fn offset_exists(&self, offset: &Value) -> Option<Result<bool, Thrown>> {
        Some(Ok(
            key_of(offset).is_some_and(|k| self.attributes.contains_key(&k))
        ))
    }
}

/// `Twig\Tests\TemplateMagicPropertyObject`: the public `$defined`, and
/// `__isset()`/`__get()` over `$attributes`.
#[derive(Debug, Clone)]
pub struct TemplateMagicPropertyObject {
    attributes: PhpArray,
}

impl Default for TemplateMagicPropertyObject {
    fn default() -> Self {
        Self {
            attributes: attributes(false),
        }
    }
}

impl PhpObject for TemplateMagicPropertyObject {
    fn class(&self) -> &'static str {
        "Twig\\Tests\\TemplateMagicPropertyObject"
    }

    fn properties(&self) -> PhpArray {
        array(&[
            ("defined", s("defined")),
            ("attributes", Value::Array(self.attributes.clone())),
        ])
    }

    fn methods(&self) -> Vec<String> {
        methods(&["__isset", "__get"])
    }

    fn property(&self, name: &[u8]) -> Option<Value> {
        let key = Key::from_bytes(name);
        self.properties()
            .get(&key)
            .or_else(|| self.attributes.get(&key))
            .cloned()
    }
}

/// `Twig\Tests\TemplateMagicPropertyObjectWithException`: `__isset()`
/// throws.
#[derive(Debug, Clone, Default)]
pub struct TemplateMagicPropertyObjectWithException;

impl PhpObject for TemplateMagicPropertyObjectWithException {
    fn class(&self) -> &'static str {
        "Twig\\Tests\\TemplateMagicPropertyObjectWithException"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        methods(&["__isset"])
    }

    fn try_property(&self, _name: &[u8]) -> Result<Option<Value>, Thrown> {
        Err(Thrown::new(
            "Exception",
            PhpString::from(b"Hey! Don't try to isset me!".to_vec()),
            0,
        ))
    }
}

/// The public properties of `Twig\Tests\TemplatePropertyObject`.
fn property_object_properties() -> PhpArray {
    array(&[
        ("defined", s("defined")),
        ("zero", Value::Int(0)),
        ("null", Value::Null),
        ("bar", Value::Bool(true)),
        ("foo", Value::Bool(true)),
        ("baz", s("baz")),
        ("baf", s("baf")),
    ])
}

/// `Twig\Tests\TemplatePropertyObject`.
#[derive(Debug, Clone, Default)]
pub struct TemplatePropertyObject;

impl TemplatePropertyObject {
    pub const CLASS: &'static str = "Twig\\Tests\\TemplatePropertyObject";
}

impl PhpObject for TemplatePropertyObject {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        property_object_properties()
    }
}

/// `Twig\Tests\TemplatePropertyObjectAndIterator`: a
/// `TemplatePropertyObject` and an `IteratorAggregate` of `['foo', 'bar']`.
#[derive(Debug, Clone, Default)]
pub struct TemplatePropertyObjectAndIterator;

impl PhpObject for TemplatePropertyObjectAndIterator {
    fn class(&self) -> &'static str {
        "Twig\\Tests\\TemplatePropertyObjectAndIterator"
    }

    fn properties(&self) -> PhpArray {
        property_object_properties()
    }

    fn instance_of(&self, class: &str) -> bool {
        is(
            class,
            &[
                TemplatePropertyObject::CLASS,
                "IteratorAggregate",
                "Traversable",
            ],
        )
    }

    fn methods(&self) -> Vec<String> {
        methods(&["getIterator"])
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        name.eq_ignore_ascii_case("getIterator").then(|| {
            Ok(Value::Object(Arc::new(ArrayIterator::new(array(&[
                ("0", s("foo")),
                ("1", s("bar")),
            ])))))
        })
    }

    fn traverse(&self) -> Option<Result<Vec<(Value, Value)>, Thrown>> {
        Some(Ok(vec![
            (Value::Int(0), s("foo")),
            (Value::Int(1), s("bar")),
        ]))
    }
}

/// `Twig\Tests\TemplatePropertyObjectAndArrayAccess`: a
/// `TemplatePropertyObject` and an `ArrayAccess` over its private `$data`
/// (`offsetGet()` gives `'n/a'` for a missing key).
#[derive(Debug, Clone)]
pub struct TemplatePropertyObjectAndArrayAccess {
    data: PhpArray,
}

impl Default for TemplatePropertyObjectAndArrayAccess {
    fn default() -> Self {
        Self {
            data: property_object_properties(),
        }
    }
}

impl PhpObject for TemplatePropertyObjectAndArrayAccess {
    fn class(&self) -> &'static str {
        "Twig\\Tests\\TemplatePropertyObjectAndArrayAccess"
    }

    fn properties(&self) -> PhpArray {
        property_object_properties()
    }

    fn instance_of(&self, class: &str) -> bool {
        is(class, &[TemplatePropertyObject::CLASS, "ArrayAccess"])
    }

    fn methods(&self) -> Vec<String> {
        methods(&["offsetExists", "offsetGet", "offsetSet", "offsetUnset"])
    }

    fn offset_get(&self, offset: &Value) -> Option<Result<Value, Thrown>> {
        Some(Ok(key_of(offset)
            .and_then(|k| self.data.get(&k).cloned())
            .unwrap_or_else(|| s("n/a"))))
    }

    fn offset_exists(&self, offset: &Value) -> Option<Result<bool, Thrown>> {
        Some(Ok(
            key_of(offset).is_some_and(|k| self.data.contains_key(&k))
        ))
    }
}

/// `Twig\Tests\TemplatePropertyObjectDefinedWithUndefinedValue`: the
/// public `$foo` is null.
#[derive(Debug, Clone, Default)]
pub struct TemplatePropertyObjectDefinedWithUndefinedValue;

impl PhpObject for TemplatePropertyObjectDefinedWithUndefinedValue {
    fn class(&self) -> &'static str {
        "Twig\\Tests\\TemplatePropertyObjectDefinedWithUndefinedValue"
    }

    fn properties(&self) -> PhpArray {
        array(&[("foo", Value::Null)])
    }
}

/// `Twig\Tests\TemplateMethodObject` (the protected `getProtected()` is
/// not callable from outside).
#[derive(Debug, Clone, Default)]
pub struct TemplateMethodObject;

impl PhpObject for TemplateMethodObject {
    fn class(&self) -> &'static str {
        "Twig\\Tests\\TemplateMethodObject"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        methods(&[
            "getDefined",
            "get1",
            "get09",
            "getZero",
            "getNull",
            "isBar",
            "hasFoo",
            "hasBaz",
            "isBaz",
            "getBaz",
            "baz",
            "hasBaf",
            "isBaf",
            "getStatic",
        ])
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let value = match name.to_ascii_lowercase().as_str() {
            "getdefined" => s("defined"),
            "get1" => Value::Int(1),
            "get09" => s("09"),
            "getzero" => Value::Int(0),
            "getnull" => Value::Null,
            "isbar" | "hasfoo" => Value::Bool(true),
            "hasbaz" | "hasbaf" => s("should never be returned (has)"),
            "isbaz" => s("should never be returned (is)"),
            "getbaz" => s("Baz"),
            "baz" => s("baz"),
            "isbaf" => s("baf"),
            "getstatic" => s("static"),
            _ => return None,
        };
        Some(Ok(value))
    }
}

/// `Twig\Tests\TemplateGetIsMethods`: `get()` and `is()` return nothing.
#[derive(Debug, Clone, Default)]
pub struct TemplateGetIsMethods;

impl PhpObject for TemplateGetIsMethods {
    fn class(&self) -> &'static str {
        "Twig\\Tests\\TemplateGetIsMethods"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        methods(&["get", "is"])
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        matches!(name.to_ascii_lowercase().as_str(), "get" | "is").then_some(Ok(Value::Null))
    }
}

/// `Twig\Tests\TemplateMethodAndPropObject`: the private `$a`, `$c` and
/// `getC()` are invisible.
#[derive(Debug, Clone, Default)]
pub struct TemplateMethodAndPropObject;

impl PhpObject for TemplateMethodAndPropObject {
    fn class(&self) -> &'static str {
        "Twig\\Tests\\TemplateMethodAndPropObject"
    }

    fn properties(&self) -> PhpArray {
        array(&[("b", s("b_prop"))])
    }

    fn methods(&self) -> Vec<String> {
        methods(&["getA", "getB"])
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        match name.to_ascii_lowercase().as_str() {
            "geta" => Some(Ok(s("a"))),
            "getb" => Some(Ok(s("b"))),
            _ => None,
        }
    }
}

/// `Twig\Tests\TemplateArrayAccess`: the public `$vars`, and an
/// `ArrayAccess` over its private `$children` (empty: the tests never
/// set an offset).
#[derive(Debug, Clone, Default)]
pub struct TemplateArrayAccess {
    children: PhpArray,
}

impl PhpObject for TemplateArrayAccess {
    fn class(&self) -> &'static str {
        "Twig\\Tests\\TemplateArrayAccess"
    }

    fn properties(&self) -> PhpArray {
        array(&[("vars", Value::Array(array(&[("foo", s("bar"))])))])
    }

    fn instance_of(&self, class: &str) -> bool {
        is(class, &["ArrayAccess"])
    }

    fn methods(&self) -> Vec<String> {
        methods(&["offsetExists", "offsetGet", "offsetSet", "offsetUnset"])
    }

    fn offset_get(&self, offset: &Value) -> Option<Result<Value, Thrown>> {
        Some(Ok(key_of(offset)
            .and_then(|k| self.children.get(&k).cloned())
            .unwrap_or(Value::Null)))
    }

    fn offset_exists(&self, offset: &Value) -> Option<Result<bool, Thrown>> {
        Some(Ok(
            key_of(offset).is_some_and(|k| self.children.contains_key(&k))
        ))
    }
}

/// `Twig\Tests\TemplateMagicMethodObject`: `__call()` gives
/// `'__call_'.$method`.
#[derive(Debug, Clone, Default)]
pub struct TemplateMagicMethodObject;

impl PhpObject for TemplateMagicMethodObject {
    fn class(&self) -> &'static str {
        "Twig\\Tests\\TemplateMagicMethodObject"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        methods(&["__call"])
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(Ok(s(&format!("__call_{name}"))))
    }
}

/// `Twig\Tests\TemplateMagicMethodExceptionObject`: `__call()` throws a
/// `BadMethodCallException`.
#[derive(Debug, Clone, Default)]
pub struct TemplateMagicMethodExceptionObject;

impl PhpObject for TemplateMagicMethodExceptionObject {
    fn class(&self) -> &'static str {
        "Twig\\Tests\\TemplateMagicMethodExceptionObject"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        methods(&["__call"])
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(Err(Thrown::new(
            "BadMethodCallException",
            PhpString::from(format!("Unknown method \"{name}\".").into_bytes()),
            0,
        )))
    }
}

/// Whether `a` and `b` are the same PHP object (`===`).
fn same_object(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Object(a), Value::Object(b)) => ptr::addr_eq(Arc::as_ptr(a), Arc::as_ptr(b)),
        _ => false,
    }
}

/// `Twig\Tests\TemplateStringableKey`: `__toString()` gives `'string'` and
/// counts its calls.
#[derive(Debug, Default)]
pub struct TemplateStringableKey {
    to_string_calls: AtomicI64,
}

impl TemplateStringableKey {
    /// `$key->toStringCalls`.
    pub fn to_string_calls(&self) -> i64 {
        self.to_string_calls.load(Ordering::SeqCst)
    }

    fn to_string(&self) -> PhpString {
        self.to_string_calls.fetch_add(1, Ordering::SeqCst);
        PhpString::from(b"string".to_vec())
    }
}

impl PhpObject for TemplateStringableKey {
    fn class(&self) -> &'static str {
        "Twig\\Tests\\TemplateStringableKey"
    }

    fn properties(&self) -> PhpArray {
        array(&[("toStringCalls", Value::Int(self.to_string_calls()))])
    }

    fn instance_of(&self, class: &str) -> bool {
        is(class, &["Stringable"])
    }

    fn is_stringable(&self) -> bool {
        true
    }

    fn methods(&self) -> Vec<String> {
        methods(&["__toString"])
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        name.eq_ignore_ascii_case("__toString")
            .then(|| Ok(Value::String(self.to_string())))
    }

    fn to_php_string(&self) -> Option<PhpString> {
        Some(self.to_string())
    }
}

/// `Twig\Tests\TemplateTrackingArrayAccess`: records the offsets given to
/// `offsetExists()` and `offsetGet()`; the key it holds exists, and an
/// object offset throws a `TypeError` when it rejects them.
#[derive(Debug)]
pub struct TemplateTrackingArrayAccess {
    key: Value,
    reject_object_offset: bool,
    offset_exists_calls: Mutex<Vec<Value>>,
    offset_get_calls: Mutex<Vec<Value>>,
    offset_exists_error: Mutex<Option<Thrown>>,
}

impl TemplateTrackingArrayAccess {
    pub fn new(key: Value, reject_object_offset: bool) -> Self {
        Self {
            key,
            reject_object_offset,
            offset_exists_calls: Mutex::default(),
            offset_get_calls: Mutex::default(),
            offset_exists_error: Mutex::default(),
        }
    }

    /// `$data->offsetExistsCalls`.
    pub fn offset_exists_calls(&self) -> Vec<Value> {
        self.offset_exists_calls
            .lock()
            .map_or_else(|_| Vec::new(), |c| c.clone())
    }

    /// `$data->offsetGetCalls`.
    pub fn offset_get_calls(&self) -> Vec<Value> {
        self.offset_get_calls
            .lock()
            .map_or_else(|_| Vec::new(), |c| c.clone())
    }

    /// `$data->offsetExistsError`.
    pub fn offset_exists_error(&self) -> Option<Thrown> {
        self.offset_exists_error.lock().ok().and_then(|e| e.clone())
    }

    /// Whether `offset` is the key this object holds (`$this->key ===
    /// $offset`).
    pub fn is_key(&self, offset: &Value) -> bool {
        same_object(&self.key, offset)
    }
}

impl PhpObject for TemplateTrackingArrayAccess {
    fn class(&self) -> &'static str {
        "Twig\\Tests\\TemplateTrackingArrayAccess"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        is(class, &["ArrayAccess"])
    }

    fn methods(&self) -> Vec<String> {
        methods(&[
            "__construct",
            "offsetExists",
            "offsetGet",
            "offsetSet",
            "offsetUnset",
        ])
    }

    fn offset_exists(&self, offset: &Value) -> Option<Result<bool, Thrown>> {
        if let Ok(mut calls) = self.offset_exists_calls.lock() {
            calls.push(offset.clone());
        }
        if self.reject_object_offset && matches!(offset, Value::Object(_)) {
            let error = Thrown::new(
                "TypeError",
                PhpString::from(b"Object offsets are not supported.".to_vec()),
                0,
            );
            if let Ok(mut slot) = self.offset_exists_error.lock() {
                *slot = Some(error.clone());
            }
            return Some(Err(error));
        }
        Some(Ok(self.is_key(offset)))
    }

    fn offset_get(&self, offset: &Value) -> Option<Result<Value, Thrown>> {
        if let Ok(mut calls) = self.offset_get_calls.lock() {
            calls.push(offset.clone());
        }
        Some(Ok(s("value")))
    }
}

/// `\SplObjectStorage`, as an `ArrayAccess` keyed by object identity.
#[derive(Debug, Default)]
pub struct SplObjectStorage {
    entries: Vec<(Value, Value)>,
}

impl SplObjectStorage {
    /// `$storage[$object] = $value`.
    pub fn set(&mut self, object: Value, value: Value) {
        if let Some(entry) = self
            .entries
            .iter_mut()
            .find(|(o, _)| same_object(o, &object))
        {
            entry.1 = value;
        } else {
            self.entries.push((object, value));
        }
    }
}

impl PhpObject for SplObjectStorage {
    fn class(&self) -> &'static str {
        "SplObjectStorage"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        is(
            class,
            &[
                "ArrayAccess",
                "Countable",
                "Iterator",
                "Traversable",
                "Serializable",
            ],
        )
    }

    fn offset_exists(&self, offset: &Value) -> Option<Result<bool, Thrown>> {
        Some(Ok(self.entries.iter().any(|(o, _)| same_object(o, offset))))
    }

    fn offset_get(&self, offset: &Value) -> Option<Result<Value, Thrown>> {
        Some(
            self.entries
                .iter()
                .find(|(o, _)| same_object(o, offset))
                .map(|(_, v)| v.clone())
                .ok_or_else(|| {
                    Thrown::new(
                        "UnexpectedValueException",
                        PhpString::from(b"Object not found".to_vec()),
                        0,
                    )
                }),
        )
    }

    fn php_count(&self) -> Option<Result<i64, Thrown>> {
        Some(Ok(i64::try_from(self.entries.len()).unwrap_or(i64::MAX)))
    }
}

/// A class that extends `\ArrayObject` or `\ArrayIterator` without
/// changing it: `\RecursiveArrayIterator`,
/// `Twig\Tests\TemplateArrayObjectSubclass` and
/// `Twig\Tests\TemplateArrayIteratorSubclass`.
#[derive(Debug)]
pub struct ArraySubclass {
    class: &'static str,
    parents: &'static [&'static str],
    inner: Arc<dyn PhpObject>,
}

impl ArraySubclass {
    fn new(
        class: &'static str,
        parents: &'static [&'static str],
        inner: Arc<dyn PhpObject>,
    ) -> Self {
        Self {
            class,
            parents,
            inner,
        }
    }

    /// `new \RecursiveArrayIterator($storage)`.
    pub fn recursive_array_iterator(storage: PhpArray) -> Self {
        Self::new(
            "RecursiveArrayIterator",
            &["ArrayIterator", "RecursiveIterator"],
            Arc::new(ArrayIterator::new(storage)),
        )
    }

    /// `new TemplateArrayObjectSubclass($storage)`.
    pub fn array_object_subclass(storage: PhpArray) -> Self {
        Self::new(
            "Twig\\Tests\\TemplateArrayObjectSubclass",
            &["ArrayObject"],
            Arc::new(ArrayObject::new(storage)),
        )
    }

    /// `new TemplateArrayIteratorSubclass($storage)`.
    pub fn array_iterator_subclass(storage: PhpArray) -> Self {
        Self::new(
            "Twig\\Tests\\TemplateArrayIteratorSubclass",
            &["ArrayIterator"],
            Arc::new(ArrayIterator::new(storage)),
        )
    }

    fn inner(&self) -> &dyn PhpObject {
        &*self.inner
    }
}

impl PhpObject for ArraySubclass {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        self.inner().properties()
    }

    fn instance_of(&self, class: &str) -> bool {
        is(class, self.parents) || self.inner().instance_of(class)
    }

    fn methods(&self) -> Vec<String> {
        self.inner().methods()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        self.inner().call_method(name, arguments)
    }

    fn property(&self, name: &[u8]) -> Option<Value> {
        self.inner().property(name)
    }

    fn offset_get(&self, offset: &Value) -> Option<Result<Value, Thrown>> {
        self.inner().offset_get(offset)
    }

    fn offset_exists(&self, offset: &Value) -> Option<Result<bool, Thrown>> {
        self.inner().offset_exists(offset)
    }

    fn php_count(&self) -> Option<Result<i64, Thrown>> {
        self.inner().php_count()
    }

    fn traverse(&self) -> Option<Result<Vec<(Value, Value)>, Thrown>> {
        self.inner().traverse()
    }
}
