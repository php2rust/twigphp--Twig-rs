//! Port of Twig\Profiler\NodeVisitor\ProfilerNodeVisitor.php and of the
//! nodes it adds (EnterProfileNode.php, LeaveProfileNode.php).
//!
//! A template's display, each block and each macro enter a profile of
//! the extension at their start and leave it at their end.
//!
//! The nodes compile to calls of [`crate::runtime::profiler`]: the
//! extension the template was compiled with is looked up by name, as
//! `$this->extensions[$name]`.
//!
//! Upstream: twig/twig src/Profiler/NodeVisitor/ProfilerNodeVisitor.php src/Profiler/Node/EnterProfileNode.php src/Profiler/Node/LeaveProfileNode.php

use super::Profile;
use crate::environment::Environment;
use crate::error::Error;
use crate::node::{Attr, Key, Node, NodeClass};
use crate::node_visitor::NodeVisitor;

/// `new EnterProfileNode($extensionName, $type, $name, $varName)`.
#[must_use]
pub fn enter_profile_node(extension_name: &str, kind: &str, name: &[u8], var_name: &str) -> Node {
    Node::new(
        NodeClass::EnterProfileNode,
        Vec::new(),
        vec![
            ("extension_name", Attr::str(extension_name)),
            ("name", Attr::str(name)),
            ("type", Attr::str(kind)),
            ("var_name", Attr::str(var_name)),
        ],
        0,
    )
}

/// `new LeaveProfileNode($varName)`.
#[must_use]
pub fn leave_profile_node(var_name: &str) -> Node {
    Node::new(
        NodeClass::LeaveProfileNode,
        Vec::new(),
        vec![("var_name", Attr::str(var_name))],
        0,
    )
}

/// `ProfilerNodeVisitor`.
#[derive(Debug, Clone)]
pub struct ProfilerNodeVisitor {
    extension_name: String,
    var_name: String,
}

impl ProfilerNodeVisitor {
    /// `new ProfilerNodeVisitor($extensionName)`: the variable is
    /// `__internal_` and the `xxh128` hash of the name.
    #[must_use]
    pub fn new(extension_name: &str) -> Self {
        Self {
            extension_name: extension_name.to_owned(),
            var_name: format!(
                "__internal_{:032x}",
                twox_hash::XxHash3_128::oneshot(extension_name.as_bytes())
            ),
        }
    }
}

/// `new BodyNode([$enter, $body, $leave])`.
fn wrapped(enter: Node, body: Node, leave: Node) -> Node {
    Node::new(
        NodeClass::BodyNode,
        vec![
            (Key::Int(0), enter),
            (Key::Int(1), body),
            (Key::Int(2), leave),
        ],
        Vec::new(),
        0,
    )
}

impl NodeVisitor for ProfilerNodeVisitor {
    fn enter_node(&mut self, node: Node, _env: &Environment) -> Result<Node, Error> {
        Ok(node)
    }

    fn leave_node(&mut self, node: Node, _env: &Environment) -> Result<Option<Node>, Error> {
        let class = node.class();
        if class.is_a(NodeClass::ModuleNode) {
            let template_name = node.template_name().unwrap_or_default();
            let start = node.get_node("display_start")?;
            node.set_node(
                "display_start",
                Node::list(
                    vec![
                        enter_profile_node(
                            &self.extension_name,
                            Profile::TEMPLATE,
                            template_name.as_bytes(),
                            &self.var_name,
                        ),
                        start,
                    ],
                    0,
                ),
            )?;
            let end = node.get_node("display_end")?;
            node.set_node(
                "display_end",
                Node::list(vec![leave_profile_node(&self.var_name), end], 0),
            )?;
        } else if class.is_a(NodeClass::BlockNode) || class.is_a(NodeClass::MacroNode) {
            let kind = if class.is_a(NodeClass::BlockNode) {
                Profile::BLOCK
            } else {
                Profile::MACRO
            };
            let name = node.attr_bytes("name").unwrap_or_default();
            let body = node.get_node("body")?;
            node.set_node(
                "body",
                wrapped(
                    enter_profile_node(&self.extension_name, kind, &name, &self.var_name),
                    body,
                    leave_profile_node(&self.var_name),
                ),
            )?;
        }
        Ok(Some(node))
    }

    fn priority(&self) -> i64 {
        0
    }
}
