//! Port of `StringExtension`.
//!
//! The `u`, `slug`, `plural` and `singular` filters; the callables are in
//! `callables.rs`, the methods in `runtime.rs`. The inflectors keep no
//! state, so the extension holds only the slugger (upstream creates each
//! inflector once).
//!
//! Upstream: twig/string-extra extra/string-extra/StringExtension.php

use std::any::Any;
use std::fmt;
use std::rc::Rc;

use php2rs_compatibility_tools::value::Value;
use symfony_string::object::replace_matches_with;
use symfony_string::slugger::{AsciiSlugger, SluggerInterface};
use twig::extension::Extension;
use twig::interpreter::functions::NamedFunction;
use twig::runtime::call_arrow;
use twig::{Environment, Error, TwigCallable, named_functions};

use crate::callables;

/// The extension's class.
pub const EXTENSION: &str = "Twig\\Extra\\String\\StringExtension";

/// `StringExtension`.
pub struct StringExtension {
    slugger: Rc<dyn SluggerInterface>,
}

impl fmt::Debug for StringExtension {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StringExtension").finish_non_exhaustive()
    }
}

impl Default for StringExtension {
    fn default() -> Self {
        Self::new()
    }
}

impl StringExtension {
    /// `new StringExtension()`: the slugger is an `AsciiSlugger`.
    #[must_use]
    pub fn new() -> Self {
        Self::with_slugger(Rc::new(AsciiSlugger::default()))
    }

    /// `new StringExtension($slugger)`.
    #[must_use]
    pub fn with_slugger(slugger: Rc<dyn SluggerInterface>) -> Self {
        Self { slugger }
    }

    /// The slugger of the `slug` filter.
    #[must_use]
    pub fn slugger(&self) -> &dyn SluggerInterface {
        &*self.slugger
    }
}

impl Extension for StringExtension {
    fn name(&self) -> &'static str {
        EXTENSION
    }

    fn named_functions(&self) -> &'static [NamedFunction] {
        named_functions!(
            "::twig_string_extra::runtime",
            crate::runtime,
            [
                create_slug_filter,
                create_unicode_string_filter,
                plural_filter,
                singular_filter
            ]
        )
    }

    fn filters(&self) -> Vec<TwigCallable> {
        callables::filters()
    }

    fn call_method(
        &self,
        env: &Environment,
        object: &Value,
        method: &str,
        arguments: &[Value],
    ) -> Option<Result<Value, Error>> {
        if !method.eq_ignore_ascii_case("replaceMatches") {
            return None;
        }
        let [_, to, ..] = arguments else { return None };
        replace_matches_with(object, arguments, |groups| call_arrow(env, to, groups))
    }

    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }
}
