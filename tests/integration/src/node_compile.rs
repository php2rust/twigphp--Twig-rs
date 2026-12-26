//! The callables of the node compile tests (`tests/node_compile/`).
//!
//! These are the filters, functions and tests of `FilterTest`,
//! `FunctionTest`, `TestTest` and `GetAttrTest`, as the findings recorder
//! (`oracle/recorders/twig_findings.php`, `NodeCompileExtension`) defines
//! them. Each describes what it received with [`fmt`]; tests add their
//! description to a log that `nc_test_log()` gives and clears.
//!
//! Upstream: none

#![expect(
    clippy::needless_pass_by_value,
    clippy::unnecessary_wraps,
    reason = "template callables: the runtime calls them through a fixed signature"
)]

use std::cell::RefCell;

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::value::{PhpObject, Thrown};
use php2rs_compatibility_tools::value::{PhpArray, Value};
use twig::runtime::sandbox::is_sandboxed;
use twig::runtime::{Call, R, to_php_string};

thread_local! {
    static TEST_LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// `nc_fmt()`: `null`, `true`/`false`, integers bare, strings quoted,
/// arrays as `[key:value,...]`, objects by class.
#[must_use]
pub fn fmt(value: &Value) -> String {
    match value {
        Value::Null => "null".to_owned(),
        Value::Bool(b) => if *b { "true" } else { "false" }.to_owned(),
        Value::Int(i) => i.to_string(),
        Value::Array(a) => fmt_array(a),
        Value::Object(o) => o.class().to_owned(),
        other => format!(
            "\"{}\"",
            to_php_string(other)
                .map_or_else(|_| String::new(), |s| s.to_string_lossy().into_owned())
        ),
    }
}

fn fmt_array(array: &PhpArray) -> String {
    let items: Vec<String> = array
        .iter()
        .map(|(k, v)| {
            let key = match k {
                Key::Int(i) => i.to_string(),
                Key::Str(s) => s.to_string_lossy().into_owned(),
            };
            format!("{key}:{}", fmt(v))
        })
        .collect();
    format!("[{}]", items.join(","))
}

/// `nc_fmt()` of a list.
fn fmt_list(values: &[Value]) -> String {
    fmt_array(&list(values))
}

/// A PHP list of `values`.
fn list(values: &[Value]) -> PhpArray {
    let mut array = PhpArray::new();
    for (i, value) in (0_i64..).zip(values) {
        array.insert(Key::Int(i), value.clone());
    }
    array
}

/// `nc_ctx()`: the keys of the context.
fn ctx(call: &Call<'_>) -> String {
    let keys: Vec<String> = call
        .context
        .iter()
        .map(|(k, _)| match k {
            Key::Int(i) => i.to_string(),
            Key::Str(s) => s.to_string_lossy().into_owned(),
        })
        .collect();
    format!("ctx:{}", keys.join(","))
}

fn sandboxed(call: &Call<'_>) -> &'static str {
    if is_sandboxed(call.env, call.template.source()) {
        "yes"
    } else {
        "no"
    }
}

/// The argument at `index`, or `default` (the PHP parameter's default).
fn arg_or(arguments: &[Value], index: usize, default: Value) -> Value {
    arguments.get(index).cloned().unwrap_or(default)
}

/// `$string, $arg1 = null, $arg2 = null, array $args = []`.
fn barbar_args(arguments: &[Value]) -> String {
    fmt_list(&[
        arg_or(arguments, 0, Value::Null),
        arg_or(arguments, 1, Value::Null),
        arg_or(arguments, 2, Value::Null),
        arg_or(arguments, 3, Value::Array(PhpArray::new())),
    ])
}

fn text(s: String) -> R {
    Ok(Value::from(s))
}

/// The `nc_anonymous` filter and function: `static fn ($s)`.
pub fn anonymous(_call: &Call<'_>, arguments: Vec<Value>) -> R {
    text(format!(
        "anonymous|{}",
        fmt_list(&[arg_or(&arguments, 0, Value::Null)])
    ))
}

/// `nc_filter_env(Environment $env, $string, $arg = 'none')`.
pub fn filter_env(_call: &Call<'_>, arguments: Vec<Value>) -> R {
    text(format!(
        "env|{}",
        fmt_list(&[
            arg_or(&arguments, 0, Value::Null),
            arg_or(&arguments, 1, Value::from("none")),
        ])
    ))
}

/// `nc_filter_barbar(array $context, $string, $arg1 = null, $arg2 = null, array $args = [])`.
pub fn filter_barbar(call: &Call<'_>, arguments: Vec<Value>) -> R {
    text(format!("{}|{}", ctx(call), barbar_args(&arguments)))
}

/// `nc_filter_sandbox(bool $isSandboxed, $string)`.
pub fn filter_sandbox(call: &Call<'_>, arguments: Vec<Value>) -> R {
    text(format!(
        "sandboxed:{}|{}",
        sandboxed(call),
        fmt_list(&[arg_or(&arguments, 0, Value::Null)])
    ))
}

/// `nc_filter_all(string $charset, Environment $env, array $context, bool $isSandboxed, $string)`.
pub fn filter_all(call: &Call<'_>, arguments: Vec<Value>) -> R {
    text(format!(
        "{}|env|{}|sandboxed:{}|{}",
        String::from_utf8_lossy(&call.charset()),
        ctx(call),
        sandboxed(call),
        fmt_list(&[arg_or(&arguments, 0, Value::Null)])
    ))
}

/// `NodeCompileExtension::staticMethod($string)`.
pub fn static_method(_call: &Call<'_>, arguments: Vec<Value>) -> R {
    text(format!(
        "static|{}",
        fmt_list(&[arg_or(&arguments, 0, Value::Null)])
    ))
}

/// `NodeCompileExtension::objectMethod($string)`.
pub fn object_method(_call: &Call<'_>, arguments: Vec<Value>) -> R {
    text(format!(
        "object|{}",
        fmt_list(&[arg_or(&arguments, 0, Value::Null)])
    ))
}

/// The `nc_foobar` filter: `static fn ($s)`.
pub fn foobar(_call: &Call<'_>, arguments: Vec<Value>) -> R {
    text(format!(
        "foobar|{}",
        fmt_list(&[arg_or(&arguments, 0, Value::Null)])
    ))
}

/// `NodeCompileMagic::magicStaticCall`, answered by
/// `NodeCompileParentMagic::__callStatic()`.
pub fn magic_static_call(_call: &Call<'_>, arguments: Vec<Value>) -> R {
    text(format!("magic:magicStaticCall|{}", fmt_list(&arguments)))
}

/// `nc_dummy(...$a)`.
pub fn dummy(_call: &Call<'_>, arguments: Vec<Value>) -> R {
    text(format!("dummy|{}", fmt_list(&arguments)))
}

/// `nc_dummy_env(Environment $env, ...$a)`.
pub fn dummy_env(_call: &Call<'_>, arguments: Vec<Value>) -> R {
    text(format!("env|{}", fmt_list(&arguments)))
}

/// `nc_dummy_ctx(array $context, ...$a)`.
pub fn dummy_ctx(call: &Call<'_>, arguments: Vec<Value>) -> R {
    text(format!("{}|{}", ctx(call), fmt_list(&arguments)))
}

/// `nc_dummy_env_ctx(Environment $env, array $context, ...$a)`.
pub fn dummy_env_ctx(call: &Call<'_>, arguments: Vec<Value>) -> R {
    text(format!("env|{}|{}", ctx(call), fmt_list(&arguments)))
}

/// `nc_function_barbar($arg1 = null, $arg2 = null, array $args = [])`.
pub fn function_barbar(_call: &Call<'_>, arguments: Vec<Value>) -> R {
    text(format!(
        "barbar|{}",
        fmt_list(&[
            arg_or(&arguments, 0, Value::Null),
            arg_or(&arguments, 1, Value::Null),
            arg_or(&arguments, 2, Value::Array(PhpArray::new())),
        ])
    ))
}

/// `nc_object()`: a new [`NodeCompileObject`].
pub fn object(_call: &Call<'_>, _arguments: Vec<Value>) -> R {
    Ok(Value::new_object(NodeCompileObject))
}

/// `nc_test_log()`: the descriptions the tests logged, then clears them.
pub fn test_log(_call: &Call<'_>, _arguments: Vec<Value>) -> R {
    Ok(Value::from(TEST_LOG.with(|l| l.take().join(";"))))
}

fn log(entry: String) {
    TEST_LOG.with(|l| l.borrow_mut().push(entry));
}

/// The `nc_anonymous` test: logs its arguments, `$s === $arg`.
pub fn test_anonymous(_call: &Call<'_>, arguments: Vec<Value>) -> R {
    let s = arg_or(&arguments, 0, Value::Null);
    let other = arg_or(&arguments, 1, Value::Null);
    log(format!(
        "anonymous|{}",
        fmt_list(&[s.clone(), other.clone()])
    ));
    Ok(Value::Bool(s.identical(&other)))
}

/// `nc_test_barbar($string, $arg1 = null, $arg2 = null, array $args = [])`.
pub fn test_barbar(_call: &Call<'_>, arguments: Vec<Value>) -> R {
    log(format!("barbar|{}", barbar_args(&arguments)));
    Ok(Value::Bool(true))
}

/// `NodeCompileObject`: a `prop` property, `bar(...$a)` describing its
/// arguments, `baz()` and `qux()` returning the object, `getCorge()`
/// and `items()`, a generator of `a` and `b` (here their array).
#[derive(Debug, Clone, Copy)]
pub struct NodeCompileObject;

impl PhpObject for NodeCompileObject {
    fn class(&self) -> &'static str {
        "Twig\\Tests\\NodeCompileObject"
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert("prop", Value::from("P"));
        properties
    }

    fn methods(&self) -> Vec<String> {
        ["bar", "baz", "qux", "getCorge", "items"]
            .map(str::to_owned)
            .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "bar" => Value::from(format!("bar|{}", fmt_list(arguments))),
            "baz" | "qux" => Value::new_object(*self),
            "getcorge" => Value::from("corge"),
            // `items(): \Generator { yield 'a'; yield 'b'; }`
            "items" => Value::Array(list(&[Value::from("a"), Value::from("b")])),
            _ => return None,
        }))
    }
}
