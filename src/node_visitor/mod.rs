//! Port of Twig\NodeVisitor\NodeVisitorInterface.php and Twig\NodeTraverser.php:
//! node visitors and the traverser that runs them on a parsed module.
//!
//! A visitor is made for each parser (`Environment::node_visitors()`), as
//! PHP's parser takes the environment's visitors once. `enter_node()` runs
//! before the children, `leave_node()` after them; a `None` from
//! `leave_node()` removes the node from its parent.
//!
//! Not ported: `AbstractNodeVisitor` (deprecated since 3.9) and
//! `YieldNotReadyNodeVisitor`, which only reports node classes without the
//! `#[YieldReady]` attribute; every node class of the port is ready.
//! `SandboxNodeVisitor` is in [`sandbox`].
//!
//! Upstream: twig/twig src/NodeVisitor/NodeVisitorInterface.php src/NodeTraverser.php

pub mod correctness;
pub mod escaper;
pub mod optimizer;
pub mod safe_analysis;
pub mod sandbox;

use crate::call_stack::with_room;
use crate::environment::Environment;
use crate::error::Error;
use crate::node::Node;

/// `NodeVisitorInterface`.
pub trait NodeVisitor {
    /// `enterNode()`: called before the child nodes are visited.
    fn enter_node(&mut self, node: Node, env: &Environment) -> Result<Node, Error>;

    /// `leaveNode()`: called after the child nodes are visited; `None`
    /// removes the node.
    fn leave_node(&mut self, node: Node, env: &Environment) -> Result<Option<Node>, Error>;

    /// `getPriority()`: from -10 to 10 by convention, lower runs first.
    fn priority(&self) -> i64;
}

/// `NodeTraverser::traverse()`: every visitor in priority order (stable
/// for equal priorities), each over the whole tree.
pub fn traverse(
    env: &Environment,
    visitors: &mut [Box<dyn NodeVisitor>],
    mut node: Node,
) -> Result<Node, Error> {
    let mut order: Vec<usize> = (0..visitors.len()).collect();
    order.sort_by_key(|&i| visitors[i].priority());
    let last = order.len().saturating_sub(1);
    for (position, i) in order.into_iter().enumerate() {
        match traverse_for_visitor(env, visitors[i].as_mut(), node.clone())? {
            Some(n) => node = n,
            // A visitor removed the root (T017): PHP passes null to the
            // next visitor's traversal, or returns it from traverse(), and
            // its type checks fail.
            None if position < last => {
                return Err(Error::exception(
                    "TypeError",
                    "Twig\\NodeTraverser::traverseForVisitor(): Argument #2 ($node) must be of type Twig\\Node\\Node, null given",
                ));
            }
            None => {
                return Err(Error::exception(
                    "TypeError",
                    "Twig\\NodeTraverser::traverse(): Return value must be of type Twig\\Node\\Node, null returned",
                ));
            }
        }
    }
    Ok(node)
}

/// `NodeTraverser::traverseForVisitor()`.
pub fn traverse_for_visitor(
    env: &Environment,
    visitor: &mut dyn NodeVisitor,
    node: Node,
) -> Result<Option<Node>, Error> {
    let node = visitor.enter_node(node, env)?;
    // PHP iterates over a copy of the children.
    for (key, child) in node.children() {
        match with_room(|| traverse_for_visitor(env, visitor, child.clone()))? {
            Some(m) => {
                if !m.ptr_eq(&child) {
                    node.set_node(key, m)?;
                }
            }
            None => node.remove_node(key),
        }
    }
    visitor.leave_node(node, env)
}

/// `getNodeTag()` as a PHP condition: a tag that is neither `""` nor `"0"`.
pub(crate) fn truthy_tag(node: &Node) -> Option<String> {
    node.tag().filter(|t| !t.is_empty() && t != "0")
}
