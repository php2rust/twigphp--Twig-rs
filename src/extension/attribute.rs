//! `AttributeExtension`: the filters, functions and tests a class declares
//! with `#[AsTwigFilter]`, `#[AsTwigFunction]` and `#[AsTwigTest]`.
//!
//! Rust has no reflection over a class's methods, so the metadata PHP
//! reflects at run time is given as data: a [`ClassMetadata`] that the
//! converter writes when it ports the class (decision T032). The
//! extension then applies upstream's rules to it: the options of each
//! attribute, `needs_environment` when the first parameter is typed
//! `Twig\Environment`, `is_variadic` from the method, the minimal number
//! of arguments, and a later attribute replacing an earlier one of the
//! same name.
//!
//! Upstream: twig/twig src/Extension/AttributeExtension.php src/Attribute/AsTwigFilter.php src/Attribute/AsTwigFunction.php src/Attribute/AsTwigTest.php

use std::cell::OnceCell;

use super::Extension;
use crate::callable::{DeprecatedCallableInfo, SafeCallback, TwigCallable};
use crate::error::Error;
use crate::interpreter::functions::NamedFunction;
use crate::util::callable_arguments::Parameter;

/// `#[AsTwigFilter]`: `None` is an argument left to its default (`null`).
#[derive(Debug, Clone, Default)]
pub struct AsTwigFilter {
    pub name: String,
    pub needs_charset: Option<bool>,
    pub needs_environment: Option<bool>,
    pub needs_context: Option<bool>,
    pub needs_is_sandboxed: Option<bool>,
    pub is_safe: Option<Vec<String>>,
    pub is_safe_callback: Option<SafeCallback>,
    pub pre_escape: Option<String>,
    pub preserves_safety: Option<Vec<String>>,
    pub deprecation_info: Option<DeprecatedCallableInfo>,
    pub always_allowed_in_sandbox: Option<bool>,
}

/// `#[AsTwigFunction]`: `None` is an argument left to its default (`null`).
#[derive(Debug, Clone, Default)]
pub struct AsTwigFunction {
    pub name: String,
    pub needs_charset: Option<bool>,
    pub needs_environment: Option<bool>,
    pub needs_context: Option<bool>,
    pub needs_is_sandboxed: Option<bool>,
    pub is_safe: Option<Vec<String>>,
    pub is_safe_callback: Option<SafeCallback>,
    pub deprecation_info: Option<DeprecatedCallableInfo>,
    pub always_allowed_in_sandbox: Option<bool>,
}

/// `#[AsTwigTest]`: `None` is an argument left to its default (`null`).
#[derive(Debug, Clone, Default)]
pub struct AsTwigTest {
    pub name: String,
    pub needs_charset: Option<bool>,
    pub needs_environment: Option<bool>,
    pub needs_context: Option<bool>,
    pub needs_is_sandboxed: Option<bool>,
    pub deprecation_info: Option<DeprecatedCallableInfo>,
    pub always_allowed_in_sandbox: Option<bool>,
}

/// An attribute of a method.
#[derive(Debug, Clone)]
pub enum TwigAttribute {
    Filter(AsTwigFilter),
    Function(AsTwigFunction),
    Test(AsTwigTest),
}

/// A parameter of a method, as reflection gives it.
#[derive(Debug, Clone)]
pub struct MethodParameter {
    pub parameter: Parameter,
    /// The name of its type when it is one named type
    /// (`ReflectionNamedType::getName()`), without a leading `\`; `None`
    /// for no type or a union or intersection type.
    pub type_name: Option<String>,
}

impl MethodParameter {
    /// A parameter with this type (`None`: no type, or not a named type).
    #[must_use]
    pub fn new(parameter: Parameter, type_name: Option<&str>) -> Self {
        Self {
            parameter,
            type_name: type_name.map(|t| t.trim_start_matches('\\').to_owned()),
        }
    }
}

/// A public method of the class, with its parameters and its Twig
/// attributes in declaration order.
#[derive(Debug, Clone, Default)]
pub struct MethodMetadata {
    pub name: String,
    pub parameters: Vec<MethodParameter>,
    pub attributes: Vec<TwigAttribute>,
    /// The path of the Rust function the compiled templates call for the
    /// method (see [`TwigCallable::rust`]).
    pub rust: Option<String>,
}

impl MethodMetadata {
    /// `ReflectionMethod::isVariadic()`: the last parameter is variadic.
    #[must_use]
    pub fn is_variadic(&self) -> bool {
        self.parameters.last().is_some_and(|p| p.parameter.variadic)
    }

    /// `needsEnvironment()`: the first parameter is a `Twig\Environment`,
    /// not variadic.
    fn needs_environment(&self) -> bool {
        self.parameters.first().is_some_and(|p| {
            p.type_name.as_deref() == Some(r"Twig\Environment") && !p.parameter.variadic
        })
    }
}

/// What `new \ReflectionClass($class)` gives `AttributeExtension`: the
/// class name and its public methods, in order.
#[derive(Debug, Clone, Default)]
pub struct ClassMetadata {
    pub name: String,
    pub methods: Vec<MethodMetadata>,
}

/// The callables of the class, once read.
#[derive(Clone, Default)]
struct Callables {
    filters: Vec<TwigCallable>,
    functions: Vec<TwigCallable>,
    tests: Vec<TwigCallable>,
}

/// Gives a callable the code of its method, which has these parameters.
type Bind = Box<dyn Fn(TwigCallable, Vec<Parameter>) -> TwigCallable>;

/// `AttributeExtension`: the callables a class declares with attributes.
pub struct AttributeExtension {
    class: ClassMetadata,
    is_extension_class: bool,
    callables: OnceCell<Result<Callables, Error>>,
    named_functions: &'static [NamedFunction],
    bind: Option<Bind>,
}

impl AttributeExtension {
    /// `Twig\Extension\AttributeExtension`.
    pub const CLASS: &'static str = "Twig\\Extension\\AttributeExtension";

    /// `new AttributeExtension($class)`.
    #[must_use]
    pub const fn new(class: ClassMetadata) -> Self {
        Self {
            class,
            is_extension_class: false,
            callables: OnceCell::new(),
            named_functions: &[],
            bind: None,
        }
    }

    /// The Rust functions that [`MethodMetadata::rust`] names, for the
    /// templates that are read at run time
    /// ([`Extension::named_functions`]).
    #[must_use]
    pub const fn with_named_functions(mut self, functions: &'static [NamedFunction]) -> Self {
        self.named_functions = functions;
        self
    }

    /// `bind` completes the callable of each method that has no
    /// [`MethodMetadata::rust`]: [`TwigCallable::by_name`] with code that
    /// calls the method of the class ([`TwigCallable::callable`] has its
    /// name). Without it, no template can call such a method.
    #[must_use]
    pub fn with_binding(
        mut self,
        bind: impl Fn(TwigCallable, Vec<Parameter>) -> TwigCallable + 'static,
    ) -> Self {
        self.bind = Some(Box::new(bind));
        self
    }

    /// The class is an extension itself (`is_a($class,
    /// ExtensionInterface::class, true)`), whose object a runtime loader
    /// makes when a callable needs it.
    #[must_use]
    pub const fn of_extension(mut self) -> Self {
        self.is_extension_class = true;
        self
    }

    /// Whether the class is an extension itself (see
    /// [`Self::of_extension`]).
    #[must_use]
    pub const fn is_extension_class(&self) -> bool {
        self.is_extension_class
    }

    /// `getClass()`.
    #[must_use]
    pub fn get_class(&self) -> &str {
        &self.class.name
    }

    /// `getFilters()`.
    ///
    /// # Errors
    ///
    /// Upstream's `LogicException` when a method has fewer parameters than
    /// its filter, function or test needs (for every getter, as PHP reads
    /// the three kinds at once).
    pub fn get_filters(&self) -> Result<Vec<TwigCallable>, Error> {
        self.callables().map(|c| c.filters.clone())
    }

    /// `getFunctions()`.
    ///
    /// # Errors
    ///
    /// As [`Self::get_filters`].
    pub fn get_functions(&self) -> Result<Vec<TwigCallable>, Error> {
        self.callables().map(|c| c.functions.clone())
    }

    /// `getTests()`.
    ///
    /// # Errors
    ///
    /// As [`Self::get_filters`].
    pub fn get_tests(&self) -> Result<Vec<TwigCallable>, Error> {
        self.callables().map(|c| c.tests.clone())
    }

    fn callables(&self) -> Result<&Callables, Error> {
        self.callables
            .get_or_init(|| self.init_from_attributes())
            .as_ref()
            .map_err(Clone::clone)
    }

    /// `initFromAttributes()`.
    fn init_from_attributes(&self) -> Result<Callables, Error> {
        let mut filters = Named::default();
        let mut functions = Named::default();
        let mut tests = Named::default();
        let class = &self.class.name;
        for method in &self.class.methods {
            let php = format!("{class}::{}", method.name);
            let parameters: Vec<Parameter> = method
                .parameters
                .iter()
                .map(|p| p.parameter.clone())
                .collect();
            let finish = |callable: TwigCallable, attribute: &str| {
                let callable = match (&method.rust, &self.bind) {
                    (Some(path), _) => callable.rust(path, parameters.clone()),
                    (None, Some(bind)) => bind(callable, parameters.clone()),
                    (None, None) => callable,
                };
                let minimal = callable.minimal_number_of_required_arguments();
                if minimal > method.parameters.len() {
                    return Err(Error::logic(format!(
                        "\"{php}()\" needs at least {minimal} arguments to be used {attribute}, but only {} defined.",
                        method.parameters.len()
                    )));
                }
                Ok(callable)
            };
            let needs_environment = method.needs_environment();
            let variadic = method.is_variadic();

            for attribute in &method.attributes {
                let TwigAttribute::Filter(a) = attribute else {
                    continue;
                };
                let mut callable = options(
                    TwigCallable::filter(&a.name, Some(&php)),
                    a.needs_context,
                    a.needs_environment.unwrap_or(needs_environment),
                    a.needs_charset,
                    a.needs_is_sandboxed,
                    variadic,
                    a.always_allowed_in_sandbox,
                    a.deprecation_info.as_ref(),
                );
                callable = safety(callable, a.is_safe.as_deref(), a.is_safe_callback);
                if let Some(strategy) = &a.pre_escape {
                    callable = callable.pre_escape(strategy);
                }
                if let Some(strategies) = &a.preserves_safety {
                    let strategies: Vec<&str> = strategies.iter().map(String::as_str).collect();
                    callable = callable.preserves_safety(&strategies);
                }
                filters.insert(finish(callable, "AsTwigFilter")?);
            }

            for attribute in &method.attributes {
                let TwigAttribute::Function(a) = attribute else {
                    continue;
                };
                let callable = options(
                    TwigCallable::function(&a.name, Some(&php)),
                    a.needs_context,
                    a.needs_environment.unwrap_or(needs_environment),
                    a.needs_charset,
                    a.needs_is_sandboxed,
                    variadic,
                    a.always_allowed_in_sandbox,
                    a.deprecation_info.as_ref(),
                );
                let callable = safety(callable, a.is_safe.as_deref(), a.is_safe_callback);
                functions.insert(finish(callable, "AsTwigFunction")?);
            }

            for attribute in &method.attributes {
                let TwigAttribute::Test(a) = attribute else {
                    continue;
                };
                let callable = options(
                    TwigCallable::test(&a.name, Some(&php)),
                    a.needs_context,
                    a.needs_environment.unwrap_or(needs_environment),
                    a.needs_charset,
                    a.needs_is_sandboxed,
                    variadic,
                    a.always_allowed_in_sandbox,
                    a.deprecation_info.as_ref(),
                );
                tests.insert(finish(callable, "AsTwigTest")?);
            }
        }

        // Assign all at the end to avoid inconsistent state in case of exception
        Ok(Callables {
            filters: filters.0,
            functions: functions.0,
            tests: tests.0,
        })
    }
}

/// Callables by name, in PHP array order: a later one of the same name
/// replaces the earlier one in its place (`$filters[$name] = $callable`).
#[derive(Default)]
struct Named(Vec<TwigCallable>);

impl Named {
    fn insert(&mut self, callable: TwigCallable) {
        if let Some(slot) = self.0.iter_mut().find(|c| c.name() == callable.name()) {
            *slot = callable;
        } else {
            self.0.push(callable);
        }
    }
}

/// The options the three attributes share; `None` is `?? false`.
#[allow(clippy::too_many_arguments, clippy::fn_params_excessive_bools)]
fn options(
    mut callable: TwigCallable,
    needs_context: Option<bool>,
    needs_environment: bool,
    needs_charset: Option<bool>,
    needs_is_sandboxed: Option<bool>,
    variadic: bool,
    always_allowed_in_sandbox: Option<bool>,
    deprecation_info: Option<&DeprecatedCallableInfo>,
) -> TwigCallable {
    if needs_context.unwrap_or(false) {
        callable = callable.needs_context();
    }
    if needs_environment {
        callable = callable.needs_environment();
    }
    if needs_charset.unwrap_or(false) {
        callable = callable.needs_charset();
    }
    if needs_is_sandboxed.unwrap_or(false) {
        callable = callable.needs_is_sandboxed();
    }
    if variadic {
        callable = callable.variadic();
    }
    if always_allowed_in_sandbox.unwrap_or(false) {
        callable = callable.always_allowed_in_sandbox();
    }
    if let Some(info) = deprecation_info {
        callable = callable.deprecated(info.clone());
    }
    callable
}

/// `is_safe` and `is_safe_callback`.
fn safety(
    mut callable: TwigCallable,
    is_safe: Option<&[String]>,
    is_safe_callback: Option<SafeCallback>,
) -> TwigCallable {
    if let Some(strategies) = is_safe {
        let strategies: Vec<&str> = strategies.iter().map(String::as_str).collect();
        callable = callable.safe(&strategies);
    }
    if let Some(callback) = is_safe_callback {
        callable = callable.safe_callback(callback);
    }
    callable
}

impl Extension for AttributeExtension {
    /// The extension is registered under the class it reads, so that
    /// `getExtension($class)` finds it (`ExtensionSet::getExtension()`).
    fn name(&self) -> &str {
        self.get_class()
    }

    fn named_functions(&self) -> &'static [NamedFunction] {
        self.named_functions
    }

    fn check(&self) -> Result<(), Error> {
        self.callables().map(|_| ())
    }

    fn filters(&self) -> Vec<TwigCallable> {
        self.get_filters().unwrap_or_default()
    }

    fn functions(&self) -> Vec<TwigCallable> {
        self.get_functions().unwrap_or_default()
    }

    fn tests(&self) -> Vec<TwigCallable> {
        self.get_tests().unwrap_or_default()
    }
}
