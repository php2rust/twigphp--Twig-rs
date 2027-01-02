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

use crate::extension::Extension;
use crate::runtime::Callable;

/// A path, as [`crate::TwigCallable::rust`] has it, and its function.
pub type NamedFunction = (&'static str, Callable);

/// The list of an extension's Rust functions
/// ([`named_functions()`](crate::extension::Extension::named_functions)):
/// the path of their module as [`crate::TwigCallable::rust`] has it, the
/// same module in the crate, and their names.
///
/// ```ignore
/// named_functions!("::shop::prices", crate::prices, [price, tax])
/// ```
#[macro_export]
macro_rules! named_functions {
    ($path:literal, $($module:ident)::+, [$($function:ident),+ $(,)?]) => {{
        use $($module)::+ as functions;
        const FUNCTIONS: &[$crate::interpreter::functions::NamedFunction] = &[$((
            concat!($path, "::", stringify!($function)),
            functions::$function,
        )),+];
        FUNCTIONS
    }};
}

/// A path names one function of the program, so the list is the same for
/// each environment.
static FUNCTIONS: RwLock<Option<HashMap<&'static str, Callable>>> = RwLock::new(None);

/// Adds the functions of the program's extensions: the `FUNCTIONS` that
/// [`crate::compiler::compile_functions`] writes. A second call with the
/// same list changes nothing.
pub fn add(functions: &[NamedFunction]) {
    let is_known = |(path, _): &NamedFunction| find(path).is_some();
    if functions.iter().all(is_known) {
        return;
    }
    // The lock cannot be poisoned: no code under it panics.
    if let Ok(mut known) = FUNCTIONS.write() {
        known
            .get_or_insert_default()
            .extend(functions.iter().copied());
    }
}

/// The paths of the filters, functions and tests of `extension` that a
/// template cannot use at run time, because nobody gave their Rust function
/// to [`add`]. An extension with
/// [`named_functions()`](Extension::named_functions) must have none.
#[must_use]
pub fn missing(extension: &dyn Extension) -> Vec<String> {
    add(extension.named_functions());
    let callables = [
        extension.filters(),
        extension.functions(),
        extension.tests(),
    ];
    callables
        .iter()
        .flatten()
        .filter_map(|callable| callable.rust_callable())
        .filter(|rust| rust.run.is_none() && find(&rust.path).is_none())
        .map(|rust| rust.path.clone())
        .collect()
}

/// The function with this path.
pub(super) fn find(path: &str) -> Option<Callable> {
    FUNCTIONS.read().ok()?.as_ref()?.get(path).copied()
}
