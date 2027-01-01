//! The statements of an interpreted template: each node becomes the
//! [`Statement`] that does what its compiled code does
//! ([`crate::compiler`]).
//!
//! Upstream: none

use std::mem;

use php2rs_compatibility_tools::value::{PhpArray, Value};

use super::frame::{Expression, Flow, Frame, Statement};
use super::{Interpreter, R};
use crate::call_stack::with_room;
use crate::compiler::{name_of, unsupported};
use crate::error::Error;
use crate::node::{Attr, Key, Node, NodeClass};
use crate::runtime as rt;
use crate::template::Blocks;

/// Where a `set` tag puts a value.
enum Target {
    Context(Vec<u8>),
    Local(usize),
}

impl Target {
    fn assign(&self, frame: &mut Frame<'_>, value: Value) {
        match self {
            Self::Context(name) => rt::set(&mut frame.context, name, value),
            Self::Local(slot) => frame.set_local(*slot, value),
        }
    }
}

/// The variables of an include (`addTemplateArguments()`).
enum Variables {
    Context,
    None,
    /// `with $variables only`.
    Only(Expression),
    /// `with $variables`.
    Merged(Expression),
}

impl Variables {
    fn eval(&self, frame: &mut Frame<'_>) -> R<PhpArray> {
        match self {
            Self::Context => Ok(frame.context.clone()),
            Self::None => Ok(PhpArray::new()),
            Self::Only(variables) => {
                let variables = variables.eval(frame)?;
                let array = rt::core::to_array(frame.env, &variables, true)?;
                rt::array_arg(array, "Twig\\Template::yield()")
            }
            Self::Merged(variables) => {
                let context = Value::Array(frame.context.clone());
                let variables = variables.eval(frame)?;
                rt::core::merge_arrays(frame.env, &[context, variables])
            }
        }
    }
}

/// The nodes of a list node, or the node itself.
fn list_of(node: Node) -> Vec<Node> {
    if matches!(node.class(), NodeClass::Nodes | NodeClass::Node) {
        node.child_nodes()
    } else {
        vec![node]
    }
}

impl Interpreter<'_> {
    /// The statement of a node (`subcompile()` of a statement), for
    /// [`crate::extension::Extension::interpret_statement`].
    pub fn statement(&mut self, node: &Node) -> R<Statement> {
        with_room(|| self.statement_of_class(node))
    }

    /// PHP's `break $levels;` inside a `for` loop, for
    /// [`crate::extension::Extension::interpret_statement`].
    pub fn break_loop(&self, levels: usize) -> R<Statement> {
        self.leave_loop("break", levels, Flow::Break(levels))
    }

    /// PHP's `continue $levels;` inside a `for` loop. It does not move the
    /// variable `loop`, which [`rt::loop_next`] does.
    pub fn continue_loop(&self, levels: usize) -> R<Statement> {
        self.leave_loop("continue", levels, Flow::Continue(levels))
    }

    fn leave_loop(&self, statement: &str, levels: usize, flow: Flow) -> R<Statement> {
        // PHP reads `break 0` as an error too.
        if levels == 0 || levels > self.loops {
            let plural = if levels == 1 { "" } else { "s" };
            return Err(Error::logic(format!(
                "Cannot '{statement}' {levels} level{plural}"
            )));
        }
        Ok(Statement::with_flow(move |_| Ok(flow)))
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one arm for each node class, as in the compiler"
    )]
    fn statement_of_class(&mut self, node: &Node) -> R<Statement> {
        use NodeClass as C;
        Ok(match node.class() {
            C::Node | C::Nodes | C::BodyNode => {
                let statements = node
                    .child_nodes()
                    .iter()
                    .map(|child| self.statement(child))
                    .collect::<R<Vec<_>>>()?;
                Statement::sequence(statements)
            }
            C::AutoEscapeNode => self.statement(&node.get_node("body")?)?,
            C::EmptyNode
            | C::ConfigNode
            | C::MacroDeclarationNode
            | C::TypesNode
            | C::TypeNode
            | C::NameDeprecation
            | C::NodeDocumentation
            | C::CheckSecurityNode => Statement::nothing(),
            C::FlushNode => {
                let line = self.debug_info(node);
                Statement::new(move |frame| {
                    frame.set_line(line);
                    Ok(())
                })
            }
            C::CheckSecurityCallNode => {
                Statement::new(|frame| rt::sandbox::checker(frame.env).map(|_| ()))
            }
            C::EnterProfileNode => {
                let attr = |name| node.attr_bytes(name).unwrap_or_default();
                let text = |name| String::from_utf8_lossy(&attr(name)).into_owned();
                let variable = attr("var_name");
                let (extension, kind) = (text("extension_name"), text("type"));
                let name = attr("name");
                Statement::new(move |frame| {
                    let entered =
                        rt::profiler::enter(frame.env, &extension, frame.this, &kind, &name)?;
                    frame.enter_profile(&variable, entered);
                    Ok(())
                })
            }
            C::LeaveProfileNode => {
                let variable = node.attr_bytes("var_name").unwrap_or_default();
                Statement::new(move |frame| {
                    frame
                        .leave_profile(&variable)
                        .map_or(Ok(()), |entered| rt::profiler::leave(&entered))
                })
            }
            C::TextNode if node.attr_true("is_output_suppressed") => Statement::nothing(),
            C::TextNode => {
                let line = self.debug_info(node);
                let data = node.attr_bytes("data").unwrap_or_default();
                Statement::new(move |frame| {
                    frame.set_line(line);
                    frame.out.extend_from_slice(&data);
                    Ok(())
                })
            }
            C::PrintNode => {
                let line = self.debug_info(node);
                let expr = node.get_node("expr")?;
                let value = self.expression(&expr)?;
                // `isGenerator()`: PrintNode compiles `yield from`
                let is_generator = expr.attr("is_generator").is_some_and(|a| a.is_truthy());
                Statement::new(move |frame| {
                    frame.set_line(line);
                    let value = value.eval(frame)?;
                    if is_generator {
                        rt::yield_from(frame.env, frame.out, &value)
                    } else {
                        rt::echo(frame.out, &value)
                    }
                })
            }
            C::BlockReferenceNode => {
                let line = self.debug_info(node);
                let name = name_of(node);
                Statement::new(move |frame| {
                    frame.set_line(line);
                    let context = frame.context.clone();
                    frame.this.display_block(
                        frame.env,
                        &name,
                        context,
                        frame.blocks,
                        true,
                        None,
                        frame.out,
                    )
                })
            }
            C::ParentExpression if node.attr_true("output") => {
                let line = self.debug_info(node);
                let name = name_of(node);
                Statement::new(move |frame| {
                    frame.set_line(line);
                    let context = frame.context.clone();
                    frame.this.display_parent_block(
                        frame.env,
                        &name,
                        context,
                        frame.blocks,
                        frame.out,
                    )
                })
            }
            C::BlockReferenceExpression if node.attr_true("output") => {
                self.displayed_block(node)?
            }
            C::SetNode => self.set(node)?,
            C::IfNode => self.if_tag(node)?,
            C::ForNode => self.for_tag(node)?,
            C::ForLoopNode => {
                let has_else = node.attr_true("else");
                let with_loop = node.attr_true("with_loop");
                Statement::new(move |frame| {
                    if has_else {
                        rt::set(&mut frame.context, b"_iterated", Value::Bool(true));
                    }
                    if with_loop {
                        rt::loop_next(&mut frame.context);
                    }
                    Ok(())
                })
            }
            C::IncludeNode | C::EmbedNode => self.include(node)?,
            C::WithNode => self.with_tag(node)?,
            C::ImportNode => self.import(node)?,
            C::DeprecatedNode => self.deprecated(node)?,
            C::BlockNode | C::MacroNode | C::MacrosNode | C::ModuleNode => {
                return Err(unsupported(node, "A nested block, macro or module node"));
            }
            C::SandboxNode => self.sandbox(node)?,
            C::ExtensionNode | C::ExtensionOutputNode => {
                let name = node
                    .attr("extension")
                    .and_then(|a| a.to_php_string())
                    .unwrap_or_default();
                let extension = self.env.extension(&String::from_utf8_lossy(&name))?;
                extension.interpret_statement(self, node)?
            }
            C::DoNode => {
                let line = self.debug_info(node);
                let value = self.expression(&node.get_node("expr")?)?;
                discarded(line, value)
            }
            // an expression used as a statement (`InlinePrint`)
            _ if node.is_expression() => {
                let line = self.debug_info(node);
                let value = self.expression(node)?;
                discarded(line, value)
            }
            other => return Err(unsupported(node, other.php_class())),
        })
    }

    /// `BlockReferenceExpression::compile()` as a statement.
    fn displayed_block(&mut self, node: &Node) -> R<Statement> {
        let line = self.debug_info(node);
        let template = match node.node("template") {
            Some(template) => Some(self.expression(&template)?),
            None => None,
        };
        let name = self.expression(&node.get_node("name")?)?;
        Ok(Statement::new(move |frame| {
            frame.set_line(line);
            let other = match &template {
                Some(template) => {
                    let template = template.eval(frame)?;
                    Some(frame.this.load(frame.env, &template, line, None)?)
                }
                None => None,
            };
            let name = rt::bytes(&name.eval(frame)?)?;
            let no_blocks = Blocks::new();
            let (template, blocks) = match &other {
                Some(other) => (other, &no_blocks),
                None => (frame.this, frame.blocks),
            };
            let context = frame.context.clone();
            template.display_block(frame.env, &name, context, blocks, true, None, frame.out)
        }))
    }

    /// `SetNode::compile()`.
    fn set(&mut self, node: &Node) -> R<Statement> {
        let line = self.debug_info(node);
        let names = list_of(node.get_node("names")?);
        let values = node.get_node("values")?;
        let capture = node.attr_true("capture");
        let safe = node.attr_true("safe");
        if names.len() > 1 {
            let values = values
                .child_nodes()
                .iter()
                .map(|value| self.expression(value))
                .collect::<R<Vec<_>>>()?;
            let targets = names
                .iter()
                .map(|name| self.target(name))
                .collect::<R<Vec<_>>>()?;
            return Ok(Statement::new(move |frame| {
                frame.set_line(line);
                let values = values
                    .iter()
                    .map(|value| value.eval(frame))
                    .collect::<R<Vec<_>>>()?;
                for (target, value) in targets.iter().zip(values) {
                    target.assign(frame, value);
                }
                Ok(())
            }));
        }
        // `subcompile()` of a list compiles its one expression
        let values = if !capture
            && matches!(values.class(), NodeClass::Nodes | NodeClass::Node)
            && values.count() == 1
        {
            values.child_nodes().remove(0)
        } else {
            values
        };
        let value = if capture {
            self.capture(&values)?
        } else {
            self.expression(&values)?
        };
        let Some(name) = names.first() else {
            return Err(Error::logic("A set node has a name."));
        };
        let target = self.target(name)?;
        let is_markup = safe && !capture;
        Ok(Statement::new(move |frame| {
            frame.set_line(line);
            let value = value.eval(frame)?;
            let value = if is_markup {
                rt::markup_unless_empty(frame.env, &value)?
            } else {
                value
            };
            target.assign(frame, value);
            Ok(())
        }))
    }

    fn target(&mut self, node: &Node) -> R<Target> {
        match node.class() {
            NodeClass::AssignContextVariable
            | NodeClass::AssignNameExpression
            | NodeClass::ContextVariable => Ok(Target::Context(name_of(node))),
            NodeClass::LocalVariable | NodeClass::TempNameExpression => {
                Ok(Target::Local(self.local_slot(node)))
            }
            _ => Err(unsupported(node, "This assignment target")),
        }
    }

    /// `IfNode::compile()`.
    fn if_tag(&mut self, node: &Node) -> R<Statement> {
        let line = self.debug_info(node);
        let tests = node.get_node("tests")?;
        let mut branches = Vec::new();
        for i in (0..tests.count()).step_by(2) {
            let condition = self.condition(&tests.get_node(Key::from(i))?)?;
            let body = match tests.node(Key::from(i + 1)) {
                Some(body) => self.statement(&body)?,
                None => Statement::nothing(),
            };
            branches.push((condition, body));
        }
        let otherwise = match node.node("else") {
            Some(body) => self.statement(&body)?,
            None => Statement::nothing(),
        };
        Ok(Statement::with_flow(move |frame| {
            frame.set_line(line);
            for (condition, body) in &branches {
                if condition.holds(frame)? {
                    return body.run(frame);
                }
            }
            otherwise.run(frame)
        }))
    }

    /// `ForNode::compile()`.
    fn for_tag(&mut self, node: &Node) -> R<Statement> {
        let line = self.debug_info(node);
        let key_name = name_of(&node.get_node("key_target")?);
        let value_name = name_of(&node.get_node("value_target")?);
        let has_else = node.has_node("else");
        let with_loop = node.attr_true("with_loop");
        let body = node.get_node("body")?;
        if let Some(loop_node) = body.node(1i64)
            && loop_node.is(NodeClass::ForLoopNode)
        {
            loop_node.set_attr("else", has_else);
            loop_node.set_attr("with_loop", with_loop);
        }
        let sequence = self.expression(&node.get_node("seq")?)?;
        self.loops += 1;
        let body = self.statement(&body);
        self.loops -= 1;
        let body = body?;
        let otherwise = match node.node("else") {
            Some(otherwise) => {
                let line = self.debug_info(&otherwise);
                Some((line, self.statement(&otherwise.get_node("body")?)?))
            }
            None => None,
        };
        let mut names = vec![
            b"_seq".to_vec(),
            key_name.clone(),
            value_name.clone(),
            b"_parent".to_vec(),
        ];
        if has_else {
            names.push(b"_iterated".to_vec());
        }
        if with_loop {
            names.push(b"loop".to_vec());
        }
        Ok(Statement::with_flow(move |frame| {
            frame.set_line(line);
            let parent = Value::Array(frame.context.clone());
            rt::set(&mut frame.context, b"_parent", parent);
            let sequence = rt::core::ensure_traversable(sequence.eval(frame)?);
            rt::set(&mut frame.context, b"_seq", sequence.clone());
            if has_else {
                rt::set(&mut frame.context, b"_iterated", Value::Bool(false));
            }
            if with_loop {
                rt::loop_start(&mut frame.context, &sequence)?;
            }
            for pair in rt::iterate(frame.env, &sequence)? {
                let (key, value) = pair?;
                rt::set(&mut frame.context, &key_name, key);
                rt::set(&mut frame.context, &value_name, value);
                match body.run(frame)? {
                    Flow::Next | Flow::Continue(1) => {}
                    Flow::Break(1) => break,
                    // a loop around this one ends or goes on
                    Flow::Break(levels) => return Ok(Flow::Break(levels - 1)),
                    Flow::Continue(levels) => return Ok(Flow::Continue(levels - 1)),
                }
            }
            if let Some((line, otherwise)) = &otherwise {
                frame.set_line(*line);
                if !rt::truthy(&rt::get(&frame.context, b"_iterated")) {
                    let flow = otherwise.run(frame)?;
                    if flow != Flow::Next {
                        return Ok(flow);
                    }
                }
            }
            let names: Vec<&[u8]> = names.iter().map(Vec::as_slice).collect();
            rt::loop_end(&mut frame.context, &names);
            Ok(Flow::Next)
        }))
    }

    fn template_arguments(&mut self, node: &Node) -> R<Variables> {
        let only = node.attr_true("only");
        Ok(match node.node("variables") {
            None if only => Variables::None,
            None => Variables::Context,
            Some(variables) => {
                let variables = self.expression(&variables)?;
                if only {
                    Variables::Only(variables)
                } else {
                    Variables::Merged(variables)
                }
            }
        })
    }

    /// `IncludeNode::compile()` and `EmbedNode::compile()`.
    fn include(&mut self, node: &Node) -> R<Statement> {
        let line = self.debug_info(node);
        let ignore_missing = node.attr_true("ignore_missing");
        let is_embed = node.is(NodeClass::EmbedNode);
        let (template, index) = if is_embed {
            let name = node.attr_bytes("name").unwrap_or_default();
            let index = node.attr("index").and_then(|a| a.as_int());
            (Expression::constant(rt::s(&name)), index)
        } else {
            (self.expression(&node.get_node("expr")?)?, None)
        };
        let variables = self.template_arguments(node)?;
        Ok(Statement::new(move |frame| {
            frame.set_line(line);
            let name = template.eval(frame)?;
            let (env, this) = (frame.env, frame.this);
            let template = if !ignore_missing {
                Some(this.load(env, &name, line, index)?)
            } else if is_embed {
                rt::load_embed_optional(this, env, &name, line, index, &frame.context)?
            } else {
                rt::load_optional(this, env, &name, line, index)?
            };
            let Some(template) = template else {
                return Ok(());
            };
            let variables = variables.eval(frame)?;
            template.display(env, variables, &Blocks::new(), frame.out)
        }))
    }

    /// `WithNode::compile()`.
    fn with_tag(&mut self, node: &Node) -> R<Statement> {
        let line = self.debug_info(node);
        // PHP names the variable that keeps the context
        self.variable_name();
        let only = node.attr_true("only");
        let variables = match node.node("variables") {
            Some(variables) => Some((variables.line(), self.expression(&variables)?)),
            None => None,
        };
        let body = self.statement(&node.get_node("body")?)?;
        Ok(Statement::with_flow(move |frame| {
            frame.set_line(line);
            let parent = frame.context.clone();
            if let Some((line, variables)) = &variables {
                let variables = variables.eval(frame)?;
                if !rt::core::is_iterable_value(&variables) {
                    return Err(rt::runtime_error(
                        b"Variables passed to the \"with\" tag must be a mapping.".to_vec(),
                        *line,
                        frame.this,
                    ));
                }
                let variables = rt::core::to_array(frame.env, &variables, true)?;
                let variables = rt::array_arg(variables, "with")?;
                if only {
                    frame.context = PhpArray::new();
                }
                frame.context = rt::with_context(variables, &frame.context, frame.env);
            }
            let flow = body.run(frame)?;
            if flow == Flow::Next {
                frame.context = parent;
            }
            Ok(flow)
        }))
    }

    /// `ImportNode::compile()`.
    fn import(&mut self, node: &Node) -> R<Statement> {
        let variable = node.get_node("var")?;
        let line = self.debug_info(&variable);
        let expr = node.get_node("expr")?;
        let template = if expr.is(NodeClass::ContextVariable) && name_of(&expr) == b"_self" {
            None
        } else {
            Some(self.expression(&expr)?)
        };
        let load_line = node.line();
        let name = self.macro_variable_name(&variable.get_node("var")?);
        let is_global = variable.attr_true("global");
        Ok(Statement::new(move |frame| {
            frame.set_line(line);
            let namespace = match &template {
                Some(template) => {
                    let template = template.eval(frame)?;
                    frame
                        .this
                        .load(frame.env, &template, load_line, None)?
                        .macro_namespace()
                }
                None => frame.this.macro_namespace(),
            };
            if is_global {
                frame.this.set_macro(&name, rt::Rc::clone(&namespace));
            }
            frame.macros.insert(name.clone(), namespace);
            Ok(())
        }))
    }

    /// `DeprecatedNode::compile()`.
    fn deprecated(&mut self, node: &Node) -> R<Statement> {
        let line = self.debug_info(node);
        let message = self.expression(&node.get_node("expr")?)?;
        let mut optional = |name: &str| match node.node(name) {
            Some(node) => self.expression(&node),
            None => Ok(Expression::constant(rt::s(b""))),
        };
        let package = optional("package")?;
        let version = optional("version")?;
        let suffix = format!(
            " in \"{}\" at line {}.",
            node.template_name().unwrap_or_default(),
            node.line()
        );
        Ok(Statement::new(move |frame| {
            frame.set_line(line);
            let message = message.eval(frame)?;
            let package = package.eval(frame)?;
            let version = version.eval(frame)?;
            rt::deprecated(&package, &version, &message, suffix.as_bytes())
        }))
    }

    /// `SandboxNode::compile()` (the deprecated `sandbox` tag): the legacy
    /// state is on while the body runs.
    fn sandbox(&mut self, node: &Node) -> R<Statement> {
        let line = self.debug_info(node);
        self.variable_name();
        let body = self.statement(&node.get_node("body")?)?;
        Ok(Statement::with_flow(move |frame| {
            frame.set_line(line);
            let sandbox = rt::sandbox::checker(frame.env)?;
            sandbox.enter_sandbox();
            let result = body.run(frame);
            sandbox.leave_sandbox();
            result
        }))
    }

    /// The slot of a `LocalVariable` (`TempNameExpression::compile()`).
    pub(super) fn local_slot(&mut self, node: &Node) -> usize {
        let name = match node.attr("name") {
            Some(Attr::Null) | None => {
                let generated = self.variable_name();
                node.set_attr("name", Attr::Str(generated.clone()));
                generated
            }
            Some(name) => name.to_php_string().unwrap_or_default(),
        };
        // apart from the generated names of the null-safe accesses
        self.slot([b"l_", name.as_slice()].concat())
    }

    /// `MacroVariable::getName()`: the `from` tag has no name for its
    /// template, so each tag gets a name of its own.
    pub(super) fn macro_variable_name(&mut self, node: &Node) -> Vec<u8> {
        if matches!(node.attr("name"), None | Some(Attr::Null)) {
            let name = self.variable_name();
            node.set_attr("name", Attr::Str(name));
        }
        name_of(node)
    }

    /// The slot of a PHP variable of the method.
    pub(super) fn slot(&mut self, name: Vec<u8>) -> usize {
        let next = self.slots.len();
        *self.slots.entry(name).or_insert(next)
    }

    /// Runs `read` for a method of the template, which has variables and
    /// debug info of its own.
    pub(super) fn method<T>(&mut self, read: impl FnOnce(&mut Self) -> R<T>) -> R<T> {
        let slots = mem::take(&mut self.slots);
        let statement_line = self.statement_line.take();
        let result = read(self);
        self.slots = slots;
        self.statement_line = statement_line;
        result
    }
}

/// A statement that runs an expression for its effects.
fn discarded(line: i64, value: Expression) -> Statement {
    Statement::new(move |frame| {
        frame.set_line(line);
        value.eval(frame).map(|_| ())
    })
}
