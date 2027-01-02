//! Port of twig/markdown-extra: `MarkdownExtension` with its filters
//! `markdown_to_html` and `html_to_markdown`, `MarkdownRuntime` and its
//! `CommonMark` converter, and league/html-to-markdown's `HtmlConverter`,
//! which `html_to_markdown` uses. See README.md for the contract.
//!
//! Upstream: none

mod callables;
pub mod extension;
pub mod functions;
pub mod league;
pub mod runtime;

pub use extension::MarkdownExtension;
pub use league::CommonMarkConverter;
/// league/html-to-markdown, ported in php2rust/thephpleague--html-to-markdown-rs.
pub use php2rs_thephpleague_html_to_markdown as html_to_markdown;
pub use php2rs_thephpleague_html_to_markdown::HtmlConverter;
pub use runtime::{DefaultMarkdown, LeagueMarkdown, MarkdownInterface, MarkdownRuntime};
