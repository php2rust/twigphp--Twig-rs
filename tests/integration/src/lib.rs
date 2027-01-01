//! Twig's integration fixtures, compiled to Rust at build time: the
//! extension of tests/IntegrationTest.php and the Rust functions its
//! callables call. The fixtures run in tests/integration.rs.
//!
//! Upstream: twig/twig tests/IntegrationTest.php

// The paths of the callables (`::twig_integration::...`), in this crate too.
extern crate self as twig_integration;

pub mod callables;
pub mod classes;
pub mod engine;
pub mod extension;
pub mod extension_api;
pub mod extension_api_extension;
pub mod findings;
pub mod findings_extension;
pub mod legacy_sandbox;
pub mod legacy_sandbox_extension;
pub mod node_compile;
pub mod sandbox;
pub mod sandbox_extension;
pub mod template_classes;
