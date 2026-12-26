//! Port of `Twig\Runtime\SandboxBridgeRuntime::render()` as a template
//! callable: `render_sandboxed(name, context)` (the compiler drops the
//! `output_strategy` argument).
//!
//! Upstream: twig/twig src/Runtime/SandboxBridgeRuntime.php

use php2rs_compatibility_tools::value::{PhpString, Value};

use super::{Call, R};
use crate::error::Error;
use crate::extension::sandbox_bridge::{RUNTIME_CLASS, SandboxBridgeRuntime};

/// `$env->getRuntime(SandboxBridgeRuntime::class)->render($name, $context)`.
#[allow(
    clippy::needless_pass_by_value,
    reason = "the runtime functions share one signature"
)]
pub fn render(call: &Call<'_>, args: Vec<Value>) -> R {
    let name = match args.first() {
        Some(Value::String(s)) => s.clone(),
        Some(value @ (Value::Int(_) | Value::Float(_) | Value::Bool(_))) => {
            super::to_php_string(value)?
        }
        other => return Err(type_error(1, "$name", "string", other)),
    };
    let context = match args.get(1) {
        Some(Value::Array(context)) => context.clone(),
        other => return Err(type_error(2, "$context", "array", other)),
    };
    let runtime = call.env.runtime_of::<SandboxBridgeRuntime>(RUNTIME_CLASS)?;
    let output = runtime.render(name.as_bytes(), context)?;
    Ok(Value::String(PhpString::from(output)))
}

/// PHP's `TypeError` for an argument of `render()`.
fn type_error(position: usize, name: &str, expected: &str, given: Option<&Value>) -> Error {
    let message = given.map_or_else(
        || format!("Too few arguments to function {RUNTIME_CLASS}::render(), {} passed and exactly 2 expected", position - 1),
        |value| {
            format!(
                "{RUNTIME_CLASS}::render(): Argument #{position} ({name}) must be of type {expected}, {} given",
                value.debug_type()
            )
        },
    );
    Error::exception(
        if given.is_some() {
            "TypeError"
        } else {
            "ArgumentCountError"
        },
        message,
    )
}
