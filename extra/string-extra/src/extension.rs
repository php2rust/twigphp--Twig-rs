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

use symfony_string::slugger::{AsciiSlugger, SluggerInterface};
use twig::TwigCallable;
use twig::extension::Extension;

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

    fn filters(&self) -> Vec<TwigCallable> {
        callables::filters()
    }

    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }
}
