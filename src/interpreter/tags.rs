//! The tags of extensions whose declaration and code are in two places.
//!
//! A build script and the program often share the file that declares an
//! extension. Such a file cannot name the function that a tag calls when
//! the template runs, so its
//! [`interpret_statement`](crate::extension::Extension::interpret_statement)
//! cannot be there. The program gives the function for the node class to
//! [`add`] in place of it.
//!
//! Upstream: none

use std::collections::HashMap;
use std::sync::RwLock;

use super::{Interpreter, Statement};
use crate::error::Error;
use crate::node::Node;

/// Reads a node of a tag, as
/// [`interpret_statement`](crate::extension::Extension::interpret_statement)
/// does.
pub type ReadTag = fn(&mut Interpreter<'_>, &Node) -> Result<Statement, Error>;

/// A node class and its function.
pub type NamedTag = (&'static str, ReadTag);

/// A node class has one meaning in a program, so the list is the same for
/// each environment.
static TAGS: RwLock<Option<HashMap<&'static str, ReadTag>>> = RwLock::new(None);

/// Adds the node classes of the program's extensions. An extension with
/// its own `interpret_statement` does not use them. A second call with the
/// same list changes nothing.
pub fn add(tags: &[NamedTag]) {
    // The lock cannot be poisoned: no code under it panics.
    if let Ok(mut known) = TAGS.write() {
        known.get_or_insert_default().extend(tags.iter().copied());
    }
}

/// The function for this node class.
pub(crate) fn find(class: &str) -> Option<ReadTag> {
    TAGS.read().ok()?.as_ref()?.get(class).copied()
}
