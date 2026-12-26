//! Port of twig/inky-extra: the `inky_to_html` filter, with lorenzo/pinky
//! (the Inky templating language to HTML), on compatibility-tools' `dom_html`'s
//! `DOMDocument::loadHTML()` and `saveHTML()`.
//!
//! Upstream: none

pub mod callables;
pub mod extension;
pub mod functions;
pub mod runtime;

pub use extension::InkyExtension;
/// lorenzo/pinky, ported in php2rust/lorenzo--pinky-rs.
pub use php2rs_lorenzo_pinky as pinky;
