//! The Twig\Profiler namespace: the profile of a rendering ([`Profile`]), the
//! node visitor that adds the profile calls to templates
//! ([`node_visitor`]) and the dumpers that print a profile ([`dumper`]).
//!
//! Upstream: none

pub mod dumper;
pub mod node_visitor;
pub mod profile;

pub use profile::{Profile, Times};
