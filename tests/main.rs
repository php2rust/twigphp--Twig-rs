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

mod array_loader_test;
mod attribute_extension_test;
mod block_token_parser_test;
mod callable_arguments_extractor_test;
mod callable_parameters;
mod chain_loader_test;
mod constants_test;
mod container_runtime_loader_test;
mod correctness_test;
mod deprecated_callable_info_test;
mod deprecation_collector_test;
mod escape_test;
mod escaper_runtime_test;
mod escaper_visitor_test;
mod expression_parser_test;
mod extension_node_test;
mod factory_runtime_loader_test;
mod file_extension_escaping_strategy_test;
mod filesystem_loader_test;
mod guard_token_parser_test;
mod lexer_test;
mod lexer_vectors;
mod macros_test;
mod markup_test;
mod node_test;
mod node_traverser_test;
mod object_test;
mod optimizer_test;
mod parser_test;
mod parser_vectors;
mod php_equals;
mod profile_test;
mod profiler;
mod safe_analysis_test;
mod sandbox_visitor_test;
mod source_test;
mod staging_extension_test;
mod token_stream_test;
mod twig_callable_test;
mod types_token_parser_test;
