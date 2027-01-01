//! Port of twig/cache-extra: the `{% cache %}` tag, which caches a
//! template fragment in a symfony/cache-contracts pool (symfony-cache's
//! `ArrayAdapter` or any other `CacheInterface` of `CacheItem`s).
//!
//! Upstream: none

pub mod extension;
pub mod interpreted;
pub mod node;
pub mod runtime;
pub mod token_parser;

pub use extension::CacheExtension;
pub use runtime::CacheRuntime;
