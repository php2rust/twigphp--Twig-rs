//! The tests, built as one binary: each `tests/*.rs` file is a module.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    non_snake_case,
    reason = "test code; a panic is a test failure"
)]

mod extensions_test;
mod integration_test;
mod league_common_mark_converter_factory;
mod named_functions_test;
mod recorded;
mod recorded_di;
mod recorded_passes;
mod services_test;
mod support;
mod twig_cache_pool_pass_test;
mod twig_extra_extension_test;
