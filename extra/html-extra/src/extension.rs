//! Port of `HtmlExtension`.
//!
//! The `data_uri`, `html_attr_merge` and `html_attr_type` filters and the
//! `html_classes`, `html_cva` and `html_attr` functions (`html_attr` is
//! HTML-safe). The callables are in
//! `callables.rs`; the extension object holds the `MimeTypes` that
//! `data_uri` guesses with.
//!
//! Upstream: twig/html-extra HtmlExtension.php

use std::any::Any;
use std::cell::OnceCell;
use std::rc::Rc;

use symfony_mime::MimeTypes;
use twig::extension::Extension;
use twig::interpreter::functions::NamedFunction;
use twig::{TwigCallable, named_functions};

use crate::callables;

/// The extension's class.
pub const EXTENSION: &str = "Twig\\Extra\\Html\\HtmlExtension";

/// `HtmlExtension`.
#[derive(Debug, Default)]
pub struct HtmlExtension {
    mime_types: OnceCell<Rc<MimeTypes>>,
}

impl HtmlExtension {
    /// `new HtmlExtension($mimeTypes)`: `None` makes a `new MimeTypes()`
    /// when `data_uri` first needs one.
    #[must_use]
    pub fn new(mime_types: Option<Rc<MimeTypes>>) -> Self {
        let cell = OnceCell::new();
        if let Some(mime_types) = mime_types {
            let _ = cell.set(mime_types);
        }
        Self { mime_types: cell }
    }

    /// The `MimeTypes` of `dataUri()`.
    pub fn mime_types(&self) -> &MimeTypes {
        self.mime_types
            .get_or_init(|| Rc::new(MimeTypes::default()))
    }
}

impl Extension for HtmlExtension {
    fn name(&self) -> &'static str {
        EXTENSION
    }

    fn named_functions(&self) -> &'static [NamedFunction] {
        named_functions!(
            "::twig_html_extra::runtime",
            crate::runtime,
            [
                data_uri_filter,
                html_attr_function,
                html_attr_merge_filter,
                html_attr_type_filter,
                html_classes_function,
                html_cva_function
            ]
        )
    }

    fn filters(&self) -> Vec<TwigCallable> {
        callables::filters()
    }

    fn functions(&self) -> Vec<TwigCallable> {
        callables::functions()
    }

    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }
}
