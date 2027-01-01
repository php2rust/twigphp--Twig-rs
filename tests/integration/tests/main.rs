//! The integration tests, built as one binary: one link instead of one per
//! file. Each `tests/*.rs` file is a module; the shared helpers are
//! compiled once here.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    non_snake_case,
    reason = "test code; a panic is a test failure"
)]

mod block_chain_test;
mod block_token_parser_test;
mod call_macro_test;
mod core_test;
mod environment_object_test;
mod environment_test;
mod error_test;
mod escaper_node_visitor_test;
mod expression_parser_test;
mod extension_api_test;
mod filesystem_loader_test;
mod findings_test;
mod integration;
mod legacy_sandbox_test;
mod node_compile;
mod profiler_test;
mod rust_injection_test;
mod sandbox_bridge_extension_test;
mod sandbox_deprecations_test;
mod sandbox_state_change_test;
mod sandbox_test;
mod string_loader_extension_test;
mod string_template_test;
mod template_array_access_test;
mod template_attribute_test;
mod template_escape_strategy_test;
mod template_release_test;
mod template_test;
mod template_wrapper_test;
mod twig_macro_test;
