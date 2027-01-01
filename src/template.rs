//! Port of Twig\Template.php and Twig\TemplateWrapper.php: a loaded
//! template, its blocks, parents and traits, and the public wrapper.
//!
//! PHP generates one class per template that extends `Template`; here the
//! compiler emits a type that implements [`CompiledTemplate`] (the
//! methods the PHP subclass overrides), and [`Template`] holds the state
//! of the instance (`$parent`, `$blocks`, `$traits`, `$macros`, ...) and
//! the methods of the base class. Output goes to a byte buffer instead of
//! a generator (`yield`). PHP's `handleException()` guesses the line of an
//! error from the backtrace; compiled functions give the line of the last
//! debug info they passed instead ([`Error::guess_line`]).
//!
//! PHP's call stack holds the `Template` objects whose methods run
//! (`debug_backtrace()` gives them, and ux-twig-component's `BlockStack`
//! reads them). Rust's call stack holds no objects, so the methods that
//! run template code put their template on a call stack of their own
//! while they run: [`backtrace`] gives it.
//!
//! Not ported: `use_yield` (output is always collected), `loadTemplate()`
//! (deprecated).
//!
//! Upstream: twig/twig src/Template.php src/TemplateWrapper.php

use std::cell::{Cell, OnceCell, RefCell};
use std::collections::HashMap;
use std::ops::Deref;
use std::rc::{Rc, Weak};
#[expect(
    clippy::disallowed_types,
    reason = "shared PHP object handles and template sources (see the items that use it)"
)]
use std::sync::Arc;
use std::{fmt, ptr};

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Thrown, Value};

use crate::environment::Environment;
use crate::error::Error;
use crate::interpreter::Program;
use crate::loader::TemplateLoader;
use crate::macro_namespace::MacroNamespace;
use crate::runtime::core;
use crate::source::Source;
use crate::twig_macro::TwigMacro;

thread_local! {
    /// The templates whose methods run, outermost first, each with the
    /// template line of the statement it runs (-1 before the first).
    static CALL_STACK: RefCell<Vec<(Rc<Template>, i64)>> = const { RefCell::new(Vec::new()) };
}

/// The `Template` objects on the call stack, innermost first.
///
/// PHP's `debug_backtrace(DEBUG_BACKTRACE_PROVIDE_OBJECT)` lists them: the
/// template of each `yield()` / `display()`, `yieldBlock()`,
/// `yieldParentBlock()`, `block_<name>()` and `macro_<name>()` that runs.
///
/// PHP lists one frame for each method call, so a template is often
/// there two or more times in a row (`yield()`, then `doDisplay()`); here
/// it is there once for each of the methods above. The order of the
/// templates is the same.
#[must_use]
pub fn backtrace() -> Vec<Rc<Template>> {
    CALL_STACK.with_borrow(|stack| stack.iter().rev().map(|(t, _)| Rc::clone(t)).collect())
}

/// The innermost template on the call stack, with the template line of
/// the statement it runs.
///
/// PHP finds them from the first `Template` of `debug_backtrace()` and
/// the line of its frame mapped through `getDebugInfo()` (as
/// `Twig\Error\Error::guessTemplateInfo()` does). The line is -1 before
/// the template's first statement.
#[must_use]
pub fn current_line() -> Option<(Rc<Template>, i64)> {
    CALL_STACK.with_borrow(|stack| stack.last().map(|(t, line)| (Rc::clone(t), *line)))
}

/// Records `line` as the line of the innermost template on the call
/// stack: compiled code calls it at each statement (`addDebugInfo()`).
pub(crate) fn set_current_line(line: i64) {
    CALL_STACK.with_borrow_mut(|stack| {
        if let Some((_, current)) = stack.last_mut() {
            *current = line;
        }
    });
}

/// A template on [`backtrace`] while one of its methods runs: it leaves
/// the call stack when the frame is dropped.
#[must_use]
pub(crate) struct Frame(());

impl Frame {
    /// Puts `template` on the call stack.
    pub(crate) fn enter(template: Rc<Template>) -> Self {
        CALL_STACK.with_borrow_mut(|stack| stack.push((template, -1)));
        Self(())
    }
}

impl Drop for Frame {
    fn drop(&mut self) {
        CALL_STACK.with_borrow_mut(|stack| {
            stack.pop();
        });
    }
}

/// A template context: PHP's `array $context`.
pub type Context = PhpArray;

/// `Template::ANY_CALL`.
pub const ANY_CALL: &str = "any";
/// `Template::ARRAY_CALL`.
pub const ARRAY_CALL: &str = "array";
/// `Template::METHOD_CALL`.
pub const METHOD_CALL: &str = "method";

/// A block: `[$template, 'block_<name>']`; `name` is the `<name>` part of
/// the method, which stays the same when a trait renames the block.
#[derive(Clone)]
pub struct BlockRef {
    pub template: Rc<Template>,
    pub name: Vec<u8>,
}

/// An array of blocks, `name => [$template, $method]`, in PHP's order.
///
/// A copy shares the blocks until one of both changes, as an array of PHP:
/// each block that a template shows gets a copy.
#[derive(Clone, Default)]
pub struct Blocks(Rc<Vec<(Vec<u8>, BlockRef)>>);

impl Blocks {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// `isset($blocks[$name])`.
    #[must_use]
    pub fn contains(&self, name: &[u8]) -> bool {
        self.get(name).is_some()
    }

    /// `$blocks[$name]`.
    #[must_use]
    pub fn get(&self, name: &[u8]) -> Option<&BlockRef> {
        self.0.iter().find(|(n, _)| n == name).map(|(_, b)| b)
    }

    /// `$blocks[$name] = $block`: a new name goes last, a known one keeps
    /// its place.
    pub fn insert(&mut self, name: impl Into<Vec<u8>>, block: BlockRef) {
        let name = name.into();
        let held = Rc::make_mut(&mut self.0);
        if let Some(slot) = held.iter_mut().find(|(n, _)| *n == name) {
            slot.1 = block;
        } else {
            held.push((name, block));
        }
    }

    /// `unset($blocks[$name])`.
    pub fn remove(&mut self, name: &[u8]) -> Option<BlockRef> {
        let i = self.0.iter().position(|(n, _)| n == name)?;
        Some(Rc::make_mut(&mut self.0).remove(i).1)
    }

    /// `array_merge($this, $other)`.
    #[must_use]
    pub fn merge(&self, other: &Self) -> Self {
        let mut merged = self.clone();
        for (name, block) in &*other.0 {
            merged.insert(name.clone(), block.clone());
        }
        merged
    }

    /// `foreach ($blocks as $name => $block)`, in order.
    pub fn iter(&self) -> impl Iterator<Item = (&[u8], &BlockRef)> {
        self.0.iter().map(|(n, b)| (n.as_slice(), b))
    }

    /// `array_keys($blocks)`.
    #[must_use]
    pub fn names(&self) -> Vec<Vec<u8>> {
        self.0.iter().map(|(n, _)| n.clone()).collect()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// The `$blocks` or `$traits` property of a template.
///
/// A block of the template itself is held without its template: PHP's
/// garbage collector frees the cycle of a `Template` whose blocks hold
/// `[$this, ...]`, but an [`Rc`] that holds itself is never freed.
#[derive(Default)]
struct HeldBlocks(Vec<(Vec<u8>, HeldBlock)>);

/// A block of [`HeldBlocks`]: a [`BlockRef`], with `None` for the template
/// that holds it.
struct HeldBlock {
    template: Option<Rc<Template>>,
    name: Vec<u8>,
}

impl HeldBlock {
    /// The block, with `this` as the template that holds it.
    fn resolve(&self, this: &Rc<Template>) -> BlockRef {
        BlockRef {
            template: Rc::clone(self.template.as_ref().unwrap_or(this)),
            name: self.name.clone(),
        }
    }
}

impl HeldBlocks {
    /// The blocks as `this` holds them.
    fn new(blocks: Blocks, this: &Rc<Template>) -> Self {
        Self(
            Rc::unwrap_or_clone(blocks.0)
                .into_iter()
                .map(|(name, block)| {
                    let held = HeldBlock {
                        template: (!Rc::ptr_eq(&block.template, this)).then_some(block.template),
                        name: block.name,
                    };
                    (name, held)
                })
                .collect(),
        )
    }

    /// `isset($blocks[$name])`.
    fn contains(&self, name: &[u8]) -> bool {
        self.0.iter().any(|(n, _)| n == name)
    }

    /// `$blocks[$name]`.
    fn get(&self, name: &[u8], this: &Rc<Template>) -> Option<BlockRef> {
        self.0
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, block)| block.resolve(this))
    }

    /// The whole array.
    fn resolve(&self, this: &Rc<Template>) -> Blocks {
        Blocks(Rc::new(
            self.0
                .iter()
                .map(|(name, block)| (name.clone(), block.resolve(this)))
                .collect(),
        ))
    }

    /// `array_keys($blocks)`.
    fn names(&self) -> impl Iterator<Item = Vec<u8>> {
        self.0.iter().map(|(name, _)| name.clone())
    }
}

/// The macro namespaces of a template, `$this->macros` and the `$macros`
/// local variable: name => `MacroNamespace`.
pub type Macros = HashMap<Vec<u8>, Rc<MacroNamespace>>;

/// What the PHP subclass a template compiles to defines; implemented by
/// generated code.
pub trait CompiledTemplate: Sync {
    /// `getTemplateName()`.
    fn template_name(&self) -> &[u8];

    /// `getSourceContext()`.
    fn source_context(&self) -> Source;

    /// `isTraitable()`.
    fn is_traitable(&self) -> bool {
        true
    }

    /// `getDefaultEscapeStrategy()`; `None` for `false`.
    fn default_escape_strategy(&self) -> Option<&[u8]> {
        None
    }

    /// The constructor: `$this->parent`, `$this->traits` and
    /// `$this->blocks`.
    fn construct(&self, this: &Rc<Template>, env: &Environment) -> Result<(), Error>;

    /// `doGetParent()`; `None` for `false`.
    fn do_get_parent(
        &self,
        this: &Rc<Template>,
        env: &Environment,
        context: &Context,
    ) -> Result<Option<Rc<Template>>, Error> {
        let _ = (this, env, context);
        Ok(None)
    }

    /// `doDisplay()`.
    fn do_display(
        &self,
        this: &Rc<Template>,
        env: &Environment,
        context: Context,
        blocks: &Blocks,
        out: &mut Vec<u8>,
    ) -> Result<(), Error>;

    /// `$this->block_<name>($context, $blocks)`.
    fn call_block(
        &self,
        name: &[u8],
        this: &Rc<Template>,
        env: &Environment,
        context: Context,
        blocks: &Blocks,
        out: &mut Vec<u8>,
    ) -> Result<(), Error>;

    /// The template line of the tag of `block_<name>()`; `None` for a
    /// template without debug info (`getTemplateLineForCodeLine()`).
    fn block_line(&self, name: &[u8]) -> Option<i64> {
        let _ = name;
        None
    }

    /// `loadDeclaredMacros()`.
    fn load_declared_macros(&self) -> Vec<TwigMacro> {
        Vec::new()
    }

    /// `ensureSecurityChecked()`: the sandbox check of what the template
    /// uses (generated for a template compiled with the sandbox
    /// extension).
    fn ensure_security_checked(&self, this: &Rc<Template>, env: &Environment) -> Result<(), Error> {
        let _ = (this, env);
        Ok(())
    }

    /// `checkTraitsAllowed()`: the sandbox check of the `use` tag.
    fn check_traits_allowed(&self, this: &Rc<Template>, env: &Environment) -> Result<(), Error> {
        let _ = (this, env);
        Ok(())
    }
}

/// The class of a template: compiled by rustc, or read at run time.
#[derive(Clone)]
pub(crate) enum TemplateClass {
    Compiled(&'static dyn CompiledTemplate),
    /// The template at this place of the program.
    Interpreted(Program, usize),
}

impl TemplateClass {
    /// Whether both are the same class (`static::class`).
    fn is_same(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Compiled(a), Self::Compiled(b)) => ptr::eq(*a, *b),
            (Self::Interpreted(a, i), Self::Interpreted(b, j)) => a == b && i == j,
            _ => false,
        }
    }

    /// The program of a template that was read at run time.
    pub(crate) const fn program(&self) -> Option<&Program> {
        match self {
            Self::Interpreted(program, _) => Some(program),
            Self::Compiled(_) => None,
        }
    }
}

impl Deref for TemplateClass {
    type Target = dyn CompiledTemplate;

    fn deref(&self) -> &Self::Target {
        match self {
            Self::Compiled(compiled) => *compiled,
            Self::Interpreted(program, position) => program.template(*position),
        }
    }
}

/// An instance of a compiled template (`Twig\Template`).
#[expect(
    clippy::disallowed_types,
    reason = "the template Source is shared by its tokens, nodes, errors and template, like the PHP object"
)]
pub struct Template {
    compiled: TemplateClass,
    /// [`Environment::id`] of the environment that loaded it.
    env_id: usize,
    /// The index of an embedded template (`loadTemplate()`'s `$index`).
    index: Option<i64>,
    source: Arc<Source>,
    this: Weak<Self>,
    /// `$this->parent`: `None` is null (not resolved yet), `Some(None)`
    /// is `false`.
    #[allow(clippy::option_option)]
    parent: RefCell<Option<Option<Rc<Self>>>>,
    parents: RefCell<Vec<(Vec<u8>, Rc<Self>)>>,
    blocks: RefCell<HeldBlocks>,
    traits: RefCell<HeldBlocks>,
    trait_aliases: RefCell<HashMap<Vec<u8>, Vec<u8>>>,
    macros: RefCell<Macros>,
    /// `$this->activeRenders`: the renders in progress of a template that
    /// imports macros in its body.
    active_renders: Cell<usize>,
    /// `$this->loader`: the loader of the environment when the template
    /// was made.
    loader: Option<Rc<dyn TemplateLoader>>,
    /// `$this->macroNamespace`: weak, because the namespace holds the
    /// template.
    macro_namespace: RefCell<Weak<MacroNamespace>>,
    /// The macros of the namespace, kept when the namespace is freed.
    declared_macros: OnceCell<Rc<[TwigMacro]>>,
}

/// A render in progress of a template that imports macros in its body:
/// the macros are reset when the last one ends, also with an error.
#[must_use]
pub struct ActiveRender(Rc<Template>);

impl Drop for ActiveRender {
    fn drop(&mut self) {
        let left = self.0.active_renders.get().saturating_sub(1);
        self.0.active_renders.set(left);
        if left == 0 {
            self.0.macros.borrow_mut().clear();
        }
    }
}

impl fmt::Debug for Template {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Template")
            .field("name", &String::from_utf8_lossy(self.name()))
            .finish_non_exhaustive()
    }
}

impl Template {
    /// `new $cls($env)`.
    pub fn new(
        compiled: &'static dyn CompiledTemplate,
        env: &Environment,
        index: Option<i64>,
    ) -> Result<Rc<Self>, Error> {
        Self::of_class(TemplateClass::Compiled(compiled), env, index)
    }

    /// [`Self::new`] for both kinds of class.
    #[expect(
        clippy::disallowed_types,
        reason = "php-value's Object is Arc<dyn PhpObject>: PHP object handles are shared"
    )]
    pub(crate) fn of_class(
        class: TemplateClass,
        env: &Environment,
        index: Option<i64>,
    ) -> Result<Rc<Self>, Error> {
        let source = Arc::new(class.source_context());
        let template = Rc::new_cyclic(|this| Self {
            compiled: class,
            env_id: env.id(),
            index,
            source,
            this: this.clone(),
            parent: RefCell::new(None),
            parents: RefCell::new(Vec::new()),
            blocks: RefCell::default(),
            traits: RefCell::default(),
            trait_aliases: RefCell::new(HashMap::new()),
            macros: RefCell::new(Macros::new()),
            active_renders: Cell::new(0),
            loader: env.loader(),
            macro_namespace: RefCell::default(),
            declared_macros: OnceCell::new(),
        });
        template.compiled.construct(&template, env)?;
        Ok(template)
    }

    fn rc(&self) -> Rc<Self> {
        // `self` is always inside the Rc built by `new`.
        self.this
            .upgrade()
            .unwrap_or_else(|| unreachable!("a template lives in an Rc"))
    }

    /// `getTemplateName()`.
    pub fn name(&self) -> &[u8] {
        self.compiled.template_name()
    }

    /// The index of an embedded template, `None` for a template of its
    /// own: the `N` of PHP's class name `__TwigTemplate_<hash>___N`
    /// (ux-twig-component's `BlockStack` reads it).
    #[must_use]
    pub const fn index(&self) -> Option<i64> {
        self.index
    }

    /// Whether this is an instance of `compiled` (PHP's same class).
    #[must_use]
    pub fn is_compiled_from(&self, compiled: &'static dyn CompiledTemplate) -> bool {
        self.is_of_class(&TemplateClass::Compiled(compiled))
    }

    /// [`Self::is_compiled_from`] for both kinds of class.
    pub(crate) fn is_of_class(&self, class: &TemplateClass) -> bool {
        self.compiled.is_same(class)
    }

    /// The program of a template that was read at run time.
    pub(crate) const fn program(&self) -> Option<&Program> {
        self.compiled.program()
    }

    /// `getSourceContext()` (the `$this->source` property). Its path may
    /// not be known yet: see [`Self::source_context`].
    #[expect(
        clippy::disallowed_types,
        reason = "the template Source is shared by its tokens, nodes, errors and template, like the PHP object"
    )]
    pub const fn source(&self) -> &Arc<Source> {
        &self.source
    }

    /// `getSourceContext()`, with its path.
    #[expect(
        clippy::disallowed_types,
        reason = "the template Source is shared by its tokens, nodes, errors and template, like the PHP object"
    )]
    pub fn source_context(&self) -> &Arc<Source> {
        self.source.resolve_path(|| self.source_path());
        &self.source
    }

    /// `getSourcePath()`: the path as the loader the template was made
    /// with resolves it. It is needed when an error is reported, so a
    /// failing loader gives no path instead of another error.
    fn source_path(&self) -> Vec<u8> {
        self.loader
            .as_ref()
            .and_then(|loader| loader.source_context(self.name()).ok())
            .map_or_default(|source| source.path().to_vec())
    }

    /// Starts a render of a template that imports macros in its body.
    pub fn begin_render(&self) -> ActiveRender {
        self.active_renders.update(|renders| renders + 1);
        ActiveRender(self.rc())
    }

    /// The template line of the tag of a block (its `block_<name>`
    /// method), when the compiled template has debug info.
    #[must_use]
    pub fn block_line(&self, name: &[u8]) -> Option<i64> {
        self.compiled.block_line(name)
    }

    /// `getDefaultEscapeStrategy()`.
    pub fn default_escape_strategy(&self) -> Option<&[u8]> {
        self.compiled.default_escape_strategy()
    }

    /// `isTraitable()`.
    pub fn is_traitable(&self) -> bool {
        self.compiled.is_traitable()
    }

    /// `hasFixedParent()`.
    pub fn has_fixed_parent(&self) -> bool {
        self.parent.borrow().is_some()
    }

    /// `getBlocks()`.
    pub fn blocks(&self) -> Blocks {
        self.blocks.borrow().resolve(&self.rc())
    }

    /// `$this->blocks = ...` (constructor).
    pub fn set_blocks(&self, blocks: Blocks) {
        *self.blocks.borrow_mut() = HeldBlocks::new(blocks, &self.rc());
    }

    /// `$this->traits = ...` (constructor).
    pub fn set_traits(&self, traits: Blocks) {
        *self.traits.borrow_mut() = HeldBlocks::new(traits, &self.rc());
    }

    /// `$this->traitAliases[$alias] = $name` (constructor).
    pub fn set_trait_alias(&self, alias: Vec<u8>, name: Vec<u8>) {
        self.trait_aliases.borrow_mut().insert(alias, name);
    }

    /// `$this->parent = $parent` (`false` is `None`).
    pub fn set_parent(&self, parent: Option<Rc<Self>>) {
        *self.parent.borrow_mut() = Some(parent);
    }

    /// `$this->parent` when it is resolved and not `false`.
    pub fn fixed_parent(&self) -> Option<Rc<Self>> {
        self.parent.borrow().clone().flatten()
    }

    /// A block of this template: `[$this, 'block_<name>']`.
    pub fn block_ref(&self, name: &[u8]) -> BlockRef {
        BlockRef {
            template: self.rc(),
            name: name.to_vec(),
        }
    }

    /// `$this->macros` (copied into `$macros` at the start of each method).
    pub fn macros(&self) -> Macros {
        self.macros.borrow().clone()
    }

    /// `$this->macros[$name] = $namespace`.
    pub fn set_macro(&self, name: &[u8], namespace: Rc<MacroNamespace>) {
        self.macros.borrow_mut().insert(name.to_vec(), namespace);
    }

    /// `getParent()`.
    pub fn get_parent(
        &self,
        env: &Environment,
        context: &Context,
    ) -> Result<Option<Rc<Self>>, Error> {
        if let Some(parent) = self.parent.borrow().clone() {
            return Ok(parent);
        }
        // a dynamic parent name runs template code: check the sandbox
        // policy first
        self.ensure_security_checked(env)?;
        let parent = self
            .compiled
            .do_get_parent(&self.rc(), env, context)
            .map_err(|e| self.handle_exception(e, -1))?;
        let Some(parent) = parent else {
            return Ok(None);
        };
        let name = parent.name().to_vec();
        let mut parents = self.parents.borrow_mut();
        if let Some(slot) = parents.iter_mut().find(|(n, _)| *n == name) {
            slot.1 = Rc::clone(&parent);
        } else {
            parents.push((name, Rc::clone(&parent)));
        }
        Ok(Some(parent))
    }

    /// `ensureSecurityChecked()`.
    pub fn ensure_security_checked(&self, env: &Environment) -> Result<(), Error> {
        self.compiled.ensure_security_checked(&self.rc(), env)
    }

    /// `ensureTraitsAllowed()`: called by the constructor before it loads
    /// the traits.
    pub fn ensure_traits_allowed(&self, env: &Environment) -> Result<(), Error> {
        self.compiled
            .check_traits_allowed(&self.rc(), env)
            .map_err(|e| self.handle_exception(e, -1))
    }

    /// `handleException()` for errors that leave a method without a line
    /// to guess from.
    fn handle_exception(&self, error: Error, line: i64) -> Error {
        error.guess_line(line, self.source_context())
    }

    /// `load()`: a template name, a `TemplateWrapper` or an array of
    /// names (`resolveTemplate()`), with the line to report on a loader
    /// error (-1: guess).
    #[expect(
        clippy::disallowed_types,
        reason = "php-value's Object is Arc<dyn PhpObject>: PHP object handles are shared"
    )]
    pub fn load(
        &self,
        env: &Environment,
        template: &Value,
        line: i64,
        index: Option<i64>,
    ) -> Result<Rc<Self>, Error> {
        let loaded = match template {
            Value::Array(names) => env
                .resolve_template(names)
                .and_then(|w| w.unwrap_template(env)),
            Value::Object(o) if o.downcast_ref::<TemplateWrapper>().is_some() => o
                .downcast_ref::<TemplateWrapper>()
                .map_or_else(|| unreachable!(), |w| w.unwrap_template(env)),
            other => {
                let name = core::string_argument(other)?;
                match self.program() {
                    // `$template === $this->getTemplateName()`: the class of
                    // this template, which the loader may not know
                    Some(program) if name.as_bytes() == self.name() => {
                        env.load_program(program, name.as_bytes(), index)
                    }
                    _ => env.load_template(name.as_bytes(), index),
                }
            }
        };
        loaded.map_err(|mut e| {
            if e.source_context().is_none() {
                e.set_source_context(Some(Arc::clone(&self.source)));
            }
            if e.template_line() > 0 {
                return e;
            }
            if line != -1 {
                e.set_template_line(line);
            }
            e
        })
    }

    /// `hasBlock()`.
    pub fn has_block(
        &self,
        env: &Environment,
        name: &[u8],
        context: &Context,
        blocks: &Blocks,
    ) -> Result<bool, Error> {
        if let Some(block) = blocks.get(name) {
            let _ = block;
            return Ok(true);
        }
        if self.blocks.borrow().contains(name) {
            return Ok(true);
        }
        if let Some(parent) = self.get_parent(env, context)? {
            return parent.has_block(env, name, context, &Blocks::new());
        }
        Ok(false)
    }

    /// `getBlockNames()`.
    pub fn block_names(
        &self,
        env: &Environment,
        context: &Context,
        blocks: &Blocks,
    ) -> Result<Vec<Vec<u8>>, Error> {
        let mut names = blocks.names();
        names.extend(self.blocks.borrow().names());
        if let Some(parent) = self.get_parent(env, context)? {
            names.extend(parent.block_names(env, context, &Blocks::new())?);
        }
        let mut unique: Vec<Vec<u8>> = Vec::new();
        for name in names {
            if !unique.contains(&name) {
                unique.push(name);
            }
        }
        Ok(unique)
    }

    /// `render()`.
    pub fn render(&self, env: &Environment, context: Context) -> Result<Vec<u8>, Error> {
        let mut out = Vec::new();
        self.display(env, context, &Blocks::new(), &mut out)?;
        Ok(out)
    }

    /// `yield()` / `display()`.
    pub fn display(
        &self,
        env: &Environment,
        mut context: Context,
        blocks: &Blocks,
        out: &mut Vec<u8>,
    ) -> Result<(), Error> {
        context.union(&env.globals());
        let blocks = self.blocks().merge(blocks);
        let this = self.rc();
        let _frame = Frame::enter(Rc::clone(&this));
        self.compiled
            .ensure_security_checked(&this, env)
            .and_then(|()| self.compiled.do_display(&this, env, context, &blocks, out))
            .map_err(|e| self.handle_exception(e, -1))
    }

    /// `yieldBlock()` / `displayBlock()`.
    #[allow(clippy::too_many_arguments)] // the PHP parameters, and the output
    #[expect(
        clippy::disallowed_types,
        reason = "php-value's Object is Arc<dyn PhpObject>: PHP object handles are shared"
    )]
    pub fn display_block(
        &self,
        env: &Environment,
        name: &[u8],
        context: Context,
        blocks: &Blocks,
        use_blocks: bool,
        template_context: Option<&Self>,
        out: &mut Vec<u8>,
    ) -> Result<(), Error> {
        let this = self.rc();
        let _frame = Frame::enter(Rc::clone(&this));
        let (block, blocks) = if use_blocks && let Some(block) = blocks.get(name) {
            (Some(block.clone()), blocks.clone())
        } else if let Some(block) = self.blocks.borrow().get(name, &this) {
            // expose this template's own blocks so nested block() calls resolve against them
            (Some(block), self.blocks().merge(blocks))
        } else {
            (None, blocks.clone())
        };
        if let Some(block) = block {
            let template = &block.template;
            let _block_frame = Frame::enter(Rc::clone(template));
            return template
                .compiled
                .ensure_security_checked(template, env)
                .and_then(|()| {
                    template
                        .compiled
                        .call_block(&block.name, template, env, context, &blocks, out)
                })
                .map_err(|e| template.handle_exception(e, -1));
        }
        if let Some(parent) = self.get_parent(env, &context)? {
            let merged = self.blocks().merge(&blocks);
            return parent.display_block(
                env,
                name,
                context,
                &merged,
                false,
                Some(template_context.unwrap_or(self)),
                out,
            );
        }
        if let Some(block) = blocks.get(name) {
            return Err(Error::runtime(
                format!(
                    "Block \"{}\" should not call parent() in \"{}\" as the block does not exist in the parent template \"{}\".",
                    String::from_utf8_lossy(name),
                    String::from_utf8_lossy(block.template.name()),
                    String::from_utf8_lossy(self.name())
                ),
                -1,
                Some(Arc::clone(&block.template.source)),
            ));
        }
        Err(Error::runtime(
            format!(
                "Block \"{}\" on template \"{}\" does not exist.",
                String::from_utf8_lossy(name),
                String::from_utf8_lossy(self.name())
            ),
            -1,
            Some(Arc::clone(&template_context.unwrap_or(self).source)),
        ))
    }

    /// `renderBlock()`.
    pub fn render_block(
        &self,
        env: &Environment,
        name: &[u8],
        context: Context,
        blocks: &Blocks,
        use_blocks: bool,
    ) -> Result<Vec<u8>, Error> {
        let mut out = Vec::new();
        self.display_block(env, name, context, blocks, use_blocks, None, &mut out)?;
        Ok(out)
    }

    /// `yieldParentBlock()` / `displayParentBlock()`.
    #[expect(
        clippy::disallowed_types,
        reason = "php-value's Object is Arc<dyn PhpObject>: PHP object handles are shared"
    )]
    pub fn display_parent_block(
        &self,
        env: &Environment,
        name: &[u8],
        context: Context,
        blocks: &Blocks,
        out: &mut Vec<u8>,
    ) -> Result<(), Error> {
        let this = self.rc();
        let _frame = Frame::enter(Rc::clone(&this));
        let trait_block = self.traits.borrow().get(name, &this);
        if let Some(block) = trait_block {
            let alias = self
                .trait_aliases
                .borrow()
                .get(name)
                .cloned()
                .unwrap_or_else(|| name.to_vec());
            return block
                .template
                .display_block(env, &alias, context, blocks, false, None, out);
        }
        if let Some(parent) = self.get_parent(env, &context)? {
            return parent.display_block(env, name, context, blocks, false, None, out);
        }
        Err(Error::runtime(
            format!(
                "The template has no parent and no traits defining the \"{}\" block.",
                String::from_utf8_lossy(name)
            ),
            -1,
            Some(Arc::clone(&self.source)),
        ))
    }

    /// `renderParentBlock()`.
    pub fn render_parent_block(
        &self,
        env: &Environment,
        name: &[u8],
        context: Context,
        blocks: &Blocks,
    ) -> Result<Vec<u8>, Error> {
        let mut out = Vec::new();
        self.display_parent_block(env, name, context, blocks, &mut out)?;
        Ok(out)
    }

    /// `getMacroNamespace()`.
    pub fn macro_namespace(&self) -> Rc<MacroNamespace> {
        if let Some(namespace) = self.macro_namespace.borrow().upgrade() {
            return namespace;
        }
        let macros = self
            .declared_macros
            .get_or_init(|| self.compiled.load_declared_macros().into());
        let namespace = Rc::new(MacroNamespace::new(self.rc(), Rc::clone(macros)));
        *self.macro_namespace.borrow_mut() = Rc::downgrade(&namespace);
        namespace
    }

    /// `throwUninitializedMacroNamespace()`.
    #[expect(
        clippy::disallowed_types,
        reason = "php-value's Object is Arc<dyn PhpObject>: PHP object handles are shared"
    )]
    pub fn uninitialized_macro_namespace(&self, line: i64) -> Error {
        Error::runtime(
            format!(
                "Macros imported in the body of template \"{}\" are not available because the body was not rendered; move the \"import\" or \"from\" tag inside the block or the macro that uses it.",
                String::from_utf8_lossy(self.name())
            ),
            line,
            Some(Arc::clone(&self.source)),
        )
    }
}

/// `Twig\TemplateWrapper`, as a PHP value: the template it wraps, found
/// again through the environment's loaded templates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateWrapper {
    name: Vec<u8>,
    index: Option<i64>,
    /// [`Environment::id`] of the environment that made it.
    env_id: usize,
    /// The program of a template that was read at run time: no loader
    /// knows a template of `createTemplate()` by its name.
    program: Option<Program>,
}

impl TemplateWrapper {
    pub const CLASS: &'static str = "Twig\\TemplateWrapper";

    /// The wrapper of the template `name` of the environment `env_id`.
    pub fn new(name: impl Into<Vec<u8>>, index: Option<i64>, env_id: usize) -> Self {
        Self {
            name: name.into(),
            index,
            env_id,
            program: None,
        }
    }

    /// The wrapper of a template.
    pub fn of(template: &Template) -> Self {
        Self {
            program: template.program().cloned(),
            ..Self::new(template.name(), template.index, template.env_id)
        }
    }

    /// `isOwnedBy($env)`.
    #[must_use]
    pub const fn is_owned_by(&self, env: &Environment) -> bool {
        self.env_id == env.id()
    }

    /// The wrapper as a value.
    #[must_use]
    #[expect(
        clippy::disallowed_types,
        reason = "php-value's Object is Arc<dyn PhpObject>: PHP object handles are shared"
    )]
    pub fn value(self) -> Value {
        Value::Object(Arc::new(self))
    }

    /// `getTemplateName()`.
    #[must_use]
    pub fn name(&self) -> &[u8] {
        &self.name
    }

    /// `unwrap($env)`: only for the environment that made the wrapper.
    pub fn unwrap_template(&self, env: &Environment) -> Result<Rc<Template>, Error> {
        if !self.is_owned_by(env) {
            return Err(Error::runtime(
                "A \"Twig\\TemplateWrapper\" can only be used with the \"Twig\\Environment\" that created it.",
                -1,
                None,
            ));
        }
        match &self.program {
            Some(program) => env.load_program(program, &self.name, self.index),
            None => env.load_template(&self.name, self.index),
        }
    }

    /// `render($context)`.
    pub fn render(&self, env: &Environment, context: Context) -> Result<Vec<u8>, Error> {
        self.unwrap_template(env)?.render(env, context)
    }

    /// `renderBlock($name, $context)`.
    pub fn render_block(
        &self,
        env: &Environment,
        name: &[u8],
        mut context: Context,
    ) -> Result<Vec<u8>, Error> {
        context.union(&env.globals());
        self.unwrap_template(env)?
            .render_block(env, name, context, &Blocks::new(), true)
    }

    /// `displayBlock($name, $context)`: the output goes to `out`.
    pub fn display_block(
        &self,
        env: &Environment,
        name: &[u8],
        mut context: Context,
        out: &mut Vec<u8>,
    ) -> Result<(), Error> {
        context.union(&env.globals());
        self.unwrap_template(env)?.display_block(
            env,
            name,
            context,
            &Blocks::new(),
            true,
            None,
            out,
        )
    }

    /// `getDefaultEscapeStrategy()`.
    pub fn default_escape_strategy(&self, env: &Environment) -> Result<Option<Vec<u8>>, Error> {
        Ok(self
            .unwrap_template(env)?
            .default_escape_strategy()
            .map(<[u8]>::to_vec))
    }

    /// `hasBlock($name, $context)`.
    pub fn has_block(
        &self,
        env: &Environment,
        name: &[u8],
        mut context: Context,
    ) -> Result<bool, Error> {
        context.union(&env.globals());
        self.unwrap_template(env)?
            .has_block(env, name, &context, &Blocks::new())
    }

    /// `getBlockNames($context)`.
    pub fn block_names(
        &self,
        env: &Environment,
        mut context: Context,
    ) -> Result<Vec<Vec<u8>>, Error> {
        context.union(&env.globals());
        self.unwrap_template(env)?
            .block_names(env, &context, &Blocks::new())
    }
}

impl PhpObject for TemplateWrapper {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        [
            "__construct",
            "stream",
            "streamBlock",
            "render",
            "display",
            "hasBlock",
            "getBlockNames",
            "renderBlock",
            "displayBlock",
            "getSourceContext",
            "getTemplateName",
            "getDefaultEscapeStrategy",
            "isOwnedBy",
            "unwrap",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect()
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        match name.to_ascii_lowercase().as_str() {
            "gettemplatename" => Some(Ok(Value::String(PhpString::from(self.name.clone())))),
            _ => None,
        }
    }
}
