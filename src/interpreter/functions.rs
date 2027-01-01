//! The Rust functions behind the filters, functions and tests that an
//! interpreted template can call.
//!
//! A [`crate::TwigCallable`] names its Rust function by its path, which is
//! enough for a compiled template: rustc finds the function. A program
//! cannot find a function by its path when it runs, so the build script
//! writes the list of them ([`crate::compiler::compile_functions`]) and the
//! program gives it to [`add`]. The functions of Twig itself are known.
//!
//! Upstream: none

use std::collections::HashMap;
use std::sync::RwLock;

use crate::runtime::Callable;

/// A path, as [`crate::TwigCallable::rust`] has it, and its function.
pub type NamedFunction = (&'static str, Callable);

/// A path names one function of the program, so the list is the same for
/// each environment.
static FUNCTIONS: RwLock<Option<HashMap<&'static str, Callable>>> = RwLock::new(None);

/// Adds the functions of the program's extensions: the `FUNCTIONS` that
/// [`crate::compiler::compile_functions`] writes. A second call with the
/// same list changes nothing.
pub fn add(functions: &[NamedFunction]) {
    // The lock cannot be poisoned: no code under it panics.
    if let Ok(mut known) = FUNCTIONS.write() {
        known
            .get_or_insert_default()
            .extend(functions.iter().copied());
    }
}

/// The function with this path.
pub(super) fn find(path: &str) -> Option<Callable> {
    FUNCTIONS.read().ok()?.as_ref()?.get(path).copied()
}
