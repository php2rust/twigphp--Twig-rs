//! The runtime of the functions of
//! [`crate::extension_api_extension::ExtensionApiExtension`].
//!
//! Upstream: none

use php_value::Value;
use twig::runtime::{Call, R};
use twig::template;

/// `backtrace()`: the templates on the call stack, innermost first.
///
/// Each one is `name#index` (`0` for a template of its own), each one once where it
/// is there two or more times in a row. The PHP function
/// (`oracle/recorders/twig_extension_api.php`) reads
/// `debug_backtrace()`.
#[expect(clippy::unnecessary_wraps, reason = "the signature of a Twig function")]
pub fn backtrace(_call: &Call<'_>, _arguments: Vec<Value>) -> R {
    let mut frames: Vec<String> = Vec::new();
    for template in template::backtrace() {
        let frame = format!(
            "{}#{}",
            String::from_utf8_lossy(template.name()),
            template.index().unwrap_or(0)
        );
        if frames.last() != Some(&frame) {
            frames.push(frame);
        }
    }
    Ok(Value::from(frames.join(" ").as_str()))
}
