//! Port of `CacheNode`: the key, the optional `ttl` and `tags`, and the
//! body captured raw.
//!
//! It compiles to a call of [`crate::runtime::get`] whose callback (PHP's closure `use ($context, $macros, $blocks)`) tags the
//! item, sets its lifetime and renders the body on a cache miss.
//!
//! Upstream: twig/cache-extra extra/cache-extra/Node/CacheNode.php

use std::fmt::Write as _;

use twig::compiler::Compiler;
use twig::node::expression::extension_expression;
use twig::node::statement::capture;
use twig::{Error, Node};

use crate::extension::EXTENSION;

/// The node's class.
pub const CLASS: &str = "Twig\\Extra\\Cache\\Node\\CacheNode";

/// `new CacheNode($key, $ttl, $tags, $body, $lineno)`.
#[must_use]
pub fn cache_node(
    key: Node,
    ttl: Option<Node>,
    tags: Option<Node>,
    body: Node,
    lineno: i64,
) -> Node {
    let body = capture(body, lineno);
    body.set_attr("raw", true);
    let mut nodes = vec![("key", key), ("body", body)];
    if let Some(ttl) = ttl {
        nodes.push(("ttl", ttl));
    }
    if let Some(tags) = tags {
        nodes.push(("tags", tags));
    }
    extension_expression(EXTENSION, CLASS, nodes, lineno)
}

/// `getStringCoercedChildNames()`: the key and the tags, which the sandbox
/// checks as strings.
#[must_use]
pub fn string_coerced_child_names(node: &Node) -> Vec<&'static str> {
    if node.has_node("tags") {
        vec!["key", "tags"]
    } else {
        vec!["key"]
    }
}

/// `compile()`: the runtime's cache, then `get()` of the key with the
/// callback. The callback works on copies of the context and the macros,
/// as PHP's closure does; tags then the lifetime, then the body.
pub fn compile(compiler: &mut Compiler<'_>, node: &Node) -> Result<String, Error> {
    let key = compiler.expr(&node.get_node("key")?)?;
    let mut setup = String::new();
    if node.has_node("tags") {
        let tags = compiler.expr(&node.get_node("tags")?)?;
        let _ = write!(setup, "__item.tag(&{tags})?; ");
    }
    if node.has_node("ttl") {
        let ttl = compiler.expr(&node.get_node("ttl")?)?;
        let _ = write!(setup, "__item.expires_after(&{ttl})?; ");
    }
    let body = compiler.capture(&node.get_node("body")?)?;
    Ok(format!(
        "{{ let __cache = ::twig_cache_extra::runtime::load(env)?; \
         ::twig_cache_extra::runtime::get(&__cache, &{key}, &mut |__item: &mut ::twig_cache_extra::runtime::Item<'_>| -> Result<rt::Value, rt::Error> {{ \
         let mut context = context.clone(); let mut macros = macros.clone(); {setup}Ok({body}) }})? }}"
    ))
}
