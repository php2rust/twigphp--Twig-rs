//! An interpreted template: what the class of a compiled template has.
//!
//! Upstream: none

use std::fmt;
use std::rc::Rc;
#[expect(
    clippy::disallowed_types,
    reason = "a program is shared by its templates, which can run on more than one thread"
)]
use std::sync::Arc;

use super::frame::{Expression, Frame, Statement};
use super::{Interpreter, R};
use crate::compiler::{
    embedded_modules, find_class, imports_macros, is_traitable, name_of, strip_reserved_prefix,
    used_names,
};
use crate::environment::Environment;
use crate::error::Error;
use crate::node::{Attr, Node, NodeClass};
use crate::runtime as rt;
use crate::source::Source;
use crate::template::{Blocks, CompiledTemplate, Context, Template};
use crate::twig_macro::TwigMacro;

/// A `{% use %}` tag.
struct Trait {
    template: Expression,
    line: i64,
    /// The blocks with another name: the name in the trait, the alias.
    targets: Vec<(Vec<u8>, Expression)>,
}

/// The constructor of a compiled template.
struct Constructor {
    start: Statement,
    has_parent: bool,
    traits: Vec<Trait>,
    blocks: Vec<Vec<u8>>,
    end: Statement,
}

/// `{% extends %}`.
struct Parent {
    name: Expression,
    line: i64,
    /// The name is a constant, so the parent is always the same one.
    is_constant: bool,
}

/// `doDisplay()`.
struct Display {
    imports_macros: bool,
    start: Statement,
    body: Statement,
    /// The line of the parent, and its name when it is a constant.
    parent: Option<(i64, Option<Expression>)>,
    end: Statement,
}

/// `block_<name>()`.
struct Block {
    name: Vec<u8>,
    tag_line: i64,
    line: i64,
    body: Statement,
}

/// A used name and the line of its first use.
type Used = Vec<(Vec<u8>, i64)>;

/// `CheckSecurityNode`: what the template uses.
struct Security {
    tags: Used,
    filters: Used,
    functions: Used,
    tests: Used,
    use_line: Option<i64>,
    /// PHP's line guess for an error of these methods.
    guessed_line: i64,
}

/// A template made when the program runs. It does not refer to the
/// environment it was made with, but it depends on its options and
/// extensions.
pub struct InterpretedTemplate {
    name: Vec<u8>,
    index: Option<i64>,
    source: Source,
    is_traitable: bool,
    strategy: Option<Vec<u8>>,
    constructor: Constructor,
    parent: Option<Parent>,
    display: Display,
    blocks: Vec<Block>,
    macros: Vec<TwigMacro>,
    security: Option<Security>,
}

/// The program of a template source: the template and its embedded
/// templates. A clone shares them.
#[derive(Clone)]
#[expect(
    clippy::disallowed_types,
    reason = "a program is shared by its templates, which can run on more than one thread"
)]
pub(crate) struct Program(Arc<Templates>);

struct Templates {
    /// The source that was read.
    code: Vec<u8>,
    /// The template, then its embedded templates.
    templates: Vec<InterpretedTemplate>,
}

impl fmt::Debug for Program {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Program").finish_non_exhaustive()
    }
}

/// Two programs are equal when they are the same object.
#[expect(
    clippy::disallowed_types,
    reason = "a program is shared by its templates, which can run on more than one thread"
)]
impl PartialEq for Program {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for Program {}

impl Program {
    /// Reads a source (`compileSource()`). An error has the source, as in
    /// PHP.
    #[expect(
        clippy::disallowed_types,
        reason = "the template Source is shared by its tokens, nodes, errors and template, like the PHP object"
    )]
    pub(crate) fn read(env: &Environment, source: Source) -> R<Self> {
        let shared = Arc::new(source.clone());
        let read = || -> R<Vec<InterpretedTemplate>> {
            let module = env.parse_source(source)?;
            let mut templates = vec![Interpreter::new(env).module(&module)?];
            for embedded in embedded_modules(&module) {
                templates.push(Interpreter::new(env).module(&embedded)?);
            }
            Ok(templates)
        };
        match read() {
            Ok(templates) => Ok(Self(Arc::new(Templates {
                code: shared.code().to_vec(),
                templates,
            }))),
            Err(mut error) => {
                error.set_source_context(Some(shared));
                Err(error)
            }
        }
    }

    /// Whether this is the program of this source text.
    pub(crate) fn is_of(&self, code: &[u8]) -> bool {
        self.0.code == code
    }

    /// The place of the template with this index of an `embed` tag (`None`
    /// for the template itself).
    pub(crate) fn position(&self, index: Option<i64>) -> Option<usize> {
        self.0.templates.iter().position(|t| t.index == index)
    }

    /// The template at this place.
    pub(crate) fn template(&self, position: usize) -> &InterpretedTemplate {
        &self.0.templates[position]
    }
}

/// Runs the body of a method, and gives its line to an error
/// (`handleException()`).
fn run_method<T>(
    env: &Environment,
    this: &Rc<Template>,
    context: Context,
    blocks: &Blocks,
    out: &mut Vec<u8>,
    body: impl FnOnce(&mut Frame<'_>) -> R<T>,
) -> R<T> {
    let mut frame = Frame::new(env, this, context, blocks, out);
    let result = body(&mut frame);
    rt::guess(result, frame.line(), this)
}

/// The names as [`rt::sandbox`] takes them.
fn borrowed(used: &Used) -> Vec<(&[u8], i64)> {
    used.iter()
        .map(|(name, line)| (name.as_slice(), *line))
        .collect()
}

impl Interpreter<'_> {
    /// `ModuleNode::compile()`. The methods are read in the order of the
    /// compiled class.
    fn module(&mut self, module: &Node) -> R<InterpretedTemplate> {
        let source = module
            .source_context()
            .ok_or_else(|| Error::logic("A module node has a source."))?;
        let code: &[u8] = if self.env.is_debug() {
            source.code()
        } else {
            b""
        };
        let strategy = module
            .attr("strategy")
            .filter(|strategy| !matches!(strategy, Attr::Bool(false)))
            .map(|strategy| strategy.to_php_string().unwrap_or_default());
        let constructor = self.constructor(module)?;
        let parent = match module.node("parent") {
            Some(parent) => Some(self.method(|i| {
                let line = i.debug_info(&parent);
                Ok(Parent {
                    name: i.expression(&parent)?,
                    line,
                    is_constant: parent.is(NodeClass::ConstantExpression),
                })
            })?),
            None => None,
        };
        let display = self.display(module)?;
        let mut blocks = Vec::new();
        for (key, block) in module.get_node("blocks")?.children() {
            blocks.push(self.block(key.to_php_string(), &block)?);
        }
        let mut macros = Vec::new();
        for (_, node) in module.get_node("macros")?.children() {
            macros.push(self.macro_tag(&node)?);
        }
        let security = find_class(&module.get_node("class_end")?, NodeClass::CheckSecurityNode)
            .map(|check| {
                let (tags, use_line) = used_names(&check, "usedTags");
                Security {
                    tags,
                    filters: used_names(&check, "usedFilters").0,
                    functions: used_names(&check, "usedFunctions").0,
                    tests: used_names(&check, "usedTests").0,
                    use_line,
                    guessed_line: self.last_debug_line,
                }
            });
        Ok(InterpretedTemplate {
            name: source.name().as_bytes().to_vec(),
            index: module.attr("index").and_then(|a| a.as_int()),
            source: Source::with_path(code.to_vec(), source.name(), source.path().to_vec()),
            is_traitable: is_traitable(module)?,
            strategy,
            constructor,
            parent,
            display,
            blocks,
            macros,
            security,
        })
    }

    fn constructor(&mut self, module: &Node) -> R<Constructor> {
        self.method(|i| {
            let start = i.statement(&module.get_node("constructor_start")?)?;
            let mut traits = Vec::new();
            for (_, node) in module.get_node("traits")?.children() {
                let template = node.get_node("template")?;
                let line = i.debug_info(&template);
                let template = i.expression(&template)?;
                let mut targets = Vec::new();
                for (key, alias) in node.get_node("targets")?.children() {
                    targets.push((key.to_php_string(), i.expression(&alias)?));
                }
                traits.push(Trait {
                    template,
                    line,
                    targets,
                });
            }
            Ok(Constructor {
                start,
                has_parent: module.has_node("parent"),
                traits,
                blocks: module
                    .get_node("blocks")?
                    .children()
                    .into_iter()
                    .map(|(key, _)| key.to_php_string())
                    .collect(),
                end: i.statement(&module.get_node("constructor_end")?)?,
            })
        })
    }

    fn display(&mut self, module: &Node) -> R<Display> {
        let body = module.get_node("body")?;
        self.method(|i| {
            Ok(Display {
                imports_macros: imports_macros(&body),
                start: i.statement(&module.get_node("display_start")?)?,
                body: i.statement(&body)?,
                parent: match module.node("parent") {
                    Some(parent) => {
                        let line = i.debug_info(&parent);
                        let name = if parent.is(NodeClass::ConstantExpression) {
                            Some(i.expression(&parent)?)
                        } else {
                            None
                        };
                        Some((line, name))
                    }
                    None => None,
                },
                end: i.statement(&module.get_node("display_end")?)?,
            })
        })
    }

    fn block(&mut self, name: Vec<u8>, node: &Node) -> R<Block> {
        let tag_line = node.line();
        // the parser wraps each block in a `BodyNode`
        let node = if node.is(NodeClass::BodyNode) {
            node.node(0i64).unwrap_or_else(|| node.clone())
        } else {
            node.clone()
        };
        self.method(|i| {
            let line = i.debug_info(&node);
            Ok(Block {
                name,
                tag_line,
                line,
                body: i.statement(&node.get_node("body")?)?,
            })
        })
    }

    /// `MacroNode::compile()`.
    fn macro_tag(&mut self, node: &Node) -> R<TwigMacro> {
        let name = name_of(node);
        let variadic_name = node
            .attr("variadic_name")
            .filter(|a| !matches!(a, Attr::Null))
            .and_then(|a| a.to_php_string());
        let is_variadic = variadic_name.is_some();
        let bucket = variadic_name.unwrap_or_else(|| b"varargs".to_vec());
        let mut signature = Vec::new();
        let (line, parameters, body) = self.method(|i| {
            let line = i.debug_info(node);
            let mut parameters = Vec::new();
            for (key, default) in node.get_node("arguments")?.key_value_pairs() {
                let name = strip_reserved_prefix(&name_of(&key));
                signature.push((name.clone(), !default.attr_true("is_implicit")));
                parameters.push((name, i.expression(&default)?));
            }
            Ok((line, parameters, i.capture(&node.get_node("body")?)?))
        })?;
        let run = move |this: &Rc<Template>,
                        env: &Environment,
                        arguments: Vec<Option<rt::Value>>,
                        varargs: rt::PhpArray|
              -> R<rt::Value> {
            let blocks = Blocks::new();
            let mut out = Vec::new();
            run_method(env, this, Context::new(), &blocks, &mut out, |frame| {
                frame.set_line(line);
                let mut arguments = arguments.into_iter();
                for (name, default) in &parameters {
                    let value = match arguments.next().flatten() {
                        Some(value) => value,
                        None => default.eval(frame)?,
                    };
                    rt::set(&mut frame.context, name, value);
                }
                rt::set(&mut frame.context, &bucket, rt::Value::Array(varargs));
                frame.context.union(&env.globals());
                body.eval(frame)
            })
        };
        let signature: Vec<(&[u8], bool)> = signature
            .iter()
            .map(|(name, has_default)| (name.as_slice(), *has_default))
            .collect();
        Ok(TwigMacro::interpreted(&name, run, &signature, is_variadic))
    }
}

impl Trait {
    /// The blocks of the trait, under the names that the `use` tag gives
    /// them.
    fn blocks(&self, frame: &mut Frame<'_>) -> R<Blocks> {
        frame.set_line(self.line);
        let name = self.template.eval(frame)?;
        let template = frame.this.load(frame.env, &name, self.line, None)?;
        if !template.is_traitable() {
            let message = [
                b"Template \"".as_slice(),
                &rt::bytes(&name)?,
                b"\" cannot be used as a trait.",
            ]
            .concat();
            return Err(rt::runtime_error(message, self.line, frame.this));
        }
        let mut blocks = template.blocks();
        for (name_in_trait, alias) in &self.targets {
            let Some(block) = blocks.get(name_in_trait).cloned() else {
                let message = [
                    b"Block \"".as_slice(),
                    name_in_trait,
                    b"\" is not defined in trait \"",
                    &rt::bytes(&name)?,
                    b"\".",
                ]
                .concat();
                return Err(rt::runtime_error(message, self.line, frame.this));
            };
            let alias = rt::bytes(&alias.eval(frame)?)?;
            blocks.insert(alias.clone(), block);
            blocks.remove(name_in_trait);
            frame.this.set_trait_alias(alias, name_in_trait.clone());
        }
        Ok(blocks)
    }
}

impl CompiledTemplate for InterpretedTemplate {
    fn template_name(&self) -> &[u8] {
        &self.name
    }

    fn source_context(&self) -> Source {
        self.source.clone()
    }

    fn is_traitable(&self) -> bool {
        self.is_traitable
    }

    fn default_escape_strategy(&self) -> Option<&[u8]> {
        self.strategy.as_deref()
    }

    fn construct(&self, this: &Rc<Template>, env: &Environment) -> R<()> {
        let constructor = &self.constructor;
        let (no_blocks, mut out) = (Blocks::new(), Vec::new());
        run_method(env, this, Context::new(), &no_blocks, &mut out, |frame| {
            constructor.start.run(frame)?;
            if !constructor.has_parent {
                this.set_parent(None);
            }
            let mut blocks = Blocks::new();
            if !constructor.traits.is_empty() {
                this.ensure_traits_allowed(env)?;
                for used in &constructor.traits {
                    blocks = blocks.merge(&used.blocks(frame)?);
                }
                this.set_traits(blocks.clone());
            }
            for name in &constructor.blocks {
                blocks.insert(name.clone(), this.block_ref(name));
            }
            this.set_blocks(blocks);
            constructor.end.run(frame)?;
            Ok(())
        })
    }

    fn do_get_parent(
        &self,
        this: &Rc<Template>,
        env: &Environment,
        context: &Context,
    ) -> R<Option<Rc<Template>>> {
        let Some(parent) = &self.parent else {
            return Ok(None);
        };
        let (no_blocks, mut out) = (Blocks::new(), Vec::new());
        run_method(env, this, context.clone(), &no_blocks, &mut out, |frame| {
            frame.set_line(parent.line);
            let name = parent.name.eval(frame)?;
            if parent.is_constant
                && let Some(known) = this.fixed_parent()
            {
                return Ok(Some(known));
            }
            let template = this.load(env, &name, parent.line, None)?;
            if parent.is_constant {
                this.set_parent(Some(Rc::clone(&template)));
            }
            Ok(Some(template))
        })
    }

    fn do_display(
        &self,
        this: &Rc<Template>,
        env: &Environment,
        context: Context,
        blocks: &Blocks,
        out: &mut Vec<u8>,
    ) -> R<()> {
        let display = &self.display;
        run_method(env, this, context, blocks, out, |frame| {
            // the macros imported in the body are reset when no render of
            // the template is in progress anymore
            let _render = display.imports_macros.then(|| this.begin_render());
            display.start.run(frame)?;
            display.body.run(frame)?;
            if let Some((line, name)) = &display.parent {
                frame.set_line(*line);
                let parent = if let Some(name) = name {
                    let name = name.eval(frame)?;
                    let parent = this.load(env, &name, *line, None)?;
                    this.set_parent(Some(Rc::clone(&parent)));
                    parent
                } else {
                    this.get_parent(env, &frame.context)?.ok_or_else(|| {
                        Error::exception("Error", "Call to a member function unwrap() on false")
                    })?
                };
                let context = frame.context.clone();
                parent.display(env, context, &this.blocks().merge(blocks), frame.out)?;
            }
            display.end.run(frame)?;
            Ok(())
        })
    }

    fn call_block(
        &self,
        name: &[u8],
        this: &Rc<Template>,
        env: &Environment,
        context: Context,
        blocks: &Blocks,
        out: &mut Vec<u8>,
    ) -> R<()> {
        let Some(block) = self.blocks.iter().find(|block| block.name == name) else {
            return Err(Error::logic(format!(
                "Block \"{}\" is not a method of this template.",
                String::from_utf8_lossy(name)
            )));
        };
        run_method(env, this, context, blocks, out, |frame| {
            frame.set_line(block.line);
            block.body.run(frame).map(|_| ())
        })
    }

    fn block_line(&self, name: &[u8]) -> Option<i64> {
        self.blocks
            .iter()
            .find(|block| block.name == name)
            .map(|block| block.tag_line)
    }

    fn load_declared_macros(&self) -> Vec<TwigMacro> {
        self.macros.clone()
    }

    fn ensure_security_checked(&self, this: &Rc<Template>, env: &Environment) -> R<()> {
        let Some(security) = &self.security else {
            return Ok(());
        };
        let checked = rt::sandbox::ensure_security_checked(
            env,
            this.source(),
            &borrowed(&security.tags),
            &borrowed(&security.filters),
            &borrowed(&security.functions),
            &borrowed(&security.tests),
        );
        rt::guess(checked, security.guessed_line, this)
    }

    fn check_traits_allowed(&self, this: &Rc<Template>, env: &Environment) -> R<()> {
        let Some(security) = &self.security else {
            return Ok(());
        };
        let Some(line) = security.use_line else {
            return Ok(());
        };
        let checked = rt::sandbox::check_traits_allowed(env, this.source(), line);
        rt::guess(checked, security.guessed_line, this)
    }
}
