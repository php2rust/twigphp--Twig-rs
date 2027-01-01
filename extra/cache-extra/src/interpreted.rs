//! What a `{% cache %}` tag does in a template that is read at run time
//! (`twig::interpreter`): the same as the code of
//! [`compile`](crate::node::compile).
//!
//! Upstream: none

use twig::interpreter::{Expression, Interpreter};
use twig::{Error, Node};

use crate::runtime;

/// The `{% cache %}` tag as an expression.
pub fn node(interpreter: &mut Interpreter<'_>, node: &Node) -> Result<Expression, Error> {
    let key = interpreter.expression(&node.get_node("key")?)?;
    let mut child = |name: &str| {
        node.node(name)
            .map(|child| interpreter.expression(&child))
            .transpose()
    };
    let tags = child("tags")?;
    let ttl = child("ttl")?;
    let body = interpreter.capture(&node.get_node("body")?)?;
    Ok(Expression::new(move |frame| {
        let cache = runtime::load(frame.env)?;
        let key = key.eval(frame)?;
        runtime::get(&cache, &key, &mut |item| {
            // PHP's closure has copies of the context and the macros.
            let context = frame.context.clone();
            let macros = frame.macros.clone();
            let mut render = || {
                if let Some(tags) = &tags {
                    item.tag(&tags.eval(frame)?)?;
                }
                if let Some(ttl) = &ttl {
                    item.expires_after(&ttl.eval(frame)?)?;
                }
                body.eval(frame)
            };
            let result = render();
            frame.context = context;
            frame.macros = macros;
            result
        })
    }))
}
