//! Port of twig/string-extra: the `u`, `slug`, `plural` and `singular`
//! filters, on symfony/string's port in php2rust/symfony--symfony-rs, which
//! has the string objects and their methods too.
//!
//! Upstream: none

pub mod callables;
pub mod extension;
pub mod php;
pub mod runtime;

pub use extension::StringExtension;
pub use symfony_string::object::{self as string_object, Str, StringObject, methods};
