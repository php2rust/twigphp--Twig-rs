//! Port of the runtime of Twig\Extension\DebugExtension.php: `dump()`.
//!
//! Upstream: twig/twig src/Extension/DebugExtension.php

use php2rs_compatibility_tools::value::var_dump::var_dump;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};

use super::{Call, R};
use crate::error::Error;
use crate::template::TemplateWrapper;

/// `DebugExtension::dump($env, $context, ...$vars)`.
///
/// `var_dump()` of the arguments, or of the context without its templates;
/// null when the environment is not in debug mode. An object shows its
/// `debug_info()`, or its properties, and its number, which follows the order
/// of the first dumps and not of the creation. A closure and a generator are
/// refused (a logic error): PHP shows the file and the line that made them.
pub fn dump(call: &Call<'_>, vars: Vec<Value>) -> R {
    if !call.env.is_debug() {
        return Ok(Value::Null);
    }
    let vars = if vars.is_empty() {
        let mut context = PhpArray::new();
        for (key, value) in call.context.iter() {
            if !is_template(value) {
                context.insert(key.clone(), value.clone());
            }
        }
        vec![Value::Array(context)]
    } else {
        vars
    };
    let text = var_dump(&vars).map_err(|e| Error::logic(e.to_string()))?;
    Ok(Value::String(PhpString::from(text)))
}

/// `$value instanceof Template || $value instanceof TemplateWrapper`.
fn is_template(value: &Value) -> bool {
    match value {
        Value::Object(object) => {
            let class = object.class();
            class == TemplateWrapper::CLASS
                || class == "Twig\\Template"
                || class.starts_with("__TwigTemplate_")
        }
        _ => false,
    }
}
