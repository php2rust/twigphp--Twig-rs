//! Port of twig/extra-bundle: the catalog of the Twig extra packages
//! ([`Extensions`]), the [`MissingExtensionSuggestor`] whose callbacks
//! name the package to install when a template uses one of their filters,
//! functions or tags, and the DI extension that loads the enabled
//! packages' services into a symfony-rs container
//! ([`dependency_injection`]), with its compiler passes, the bundle
//! ([`TwigExtraBundle`]) that adds them, and the factory of league's
//! Markdown converter ([`LeagueCommonMarkConverterFactory`]).
//!
//! ```
//! use twig::{Environment, Source};
//! use twig_extra_bundle::{Extensions, MissingExtensionSuggestor};
//!
//! assert_eq!(
//!     Some(("MarkdownExtension", "twig/markdown-extra")),
//!     Extensions::get_filter(b"markdown_to_html")
//! );
//!
//! // What MissingExtensionSuggestorPass registers on the `twig` service.
//! let twig = Environment::new(Vec::new()).unwrap();
//! let suggestor = MissingExtensionSuggestor;
//!
//! twig.register_undefined_filter_callback(move |name| suggestor.suggest_filter(name).map(|_| None));
//! let error = twig
//!     .compile_source(Source::new("{{ 'a'|u }}", "index.twig"))
//!     .unwrap_err();
//! assert_eq!(
//!     r#"The "u" filter is part of the StringExtension, which is not installed/enabled; try running "composer require twig/string-extra" in "index.twig"."#,
//!     String::from_utf8_lossy(error.message())
//! );
//! ```
//!
//! Upstream: none

pub mod dependency_injection;
mod extensions;
mod league_common_mark_converter_factory;
mod missing_extension_suggestor;
mod services;
mod twig_extra_bundle;

pub use extensions::{CatalogEntry, Extensions};
pub use league_common_mark_converter_factory::{
    LEAGUE_COMMON_MARK_CONVERTER_FACTORY, LeagueCommonMarkConverterFactory,
};
pub use missing_extension_suggestor::MissingExtensionSuggestor;
pub use services::register_classes;
pub use twig_extra_bundle::TwigExtraBundle;
