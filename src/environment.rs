//! Port of Twig\Environment.php: the options, the extensions, the lexer,
//! the node visitors, `tokenize()`, `parse()` and `compile()`, and at run
//! time the loading of compiled templates, the globals and `render()`.
//!
//! Templates are compiled to Rust ahead of time, so the loader gives
//! compiled templates ([`TemplateLoader`]); there is no cache and no
//! `auto_reload`. `createTemplate()` reads a string that was not compiled
//! when it runs ([`crate::interpreter`]).
//!
//! Upstream: twig/twig src/Environment.php

use std::any::type_name;
use std::cell::{Cell, OnceCell, Ref, RefCell, RefMut};
use std::collections::{HashMap, VecDeque};
use std::rc::Rc;
#[expect(
    clippy::disallowed_types,
    reason = "shared PHP object handles and template sources (see the items that use it)"
)]
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use symfony_deprecation_contracts::trigger_deprecation;

use crate::callable::TwigCallable;
use crate::error::Error;
use crate::expression_parser::ExpressionParsers;
use crate::extension::attribute::AttributeExtension;
use crate::extension::core::CoreExtension;
use crate::extension::escaper::EscaperExtension;
use crate::extension::optimizer::OptimizerExtension;
use crate::extension::sandbox::SandboxExtension;
use crate::extension::staging::{NodeVisitorFactory, StagingExtension};
use crate::extension::{Extension, ExtensionSet, array_merge};
use crate::file_extension_escaping_strategy;
use crate::interpreter::Program;
use crate::lexer::{Lexer, LexerOptions};
use crate::loader::{TemplateLoader, not_defined};
use crate::node::Node;
use crate::node_visitor::{self, NodeVisitor};
use crate::object::ThreadBound;
use crate::parser::Parser;
use crate::runtime::core::{Arrow, CoreOptions, KnownMethods, string_argument};
use crate::runtime::escaper::EscaperRuntime;
use crate::runtime::string_loader;
use crate::runtime_loader::{Runtime, RuntimeLoaderInterface};
use crate::source::Source;
use crate::template::{Context, Template, TemplateClass, TemplateWrapper};
use crate::token_parser::TokenParser;
use crate::token_stream::TokenStream;

/// `Environment::VERSION`.
pub const VERSION: &str = "3.32.1";
/// `Environment::VERSION_ID`.
pub const VERSION_ID: i64 = 33201;
/// `Environment::MAJOR_VERSION`.
pub const MAJOR_VERSION: i64 = 3;
/// `Environment::MINOR_VERSION`.
pub const MINOR_VERSION: i64 = 32;
/// `Environment::RELEASE_VERSION`.
pub const RELEASE_VERSION: i64 = 1;
/// `Environment::EXTRA_VERSION`.
pub const EXTRA_VERSION: &str = "";

/// `registerUndefinedFilterCallback()` and the function and test ones:
/// the callable for a name, `None` for PHP's `false`.
///
/// An error is the exception the PHP callback throws (Symfony's `UndefinedCallableHandler`
/// throws a `SyntaxError`); the lookup returns it.
pub type UndefinedCallableCallback = dyn Fn(&[u8]) -> Result<Option<TwigCallable>, Error>;

/// `registerUndefinedTokenParserCallback()`: the parser for a tag, `None`
/// for PHP's `false`, or the exception the callback throws.
pub type UndefinedTokenParserCallback = dyn Fn(&[u8]) -> Result<Option<Rc<dyn TokenParser>>, Error>;

/// An undefined-name callback that gives a `T`.
type LookupCallback<T> = dyn Fn(&[u8]) -> Result<Option<T>, Error>;

/// The first callback's answer that is not `None`: `false !==
/// $callback($name)`. An error stops the search, as PHP's exception does.
fn first_callback<T>(
    callbacks: &[Box<LookupCallback<T>>],
    name: &[u8],
) -> Result<Option<T>, Error> {
    for callback in callbacks {
        if let Some(found) = callback(name)? {
            return Ok(Some(found));
        }
    }
    Ok(None)
}

/// The `autoescape` option: `EscaperExtension`'s default strategy.
#[derive(Clone, Debug)]
pub enum Autoescape {
    /// `false`: no auto-escaping.
    Off,
    /// A strategy name (`'html'`, `'js'`, ...).
    Strategy(Vec<u8>),
    /// `'name'`: `FileExtensionEscapingStrategy::guess()`.
    Name,
    /// A callable: the strategy for a template name, `None` for `false`.
    Callback(fn(&[u8]) -> Option<Vec<u8>>),
}

/// `EscaperExtension::MAX_RESOLVED_DEFAULT_STRATEGIES`.
const MAX_RESOLVED_DEFAULT_STRATEGIES: usize = 1000;

/// How many templates of strings an environment keeps. PHP keeps them all
/// until the end of the request; an environment can live longer.
const MAX_STRING_TEMPLATES: usize = 1000;

/// A loaded template: its name and its embed index.
type TemplateKey = (Vec<u8>, Option<i64>);

/// The `Environment` constructor options that change parsing.
#[derive(Clone, Debug)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "mirrors the PHP class's bool properties and options"
)]
pub struct EnvironmentOptions {
    /// `autoescape`, default `'html'`.
    pub autoescape: Autoescape,
    /// `optimizations`, default -1 (`OptimizerNodeVisitor::OPTIMIZE_ALL`).
    pub optimizations: i64,
    /// `setLexer(new Lexer($env, $options))`.
    pub lexer: LexerOptions,
    /// `debug`, default false.
    pub debug: bool,
    /// `charset`, default `'UTF-8'`.
    pub charset: Vec<u8>,
    /// `strict_variables`, default false.
    pub strict_variables: bool,
}

/// `setCharset()`'s normalisation: `strtoupper()`, and `UTF8` (the name
/// iconv on Windows does not know) as `UTF-8`. An empty charset stays
/// empty.
fn normalize_charset(charset: &[u8]) -> Vec<u8> {
    let charset = charset.to_ascii_uppercase();
    if charset == b"UTF8" {
        b"UTF-8".to_vec()
    } else {
        charset
    }
}

impl Default for EnvironmentOptions {
    fn default() -> Self {
        Self {
            autoescape: Autoescape::Strategy(b"html".to_vec()),
            optimizations: -1,
            lexer: LexerOptions::default(),
            debug: false,
            charset: b"UTF-8".to_vec(),
            strict_variables: false,
        }
    }
}

/// A compiled arrow function (`x => ...`): the environment and the
/// arguments.
pub type ArrowFn = dyn Fn(&Environment, &[Value]) -> Result<Value, Error>;

/// `Environment`, for parsing.
#[expect(
    clippy::struct_excessive_bools,
    reason = "mirrors the PHP class's bool properties and options"
)]
pub struct Environment {
    /// Which environment this is (PHP compares the objects): a
    /// `TemplateWrapper` works only with the environment that made it.
    id: usize,
    extension_set: ExtensionSet,
    /// `ExtensionSet::$staging`: the callables, tags and visitors added
    /// with `add_filter()` and the other `add_*` methods.
    staging: StagingExtension,
    /// `$this->lexer`: made when it is first needed.
    lexer: OnceCell<Lexer>,
    lexer_options: LexerOptions,
    autoescape: Autoescape,
    /// `EscaperExtension::$resolvedDefaultStrategies`: what the
    /// autoescape callback gave for the last template names.
    resolved_strategies: RefCell<VecDeque<(String, Option<Vec<u8>>)>>,
    /// `ExtensionSet::$visitors`: one set for the environment, made at the
    /// first parse. Their state lasts from one parse to the next, as in
    /// PHP (a parse that fails in the middle of a traversal can leave the
    /// optimizer inside a loop).
    visitors: RefCell<Option<Vec<Box<dyn NodeVisitor>>>>,
    debug: bool,
    charset: RefCell<Vec<u8>>,
    /// The escaper runtime is loaded (`getRuntime(EscaperRuntime::class)`):
    /// a later `setCharset()` no longer reaches it.
    escaper_loaded: Cell<bool>,
    strict_variables: bool,
    loader: RefCell<Option<Rc<dyn TemplateLoader>>>,
    loaded: RefCell<HashMap<TemplateKey, Rc<Template>>>,
    /// The names of the templates in `loaded` that `createTemplate()` read,
    /// oldest first.
    string_templates: RefCell<VecDeque<Vec<u8>>>,
    /// See [`Self::interpret_templates`].
    interprets_templates: Cell<bool>,
    globals: RefCell<PhpArray>,
    /// `$resolvedGlobals`: the globals once the extensions or the runtime
    /// are initialized, until `resetGlobals()`.
    resolved_globals: RefCell<Option<PhpArray>>,
    /// `ExtensionSet::$globals`: the extensions' globals, kept once the
    /// extensions are initialized.
    extension_globals: RefCell<Option<PhpArray>>,
    /// `ExtensionSet::$initialized`: set by the first lookup of a filter,
    /// function, test, tag, operator or visitor (`initExtensions()`).
    extensions_initialized: Cell<bool>,
    /// `ExtensionSet::$runtimeInitialized`: set by the first template load
    /// (`initRuntime()`).
    runtime_initialized: Cell<bool>,
    arrows: RefCell<Vec<Rc<ArrowFn>>>,
    core: RefCell<CoreOptions>,
    /// `getAttribute()`'s `$cache`.
    known_methods: KnownMethods,
    escaper: RefCell<EscaperRuntime>,
    filter_callbacks: RefCell<Vec<Box<UndefinedCallableCallback>>>,
    function_callbacks: RefCell<Vec<Box<UndefinedCallableCallback>>>,
    test_callbacks: RefCell<Vec<Box<UndefinedCallableCallback>>>,
    parser_callbacks: RefCell<Vec<Box<UndefinedTokenParserCallback>>>,
    runtime_loaders: RefCell<Vec<Rc<dyn RuntimeLoaderInterface>>>,
    runtimes: RefCell<HashMap<String, Runtime>>,
}

impl Default for Environment {
    /// `new Environment($loader)` with the core, escaper and optimizer
    /// extensions only.
    fn default() -> Self {
        Self::build(Vec::new(), EnvironmentOptions::default())
    }
}

impl Environment {
    /// `new Environment($loader)`: the core, escaper and optimizer
    /// extensions, then these ones (`addExtension()`), with the default
    /// options. Two extensions with the same name are upstream's
    /// `LogicException`.
    pub fn new(extensions: Vec<Rc<dyn Extension>>) -> Result<Self, Error> {
        Self::with_options(extensions, EnvironmentOptions::default())
    }

    /// As [`Environment::new`], with `setLexer(new Lexer($env, $options))`.
    pub fn with_lexer_options(
        extensions: Vec<Rc<dyn Extension>>,
        options: LexerOptions,
    ) -> Result<Self, Error> {
        Self::with_options(
            extensions,
            EnvironmentOptions {
                lexer: options,
                ..EnvironmentOptions::default()
            },
        )
    }

    /// `new Environment($loader, $options)`, then `addExtension()` for
    /// each extension. An extension whose name is already registered is
    /// upstream's `LogicException`. As in PHP, the `optimizations` mode is
    /// checked when the extensions are initialized: an invalid one fails
    /// the first parse (T016).
    pub fn with_options(
        extensions: Vec<Rc<dyn Extension>>,
        options: EnvironmentOptions,
    ) -> Result<Self, Error> {
        let mut names = vec![
            "Twig\\Extension\\CoreExtension",
            "Twig\\Extension\\EscaperExtension",
            "Twig\\Extension\\OptimizerExtension",
        ];
        for extension in &extensions {
            let name = extension.name();
            if names.contains(&name) {
                return Err(Error::logic(format!(
                    "Unable to register extension \"{name}\" as it is already registered."
                )));
            }
            names.push(name);
        }
        let env = Self::build(extensions, options);
        if let Some(e) = env.extension_set.init_error() {
            return Err(e.clone());
        }
        Ok(env)
    }

    fn build(extensions: Vec<Rc<dyn Extension>>, options: EnvironmentOptions) -> Self {
        static NEXT_ID: AtomicUsize = AtomicUsize::new(1);
        let mut all: Vec<Rc<dyn Extension>> = vec![
            Rc::new(CoreExtension),
            Rc::new(EscaperExtension),
            Rc::new(OptimizerExtension::new(options.optimizations)),
        ];
        all.extend(extensions);
        let extension_set = ExtensionSet::new(all);
        let charset = normalize_charset(&options.charset);
        Self {
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            extension_set,
            staging: StagingExtension::default(),
            lexer: OnceCell::new(),
            lexer_options: options.lexer,
            autoescape: options.autoescape,
            resolved_strategies: RefCell::default(),
            visitors: RefCell::new(None),
            debug: options.debug,
            escaper: RefCell::new(EscaperRuntime::new(&charset)),
            charset: RefCell::new(charset),
            escaper_loaded: Cell::new(false),
            strict_variables: options.strict_variables,
            loader: RefCell::new(None),
            loaded: RefCell::new(HashMap::new()),
            string_templates: RefCell::default(),
            interprets_templates: Cell::new(false),
            globals: RefCell::new(PhpArray::new()),
            resolved_globals: RefCell::new(None),
            extension_globals: RefCell::new(None),
            extensions_initialized: Cell::new(false),
            runtime_initialized: Cell::new(false),
            arrows: RefCell::new(Vec::new()),
            core: RefCell::new(CoreOptions::default()),
            known_methods: KnownMethods::default(),
            filter_callbacks: RefCell::new(Vec::new()),
            function_callbacks: RefCell::new(Vec::new()),
            test_callbacks: RefCell::new(Vec::new()),
            parser_callbacks: RefCell::new(Vec::new()),
            runtime_loaders: RefCell::new(Vec::new()),
            runtimes: RefCell::new(HashMap::new()),
        }
    }

    /// The environment's identity, for `TemplateWrapper::isOwnedBy()`.
    #[must_use]
    pub const fn id(&self) -> usize {
        self.id
    }

    /// `isDebug()`.
    pub const fn is_debug(&self) -> bool {
        self.debug
    }

    /// `getCharset()`.
    pub fn charset(&self) -> Ref<'_, [u8]> {
        Ref::map(self.charset.borrow(), Vec::as_slice)
    }

    /// `setCharset($charset)`: upper-cased, `UTF8` as `UTF-8`. The escaper
    /// runtime takes the charset when it is loaded (its first use), so a
    /// later change does not reach it, as in PHP.
    pub fn set_charset(&self, charset: &[u8]) {
        let charset = normalize_charset(charset);
        if !self.escaper_loaded.get() {
            *self.escaper.borrow_mut() = EscaperRuntime::new(&charset);
        }
        *self.charset.borrow_mut() = charset;
    }

    /// `isStrictVariables()`.
    pub const fn is_strict_variables(&self) -> bool {
        self.strict_variables
    }

    /// `hasExtension(SandboxExtension::class)`.
    pub fn has_sandbox(&self) -> bool {
        self.extension_set.sandbox().is_some()
    }

    /// `getExtension(SandboxExtension::class)`.
    pub fn sandbox(&self) -> Option<&SandboxExtension> {
        self.extension_set.sandbox()
    }

    /// `setLoader()`: where compiled templates come from.
    pub fn set_loader(&self, loader: Rc<dyn TemplateLoader>) {
        *self.loader.borrow_mut() = Some(loader);
        self.loaded.borrow_mut().clear();
    }

    /// `getLoader()`.
    pub fn loader(&self) -> Option<Rc<dyn TemplateLoader>> {
        self.loader.borrow().clone()
    }

    /// `addGlobal()`: once the extensions or the runtime are initialized,
    /// only a known global can change (upstream's `LogicException`).
    pub fn add_global(&self, name: &str, value: Value) -> Result<(), Error> {
        if matches!(Key::from_bytes(name.as_bytes()), Key::Int(_)) {
            trigger_deprecation(
                b"twig/twig",
                b"3.32",
                format!("Using the integer name \"{name}\" for a global is deprecated as Twig might reindex it; Twig 4.0 will preserve it. Use a non-integer name instead.").as_bytes(),
            );
        }
        if self.is_initialized()
            && !self
                .globals()
                .contains_key(&Key::from_bytes(name.as_bytes()))
        {
            return Err(Error::logic(format!(
                "Unable to add global \"{name}\" as the runtime or the extensions have already been initialized."
            )));
        }
        if let Some(resolved) = self.resolved_globals.borrow_mut().as_mut() {
            resolved.insert(name, value);
        } else {
            self.globals.borrow_mut().insert(name, value);
        }
        Ok(())
    }

    /// `getGlobals()`: the extensions' globals, then the ones added; kept
    /// once the extensions or the runtime are initialized.
    pub fn globals(&self) -> PhpArray {
        if self.is_initialized() {
            if let Some(resolved) = self.resolved_globals.borrow().as_ref() {
                return resolved.clone();
            }
            let resolved = self.merged_globals();
            *self.resolved_globals.borrow_mut() = Some(resolved.clone());
            return resolved;
        }
        self.merged_globals()
    }

    /// `array_merge($this->extensionSet->getGlobals(), $this->globals)`.
    fn merged_globals(&self) -> PhpArray {
        let mut globals = self.extension_globals();
        array_merge(&mut globals, &self.globals.borrow());
        globals
    }

    /// `ExtensionSet::getGlobals()`.
    fn extension_globals(&self) -> PhpArray {
        if let Some(globals) = self.extension_globals.borrow().as_ref() {
            return globals.clone();
        }
        let globals = self.extension_set.globals();
        if self.extensions_initialized.get() {
            *self.extension_globals.borrow_mut() = Some(globals.clone());
        }
        globals
    }

    /// `resetGlobals()`.
    pub fn reset_globals(&self) {
        *self.resolved_globals.borrow_mut() = None;
        *self.extension_globals.borrow_mut() = None;
    }

    /// `ExtensionSet::isInitialized()`.
    pub const fn is_initialized(&self) -> bool {
        self.extensions_initialized.get() || self.runtime_initialized.get()
    }

    /// `ExtensionSet::initExtensions()`, as the getters of filters,
    /// functions, tests, tags, operators and visitors call it.
    fn init_extensions(&self) {
        self.extensions_initialized.set(true);
    }

    /// `getExtension(CoreExtension::class)`'s date and number settings.
    pub fn core_options(&self) -> Ref<'_, CoreOptions> {
        self.core.borrow()
    }

    /// `getExtension(CoreExtension::class)`'s settings, to change them.
    pub fn core_options_mut(&self) -> RefMut<'_, CoreOptions> {
        self.core.borrow_mut()
    }

    /// The methods of the objects that `getAttribute()` read last.
    pub(crate) const fn known_methods(&self) -> &KnownMethods {
        &self.known_methods
    }

    /// `getRuntime(EscaperRuntime::class)`.
    pub fn escaper(&self) -> Ref<'_, EscaperRuntime> {
        self.escaper_loaded.set(true);
        self.escaper.borrow()
    }

    /// `getRuntime(EscaperRuntime::class)`, to configure it.
    pub fn escaper_mut(&self) -> RefMut<'_, EscaperRuntime> {
        self.escaper_loaded.set(true);
        self.escaper.borrow_mut()
    }

    /// Keeps a compiled arrow function for the rest of the environment's
    /// life and gives it as a `\Closure` value.
    pub fn register_arrow(&self, arrow: Rc<ArrowFn>) -> Value {
        let mut arrows = self.arrows.borrow_mut();
        arrows.push(arrow);
        Arrow::value(arrows.len() - 1)
    }

    /// The arrow function a [`crate::runtime::core::Arrow`] value stands for.
    pub fn arrow(&self, id: usize) -> Option<Rc<ArrowFn>> {
        self.arrows.borrow().get(id).cloned()
    }

    /// `loadTemplate($cls, $name, $index)`: the loaded instance of a
    /// compiled template.
    ///
    /// The loader is asked each time, as PHP asks it for the cache key
    /// (`getTemplateClass()`): a name it now resolves to another compiled
    /// template loads that one.
    pub fn load_template(&self, name: &[u8], index: Option<i64>) -> Result<Rc<Template>, Error> {
        let loader = self.loader().ok_or_else(|| not_defined(name))?;
        if self.interprets_templates.get() {
            let source = loader.source_context(name)?;
            let program = match self.loaded_program(name) {
                Some(program) if program.is_of(source.code()) => program,
                _ => Program::read(self, source)?,
            };
            return self.load_program(&program, name, index);
        }
        let class = TemplateClass::Compiled(loader.compiled(name, index)?);
        self.instance(class, name, index)
    }

    /// The loaded instance of a class.
    fn instance(
        &self,
        class: TemplateClass,
        name: &[u8],
        index: Option<i64>,
    ) -> Result<Rc<Template>, Error> {
        let key = (name.to_vec(), index);
        if let Some(template) = self.loaded.borrow().get(&key)
            && template.is_of_class(&class)
        {
            return Ok(Rc::clone(template));
        }
        self.runtime_initialized.set(true);
        let template = Template::of_class(class, self, index)?;
        self.loaded.borrow_mut().insert(key, Rc::clone(&template));
        Ok(template)
    }

    /// The loaded instance of a template of a program.
    pub(crate) fn load_program(
        &self,
        program: &Program,
        name: &[u8],
        index: Option<i64>,
    ) -> Result<Rc<Template>, Error> {
        let position = program.position(index).ok_or_else(|| not_defined(name))?;
        let class = TemplateClass::Interpreted(program.clone(), position);
        self.instance(class, name, index)
    }

    /// The program of the last loaded template of this name.
    fn loaded_program(&self, name: &[u8]) -> Option<Program> {
        self.loaded
            .borrow()
            .get(&(name.to_vec(), None))
            .and_then(|template| template.program().cloned())
    }

    /// Whether the templates of the loader are read at run time, from
    /// [`TemplateLoader::source_context`], in place of their compiled code.
    /// A change of a source is then seen at the next load, as with PHP's
    /// `auto_reload`. The default is `false`: compiled code is faster.
    pub fn interpret_templates(&self, interprets: bool) {
        self.interprets_templates.set(interprets);
    }

    /// `load($name)`.
    pub fn load(&self, name: &[u8]) -> Result<TemplateWrapper, Error> {
        let template = self.load_template(name, None)?;
        Ok(TemplateWrapper::of(&template))
    }

    /// `load($wrapper)`: the wrapper, once its template is loaded; a
    /// wrapper from another environment is upstream's `RuntimeError`.
    pub fn load_wrapper(&self, wrapper: &TemplateWrapper) -> Result<TemplateWrapper, Error> {
        wrapper.unwrap_template(self)?;
        Ok(wrapper.clone())
    }

    /// `createTemplate($template, $name)`: the template of this string.
    ///
    /// A string that the build script compiled is in the loader under the
    /// name `createTemplate()` gives it (see
    /// [`crate::runtime::string_loader`] and
    /// [`crate::compiler::compile_set_with`]). Any other string is read now
    /// ([`crate::interpreter`]). Its filters, functions and tests of other
    /// extensions than Twig's own must be known to
    /// [`crate::interpreter::functions::add`].
    ///
    /// The environment keeps the last 1,000 templates it read from strings.
    pub fn create_template(
        &self,
        template: &[u8],
        name: Option<&[u8]>,
    ) -> Result<TemplateWrapper, Error> {
        let full = string_loader::template_name(template, name);
        if !self.interprets_templates.get()
            && self
                .loader()
                .is_some_and(|loader| loader.compiled(&full, None).is_ok())
        {
            return self.load(&full);
        }
        let program = if let Some(program) = self.loaded_program(&full) {
            program
        } else {
            let name = String::from_utf8_lossy(&full).into_owned();
            let program = Program::read(self, Source::new(template, name))?;
            self.keep_string_template(full.clone());
            program
        };
        let template = self.load_program(&program, &full, None)?;
        Ok(TemplateWrapper::of(&template))
    }

    /// Makes room for one more template of a string.
    fn keep_string_template(&self, name: Vec<u8>) {
        let mut names = self.string_templates.borrow_mut();
        if names.len() >= MAX_STRING_TEMPLATES
            && let Some(oldest) = names.pop_front()
        {
            self.loaded
                .borrow_mut()
                .retain(|(loaded, _), _| *loaded != oldest);
        }
        names.push_back(name);
    }

    /// `render($name, $context)`.
    pub fn render(&self, name: &[u8], context: Context) -> Result<Vec<u8>, Error> {
        self.load_template(name, None)?.render(self, context)
    }

    /// `resolveTemplate($names)` for an array of names.
    pub fn resolve_template(&self, names: &PhpArray) -> Result<TemplateWrapper, Error> {
        let count = names.len();
        let mut listed = Vec::new();
        for name in names.values() {
            if let Value::Object(o) = name
                && let Some(wrapper) = o.downcast_ref::<TemplateWrapper>()
            {
                // `load($wrapper)`: `unwrap($this)` checks the owner
                wrapper.unwrap_template(self)?;
                return Ok(wrapper.clone());
            }
            let name = string_argument(name)?;
            listed.push(name.clone());
            if count != 1 && !self.loader().is_some_and(|l| l.exists(name.as_bytes())) {
                continue;
            }
            return self.load(name.as_bytes());
        }
        let names: Vec<String> = listed
            .iter()
            .map(|n| n.to_string_lossy().into_owned())
            .collect();
        Err(Error::loader(
            format!(
                "Unable to find one of the following templates: \"{}\".",
                names.join("\", \"")
            ),
            -1,
            None,
        ))
    }

    /// `compileSource($source)`: the Rust code of a template (see
    /// [`crate::compiler`]).
    #[expect(
        clippy::disallowed_types,
        reason = "the template Source is shared by its tokens, nodes, errors and template, like the PHP object"
    )]
    pub fn compile_source(&self, source: Source) -> Result<String, Error> {
        let arc = Arc::new(source.clone());
        let compile = || -> Result<String, Error> {
            let module = self.parse_source(source)?;
            crate::compiler::Compiler::new(self).compile(&module)
        };
        compile().map_err(|mut e| {
            e.set_source_context(Some(arc));
            e
        })
    }

    /// The charset as a PHP string.
    pub fn charset_string(&self) -> PhpString {
        PhpString::from(self.charset.borrow().clone())
    }

    /// `getExtension(EscaperExtension::class)->getDefaultStrategy($name)`:
    /// the strategy, or `None` for `false`.
    pub fn default_escaping_strategy(&self, name: &str) -> Option<Vec<u8>> {
        match &self.autoescape {
            Autoescape::Off => None,
            Autoescape::Strategy(s) => Some(s.clone()),
            Autoescape::Name => {
                file_extension_escaping_strategy::guess(name.as_bytes()).map(<[u8]>::to_vec)
            }
            Autoescape::Callback(f) => {
                let resolved = self
                    .resolved_strategies
                    .borrow()
                    .iter()
                    .find(|(n, _)| n == name)
                    .map(|(_, strategy)| strategy.clone());
                resolved.unwrap_or_else(|| {
                    let strategy = f(name.as_bytes());
                    let mut resolved = self.resolved_strategies.borrow_mut();
                    if resolved.len() >= MAX_RESOLVED_DEFAULT_STRATEGIES {
                        resolved.pop_front();
                    }
                    resolved.push_back((name.to_owned(), strategy.clone()));
                    strategy
                })
            }
        }
    }

    /// Runs the environment's node visitors (`getNodeVisitors()`) on a
    /// parsed module, as `Parser::parse()` does.
    pub fn traverse(&self, node: Node) -> Result<Node, Error> {
        // A parse started by a visitor would find the set in use: it gets
        // a set of its own.
        self.init_extensions();
        let mut visitors = self
            .visitors
            .borrow_mut()
            .take()
            .unwrap_or_else(|| self.extension_set.node_visitors());
        let result = node_visitor::traverse(self, &mut visitors, node);
        *self.visitors.borrow_mut() = Some(visitors);
        result
    }

    /// `getExtensionSet()`.
    pub const fn extension_set(&self) -> &ExtensionSet {
        &self.extension_set
    }

    /// `getLexer()`.
    pub fn lexer(&self) -> &Lexer {
        self.lexer
            .get_or_init(|| self.new_lexer(self.lexer_options.clone()))
    }

    /// `new Lexer($env, $options)`: a lexer for the environment's
    /// operators, to give to [`Environment::set_lexer`] (after
    /// [`Lexer::with_override`] for a subclass).
    #[must_use]
    pub fn new_lexer(&self, options: LexerOptions) -> Lexer {
        let operators = self.extension_set.expression_parsers().operator_tokens();
        Lexer::with_operators(operators.iter().map(Vec::as_slice), options)
    }

    /// `setLexer()`: the lexer that tokenizes every template from now on
    /// (ux-twig-component's `ComponentLexer`).
    pub fn set_lexer(&mut self, lexer: Lexer) {
        self.lexer = OnceCell::from(lexer);
    }

    /// `tokenize($source)`.
    pub fn tokenize(&self, source: Source) -> Result<TokenStream, Error> {
        self.lexer().tokenize(source)
    }

    /// `parse($stream)`.
    pub fn parse(&self, stream: TokenStream) -> Result<Node, Error> {
        Parser::new(self).parse(stream)
    }

    /// `parse(tokenize($source))`.
    pub fn parse_source(&self, source: Source) -> Result<Node, Error> {
        self.parse(self.tokenize(source)?)
    }

    /// `getTokenParser()`: a registered parser, else the first one an
    /// undefined-tag callback gives.
    ///
    /// # Errors
    ///
    /// The error a callback returns.
    pub fn token_parser(&self, tag: &[u8]) -> Result<Option<Rc<dyn TokenParser>>, Error> {
        self.init_extensions();
        match self.extension_set.token_parser(tag) {
            Some(parser) => Ok(Some(parser)),
            None => first_callback(&self.parser_callbacks.borrow(), tag),
        }
    }

    /// `registerUndefinedTokenParserCallback()`.
    pub fn register_undefined_token_parser_callback(
        &self,
        callback: impl Fn(&[u8]) -> Result<Option<Rc<dyn TokenParser>>, Error> + 'static,
    ) {
        self.parser_callbacks.borrow_mut().push(Box::new(callback));
    }

    /// `getExtension($class)`: the extension of this name (a leading `\`
    /// is ignored), else upstream's `RuntimeError`.
    pub fn extension(&self, name: &str) -> Result<Rc<dyn Extension>, Error> {
        self.extension_set.get_extension(name)
    }

    /// `getExtension($class)` as the object PHP returns: for an
    /// [`AttributeExtension`] of a class that is an extension itself
    /// ([`AttributeExtension::of_extension`]), the runtime of the class.
    pub fn extension_object(&self, class: &str) -> Result<Runtime, Error> {
        let extension: Runtime = self.extension(class)?;
        match extension.downcast::<AttributeExtension>() {
            Ok(attributes) if attributes.is_extension_class() => {
                self.runtime(attributes.get_class())
            }
            Ok(attributes) => Ok(attributes),
            Err(extension) => Ok(extension),
        }
    }

    /// `addRuntimeLoader($loader)`.
    pub fn add_runtime_loader(&self, loader: Rc<dyn RuntimeLoaderInterface>) {
        self.runtime_loaders.borrow_mut().push(loader);
    }

    /// `getRuntime($class)`: the runtime that the first loader to know the
    /// class makes, else the extension registered under the class, kept
    /// for the next calls; upstream's `RuntimeError` when there is none.
    pub fn runtime(&self, class: &str) -> Result<Runtime, Error> {
        if let Some(runtime) = self.runtimes.borrow().get(class) {
            return Ok(Rc::clone(runtime));
        }
        let loaders = self.runtime_loaders.borrow().clone();
        for loader in loaders {
            if let Some(runtime) = loader.load(class)? {
                self.runtimes
                    .borrow_mut()
                    .insert(class.to_owned(), Rc::clone(&runtime));
                return Ok(runtime);
            }
        }
        // an `AttributeExtension` is registered under the class it reads,
        // but is not an instance of it
        if let Some(extension) = self.extension_set.extension(class.trim_start_matches('\\')) {
            let extension: Runtime = extension;
            if !extension.is::<AttributeExtension>() {
                self.runtimes
                    .borrow_mut()
                    .insert(class.to_owned(), Rc::clone(&extension));
                return Ok(extension);
            }
        }
        Err(Error::runtime(
            format!("Unable to load the \"{class}\" runtime."),
            -1,
            None,
        ))
    }

    /// [`Self::runtime`] as its Rust type; a runtime of another type is a
    /// runtime error (PHP would call a method that does not exist). A
    /// runtime a container gives is a value: the Twig object behind its
    /// handle ([`ThreadBound`]) is the runtime.
    pub fn runtime_of<T: 'static>(&self, class: &str) -> Result<Rc<T>, Error> {
        let runtime = self.runtime(class)?;
        let runtime = match runtime.downcast::<T>() {
            Ok(runtime) => return Ok(runtime),
            Err(runtime) => runtime,
        };
        let runtime = match runtime.downcast::<Value>() {
            Ok(value) => ThreadBound::get::<T>(&value).ok_or(()),
            Err(_) => Err(()),
        };
        runtime.map_err(|()| {
            Error::runtime(
                format!("The \"{class}\" runtime is not a \"{}\".", type_name::<T>()),
                -1,
                None,
            )
        })
    }

    /// `hasExtension($class)`.
    pub fn has_extension(&self, name: &str) -> bool {
        self.extension_set
            .has_extension(name.trim_start_matches('\\'))
    }

    /// `array_keys(getTokenParsers())`.
    pub fn token_parser_tags(&self) -> Vec<Vec<u8>> {
        self.init_extensions();
        self.extension_set.token_parser_tags()
    }

    /// `getExpressionParsers()`.
    pub fn expression_parsers(&self) -> &ExpressionParsers {
        self.init_extensions();
        self.extension_set.expression_parsers()
    }

    /// The error of an `add_*` method once the extensions are initialized
    /// (`ExtensionSet::$initialized`; a loaded runtime does not count).
    fn check_not_initialized(&self, what: &str) -> Result<(), Error> {
        if self.extensions_initialized.get() {
            return Err(Error::logic(format!(
                "Unable to add {what} as extensions have already been initialized."
            )));
        }
        Ok(())
    }

    /// The extension set again, with the staging extension as it is now.
    fn restage(&mut self) {
        let extensions = self.extension_set.extensions().to_vec();
        self.extension_set =
            ExtensionSet::with_staging(extensions, Some(Rc::new(self.staging.clone())));
    }

    /// `addFilter()`.
    ///
    /// # Errors
    ///
    /// A `LogicException` once the extensions are initialized, or when
    /// this filter name was already added.
    pub fn add_filter(&mut self, filter: TwigCallable) -> Result<(), Error> {
        self.check_not_initialized(&format!(
            "filter \"{}\"",
            String::from_utf8_lossy(filter.name())
        ))?;
        self.staging.add_filter(filter)?;
        self.restage();
        Ok(())
    }

    /// `addFunction()`.
    ///
    /// # Errors
    ///
    /// A `LogicException` once the extensions are initialized, or when
    /// this function name was already added.
    pub fn add_function(&mut self, function: TwigCallable) -> Result<(), Error> {
        self.check_not_initialized(&format!(
            "function \"{}\"",
            String::from_utf8_lossy(function.name())
        ))?;
        self.staging.add_function(function)?;
        self.restage();
        Ok(())
    }

    /// `addTest()`.
    ///
    /// # Errors
    ///
    /// A `LogicException` once the extensions are initialized, or when
    /// this test name was already added.
    pub fn add_test(&mut self, test: TwigCallable) -> Result<(), Error> {
        self.check_not_initialized(&format!(
            "test \"{}\"",
            String::from_utf8_lossy(test.name())
        ))?;
        self.staging.add_test(test)?;
        self.restage();
        Ok(())
    }

    /// `addTokenParser()`.
    ///
    /// # Errors
    ///
    /// A `LogicException` once the extensions are initialized, or when
    /// a parser for this tag was already added.
    pub fn add_token_parser(&mut self, parser: Rc<dyn TokenParser>) -> Result<(), Error> {
        self.check_not_initialized("a token parser")?;
        self.staging.add_token_parser(parser)?;
        self.restage();
        Ok(())
    }

    /// `addNodeVisitor()`: `make` gives the visitor of each parse.
    ///
    /// # Errors
    ///
    /// A `LogicException` once the extensions are initialized.
    pub fn add_node_visitor(&mut self, make: NodeVisitorFactory) -> Result<(), Error> {
        self.check_not_initialized("a node visitor")?;
        self.staging.add_node_visitor(make);
        self.restage();
        Ok(())
    }

    /// `getFilter()`: a registered or dynamic filter, else the first one
    /// an undefined-filter callback gives.
    ///
    /// # Errors
    ///
    /// The error a callback returns.
    pub fn filter(&self, name: &[u8]) -> Result<Option<Rc<TwigCallable>>, Error> {
        self.init_extensions();
        match self.extension_set.filter(name) {
            Some(callable) => Ok(Some(callable)),
            None => Ok(first_callback(&self.filter_callbacks.borrow(), name)?.map(Rc::new)),
        }
    }

    /// `registerUndefinedFilterCallback()`.
    pub fn register_undefined_filter_callback(
        &self,
        callback: impl Fn(&[u8]) -> Result<Option<TwigCallable>, Error> + 'static,
    ) {
        self.filter_callbacks.borrow_mut().push(Box::new(callback));
    }

    /// `getFunction()`: a registered or dynamic function, else the first one
    /// an undefined-function callback gives.
    ///
    /// # Errors
    ///
    /// The error a callback returns.
    pub fn function(&self, name: &[u8]) -> Result<Option<Rc<TwigCallable>>, Error> {
        self.init_extensions();
        match self.extension_set.function(name) {
            Some(callable) => Ok(Some(callable)),
            None => Ok(first_callback(&self.function_callbacks.borrow(), name)?.map(Rc::new)),
        }
    }

    /// `registerUndefinedFunctionCallback()`.
    pub fn register_undefined_function_callback(
        &self,
        callback: impl Fn(&[u8]) -> Result<Option<TwigCallable>, Error> + 'static,
    ) {
        self.function_callbacks
            .borrow_mut()
            .push(Box::new(callback));
    }

    /// `getTest()`: a registered or dynamic test, else the first one
    /// an undefined-test callback gives.
    ///
    /// # Errors
    ///
    /// The error a callback returns.
    pub fn test(&self, name: &[u8]) -> Result<Option<Rc<TwigCallable>>, Error> {
        self.init_extensions();
        match self.extension_set.test(name) {
            Some(callable) => Ok(Some(callable)),
            None => Ok(first_callback(&self.test_callbacks.borrow(), name)?.map(Rc::new)),
        }
    }

    /// `registerUndefinedTestCallback()`.
    pub fn register_undefined_test_callback(
        &self,
        callback: impl Fn(&[u8]) -> Result<Option<TwigCallable>, Error> + 'static,
    ) {
        self.test_callbacks.borrow_mut().push(Box::new(callback));
    }

    /// `array_keys(getFilters())`.
    pub fn filter_names(&self) -> Vec<Vec<u8>> {
        self.init_extensions();
        self.extension_set.definitions().filters.names()
    }

    /// `array_keys(getFunctions())`.
    pub fn function_names(&self) -> Vec<Vec<u8>> {
        self.init_extensions();
        self.extension_set.definitions().functions.names()
    }

    /// `array_keys(getTests())`.
    pub fn test_names(&self) -> Vec<Vec<u8>> {
        self.init_extensions();
        self.extension_set.definitions().tests.names()
    }
}
