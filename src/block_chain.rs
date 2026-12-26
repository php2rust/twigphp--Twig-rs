//! Port of Twig\BlockChain.php: blocks composed from several templates,
//! without their bodies or macros.
//!
//! A chain lists templates (and nested chains) from the highest to the
//! lowest precedence. Each template contributes its whole lineage (its
//! parents, resolved against the render context); the first definition
//! of a block wins. The lineage is resolved again on each call until
//! every parent is fixed (a static `extends`), then the composed blocks
//! are kept.
//!
//! The environment is passed to each method, as for
//! [`TemplateWrapper`]; a chain only works with the environment that
//! made it. `streamBlock()` is not ported: output is collected
//! (decision T019, DECISIONS.md).
//!
//! Upstream: twig/twig src/BlockChain.php

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;
#[expect(
    clippy::disallowed_types,
    reason = "shared PHP object handles and template sources (see the items that use it)"
)]
use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;

use crate::environment::Environment;
use crate::error::Error;
use crate::source::Source;
use crate::template::{Blocks, Context, Template, TemplateWrapper};

/// A template of a [`BlockChain`] as the constructor takes it: a name, a
/// wrapper, a nested chain, or any other value (refused, as PHP's type
/// check does).
#[derive(Clone)]
pub enum ChainTemplate {
    /// A template name: `$env->load($name)`.
    Name(Vec<u8>),
    /// A loaded template.
    Wrapper(TemplateWrapper),
    /// A nested chain.
    Chain(Rc<BlockChain>),
    /// Anything else (a `TypeError`).
    Other(Value),
}

impl From<&str> for ChainTemplate {
    fn from(name: &str) -> Self {
        Self::Name(name.as_bytes().to_vec())
    }
}

impl From<TemplateWrapper> for ChainTemplate {
    fn from(wrapper: TemplateWrapper) -> Self {
        Self::Wrapper(wrapper)
    }
}

impl From<Rc<BlockChain>> for ChainTemplate {
    fn from(chain: Rc<BlockChain>) -> Self {
        Self::Chain(chain)
    }
}

/// A member of a chain or of its lineage: `Template|self`.
#[derive(Clone)]
enum Member {
    Template(Rc<Template>),
    Chain(Rc<BlockChain>),
}

impl Member {
    /// `===`: the same object.
    fn same(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Template(a), Self::Template(b)) => Rc::ptr_eq(a, b),
            (Self::Chain(a), Self::Chain(b)) => Rc::ptr_eq(a, b),
            _ => false,
        }
    }
}

/// What resolution caches: `$lineage`, `$blocks` and `$fixed`.
#[derive(Default)]
struct State {
    lineage: Vec<Member>,
    blocks: Blocks,
    /// Whether the lineage can no longer move, making every further
    /// resolution pointless.
    fixed: bool,
}

/// `Twig\BlockChain`.
pub struct BlockChain {
    /// [`Environment::id`] of the environment that made it.
    env_id: usize,
    templates: Vec<Member>,
    /// Default variables used to resolve dynamic parent expressions.
    context: Context,
    state: RefCell<State>,
}

impl fmt::Debug for BlockChain {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BlockChain")
            .field(
                "entry",
                &String::from_utf8_lossy(self.entry_template().name()),
            )
            .field("templates", &self.templates.len())
            .finish_non_exhaustive()
    }
}

impl BlockChain {
    /// `new BlockChain($env, $templates, $context)`: the templates from
    /// the highest to the lowest precedence.
    pub fn new(
        env: &Environment,
        templates: impl IntoIterator<Item = ChainTemplate>,
        context: Context,
    ) -> Result<Self, Error> {
        let mut members = Vec::new();
        for template in templates {
            let wrapper = match template {
                ChainTemplate::Chain(chain) => {
                    if chain.env_id != env.id() {
                        return Err(Error::logic(
                            "A block chain cannot contain a block chain from a different Twig environment.",
                        ));
                    }
                    members.push(Member::Chain(chain));
                    continue;
                }
                ChainTemplate::Name(name) => env.load(&name)?,
                ChainTemplate::Wrapper(wrapper) => wrapper,
                ChainTemplate::Other(value) => {
                    return Err(Error::exception(
                        "TypeError",
                        format!(
                            "Block chain templates must be strings, \"{}\" or \"Twig\\BlockChain\" instances, \"{}\" given.",
                            TemplateWrapper::CLASS,
                            value.debug_type()
                        ),
                    ));
                }
            };
            if !wrapper.is_owned_by(env) {
                return Err(Error::logic(
                    "A block chain cannot contain templates from different Twig environments.",
                ));
            }
            members.push(Member::Template(wrapper.unwrap_template(env)?));
        }
        if members.is_empty() {
            return Err(Error::invalid_argument(
                "A block chain requires at least one template.",
            ));
        }
        Ok(Self {
            env_id: env.id(),
            templates: members,
            context,
            state: RefCell::new(State::default()),
        })
    }

    /// `$context + $this->context + $this->env->getGlobals()`.
    fn full_context(&self, env: &Environment, mut context: Context) -> Context {
        context.union(&self.context);
        context.union(&env.globals());
        context
    }

    /// The blocks for `context`: the cached ones once the lineage is
    /// fixed.
    fn blocks_for(&self, env: &Environment, context: &Context) -> Result<Blocks, Error> {
        self.check_environment(env)?;
        if self.state.borrow().fixed {
            return Ok(self.state.borrow().blocks.clone());
        }
        self.resolve_blocks(env, context)
    }

    /// `hasBlock($name, $context)`.
    pub fn has_block(
        &self,
        env: &Environment,
        name: &[u8],
        context: Context,
    ) -> Result<bool, Error> {
        let context = self.full_context(env, context);
        Ok(self.blocks_for(env, &context)?.contains(name))
    }

    /// `getBlockNames($context)`.
    pub fn block_names(&self, env: &Environment, context: Context) -> Result<Vec<Vec<u8>>, Error> {
        let context = self.full_context(env, context);
        Ok(self.blocks_for(env, &context)?.names())
    }

    /// `renderBlock($name, $context)`.
    pub fn render_block(
        &self,
        env: &Environment,
        name: &[u8],
        context: Context,
    ) -> Result<Vec<u8>, Error> {
        let mut out = Vec::new();
        self.display_block(env, name, context, &mut out)?;
        Ok(out)
    }

    /// `displayBlock($name, $context)`: the output goes to `out`.
    pub fn display_block(
        &self,
        env: &Environment,
        name: &[u8],
        context: Context,
        out: &mut Vec<u8>,
    ) -> Result<(), Error> {
        let context = self.full_context(env, context);
        let blocks = self.blocks_for(env, &context)?;
        if !blocks.contains(name) {
            return Err(self.unknown_block(name));
        }
        self.entry_template()
            .display_block(env, name, context, &blocks, true, None, out)
    }

    /// `getBlockSource($name, $context)`: the source of the template that
    /// defines a block, and the line of its tag in that template (`None`
    /// for a template without debug info).
    #[expect(
        clippy::disallowed_types,
        reason = "the template Source is shared by its tokens, nodes, errors and template, like the PHP object"
    )]
    pub fn block_source(
        &self,
        env: &Environment,
        name: &[u8],
        context: Context,
    ) -> Result<(Arc<Source>, Option<i64>), Error> {
        let context = self.full_context(env, context);
        let blocks = self.blocks_for(env, &context)?;
        let block = blocks.get(name).ok_or_else(|| self.unknown_block(name))?;
        Ok((
            Arc::clone(block.template.source_context()),
            block.template.block_line(&block.name),
        ))
    }

    /// `throwUnknownBlock($name)`.
    fn unknown_block(&self, name: &[u8]) -> Error {
        let entry = self.entry_template();
        Error::runtime(
            format!(
                "Block \"{}\" on template \"{}\" does not exist.",
                String::from_utf8_lossy(name),
                String::from_utf8_lossy(entry.name())
            ),
            -1,
            Some(entry.source_context().clone()),
        )
    }

    /// `resolveBlocks($context)`.
    fn resolve_blocks(&self, env: &Environment, context: &Context) -> Result<Blocks, Error> {
        let (lineage, mut fixed) = self.resolve_lineage(env, context)?;
        let mut is_stale = {
            let state = self.state.borrow();
            lineage.len() != state.lineage.len()
                || lineage.iter().zip(&state.lineage).any(|(a, b)| !a.same(b))
        };
        for member in &lineage {
            let Member::Chain(chain) = member else {
                continue;
            };
            if !chain.state.borrow().fixed {
                // a nested chain that can still move may resolve to other
                // blocks on every call
                let mut nested = context.clone();
                nested.union(&chain.context);
                chain.resolve_blocks(env, &nested)?;
                is_stale = true;
            }
            fixed = fixed && chain.state.borrow().fixed;
        }
        let mut state = self.state.borrow_mut();
        state.fixed = fixed;
        if !is_stale {
            return Ok(state.blocks.clone());
        }
        let mut blocks = Blocks::new();
        for member in &lineage {
            let own = match member {
                Member::Chain(chain) => chain.state.borrow().blocks.clone(),
                Member::Template(template) => template.blocks(),
            };
            for name in own.names() {
                if !blocks.contains(&name)
                    && let Some(block) = own.get(&name)
                {
                    blocks.insert(name, block.clone());
                }
            }
        }
        state.lineage = lineage;
        state.blocks = blocks.clone();
        Ok(blocks)
    }

    /// `resolveLineage($context)`: each template and its parents, and
    /// whether they are all fixed.
    fn resolve_lineage(
        &self,
        env: &Environment,
        context: &Context,
    ) -> Result<(Vec<Member>, bool), Error> {
        let mut lineage = Vec::new();
        let mut fixed = true;
        for member in &self.templates {
            let Member::Template(template) = member else {
                lineage.push(member.clone());
                continue;
            };
            let mut seen: Vec<*const Template> = Vec::new();
            let mut template = Some(Rc::clone(template));
            while let Some(current) = template {
                if seen.contains(&Rc::as_ptr(&current)) {
                    return Err(Error::logic(format!(
                        "Circular template inheritance detected while building a block chain from \"{}\".",
                        String::from_utf8_lossy(current.name())
                    )));
                }
                seen.push(Rc::as_ptr(&current));
                lineage.push(Member::Template(Rc::clone(&current)));
                let parent = current.get_parent(env, context)?;
                fixed = fixed && current.has_fixed_parent();
                template = parent;
            }
        }
        Ok((lineage, fixed))
    }

    /// `entryTemplate()`: the first template, through nested chains.
    fn entry_template(&self) -> Rc<Template> {
        match &self.templates[0] {
            Member::Template(template) => Rc::clone(template),
            Member::Chain(chain) => chain.entry_template(),
        }
    }

    /// The environment passed to a method must be the one that made the
    /// chain (PHP keeps it in the chain).
    fn check_environment(&self, env: &Environment) -> Result<(), Error> {
        if self.env_id == env.id() {
            Ok(())
        } else {
            Err(Error::logic(
                "A block chain can only be used with the Twig environment that created it.",
            ))
        }
    }
}
