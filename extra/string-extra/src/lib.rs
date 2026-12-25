//! Port of twig/string-extra: the `u`, `slug`, `plural` and `singular`
//! filters, on symfony/string's port in php2rust/symfony--symfony-rs.
//!
//! Upstream: none

pub mod callables;
pub mod extension;
pub mod methods;
pub mod php;
pub mod runtime;
pub mod string_object;

pub use extension::StringExtension;
pub use string_object::{Str, StringObject};
