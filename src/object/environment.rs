//! `Twig\Environment` as a PHP object, built by a container: `new
//! Environment($loader, $options)`, then the method calls of its service
//! definition (`addExtension()`, `addGlobal()`, `addRuntimeLoader()`,
//! `registerUndefined*Callback()`) and its configurator, which reaches the
//! core extension's options through `getExtension(CoreExtension::class)`.
//!
//! [`Environment`] takes its extensions when it is made, so until the
//! environment is first needed (`render()`, `getExtension()`...) the
//! object keeps the loader, the options, the extensions and the other
//! calls, in order, and then builds it. PHP initializes the extensions
//! lazily too; an extension added once the environment is built is
//! refused with the `LogicException` PHP throws once they are
//! initialized.
//!
//! The loader is a source loader (`FilesystemLoader`): its templates are
//! the ones compiled ahead of time by the application's build
//! ([`add_compiled_templates`]), found as [`CompiledLoader`] finds them.
//! The `cache` and `auto_reload` options, which concern PHP's cache of
//! compiled classes, have nothing to do.
//!
//! Upstream: twig/twig src/Environment.php

use std::cell::RefCell;
use std::mem;
use std::rc::Rc;

use php2rs_compatibility_tools::value::object::Closure;
use php2rs_compatibility_tools::value::ops::to_int;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown, Value};

use super::{
    Bound, ExtensionObject, ThreadBound, argument, bound_argument, list, string_argument,
    type_error,
};
use crate::environment::{Autoescape, Environment, EnvironmentOptions};
use crate::error::Error;
use crate::extension::Extension;
use crate::loader::{CompiledEntry, CompiledLoader, TemplateLoader};
use crate::runtime::ClosureResult;
use crate::token_parser::TokenParser;

thread_local! {
    /// The templates the application compiled, for the environments made
    /// on this thread.
    static COMPILED: RefCell<Vec<CompiledEntry>> = const { RefCell::new(Vec::new()) };
}

/// Makes the compiled templates of the application's build known to the
/// environments made from now on, on this thread: PHP's cache of compiled
/// templates.
pub fn add_compiled_templates(templates: &[CompiledEntry]) {
    COMPILED.with(|compiled| compiled.borrow_mut().extend_from_slice(templates));
}

/// The extensions every environment has.
const CORE_EXTENSIONS: [&str; 3] = [
    "Twig\\Extension\\CoreExtension",
    "Twig\\Extension\\EscaperExtension",
    "Twig\\Extension\\OptimizerExtension",
];

/// A call made before the environment is built.
type Deferred = Box<dyn FnOnce(&Environment) -> Result<(), Error>>;

/// What the environment's constructor and calls gave, until it is built.
struct Pending {
    loader: Option<Rc<dyn TemplateLoader>>,
    options: EnvironmentOptions,
    extensions: Vec<Rc<dyn Extension>>,
    calls: Vec<Deferred>,
}

enum State {
    Pending(Box<Pending>),
    Built(Rc<Environment>),
}

/// `Twig\Environment`.
#[expect(
    clippy::struct_excessive_bools,
    reason = "mirrors the PHP class's bool options"
)]
pub struct EnvironmentObject {
    state: RefCell<State>,
    /// The loader, as it was given (`getLoader()`).
    loader: RefCell<Value>,
    /// The extensions added, as they were given (`getExtension()`).
    extensions: RefCell<Vec<(String, Value)>>,
    debug: bool,
    strict_variables: bool,
}

impl EnvironmentObject {
    /// `Twig\Environment`.
    pub const CLASS: &str = "Twig\\Environment";

    /// `new Environment($loader, $options)`.
    pub fn construct(loader: &Value, options: &Value) -> Result<Value, Error> {
        const METHOD: &str = "Twig\\Environment::__construct";
        let template_loader = template_loader(loader, METHOD)?;
        let options = match options {
            Value::Array(options) => options.clone(),
            Value::Null => PhpArray::new(),
            other => return Err(type_error(METHOD, 1, "array", other)),
        };
        let options = environment_options(&options)?;
        let object = Self {
            debug: options.debug,
            strict_variables: options.strict_variables,
            state: RefCell::new(State::Pending(Box::new(Pending {
                loader: Some(template_loader),
                options,
                extensions: Vec::new(),
                calls: Vec::new(),
            }))),
            loader: RefCell::new(loader.clone()),
            extensions: RefCell::new(Vec::new()),
        };
        Ok(ThreadBound::value(Self::CLASS, Rc::new(object)))
    }

    /// The environment, built at the first call that needs it.
    pub fn environment(&self) -> Result<Rc<Environment>, Error> {
        let pending = {
            let mut state = self.state.borrow_mut();
            match &mut *state {
                State::Built(environment) => return Ok(environment.clone()),
                State::Pending(pending) => Pending {
                    loader: pending.loader.take(),
                    options: pending.options.clone(),
                    extensions: mem::take(&mut pending.extensions),
                    calls: mem::take(&mut pending.calls),
                },
            }
        };
        let environment = Rc::new(Environment::with_options(
            pending.extensions,
            pending.options,
        )?);
        if let Some(loader) = pending.loader {
            environment.set_loader(loader);
        }
        *self.state.borrow_mut() = State::Built(environment.clone());
        for call in pending.calls {
            call(&environment)?;
        }
        Ok(environment)
    }

    /// Runs `call` on the environment now if it is built, else when it is.
    fn defer(
        &self,
        call: impl FnOnce(&Environment) -> Result<(), Error> + 'static,
    ) -> Result<(), Error> {
        let built = match &mut *self.state.borrow_mut() {
            State::Built(environment) => environment.clone(),
            State::Pending(pending) => {
                pending.calls.push(Box::new(call));
                return Ok(());
            }
        };
        call(&built)
    }

    /// `addExtension($extension)`.
    fn add_extension(&self, arguments: &[Value]) -> Result<(), Error> {
        const METHOD: &str = "Twig\\Environment::addExtension";
        let value = argument(arguments, 0, METHOD)?;
        let extension =
            bound_argument(arguments, 0, METHOD, "Twig\\Extension\\ExtensionInterface")?
                .extension()
                .ok_or_else(|| {
                    type_error(METHOD, 0, "Twig\\Extension\\ExtensionInterface", value)
                })?;
        let name = extension.name().to_owned();
        let registered = CORE_EXTENSIONS.contains(&name.as_str())
            || self.extensions.borrow().iter().any(|(n, _)| *n == name);
        if registered {
            return Err(Error::logic(format!(
                "Unable to register extension \"{name}\" as it is already registered."
            )));
        }
        match &mut *self.state.borrow_mut() {
            State::Pending(pending) => pending.extensions.push(extension),
            State::Built(_) => {
                return Err(Error::logic(format!(
                    "Unable to register extension \"{name}\" as extensions have already been initialized."
                )));
            }
        }
        self.extensions.borrow_mut().push((name, value.clone()));
        Ok(())
    }

    /// `getExtension($class)`: the extension object given to
    /// `addExtension()`, or the core one.
    fn get_extension(&self, arguments: &[Value]) -> Result<Value, Error> {
        let name = string_argument(arguments, 0, "Twig\\Environment::getExtension")?;
        let name = String::from_utf8_lossy(&name);
        let name = name.trim_start_matches('\\');
        if let Some((_, value)) = self.extensions.borrow().iter().find(|(n, _)| n == name) {
            return Ok(value.clone());
        }
        let environment = self.environment()?;
        let extension = environment.extension(name)?;
        if extension.name() == CORE_EXTENSIONS[0] {
            return Ok(ThreadBound::value(
                CORE_EXTENSIONS[0],
                Rc::new(CoreExtensionObject(environment)),
            ));
        }
        Ok(ExtensionObject::value(extension))
    }

    /// `hasExtension($class)`.
    fn has_extension(&self, arguments: &[Value]) -> Result<Value, Error> {
        let name = string_argument(arguments, 0, "Twig\\Environment::hasExtension")?;
        let name = String::from_utf8_lossy(&name);
        let name = name.trim_start_matches('\\');
        Ok(Value::Bool(
            CORE_EXTENSIONS.contains(&name)
                || self.extensions.borrow().iter().any(|(n, _)| n == name),
        ))
    }

    /// `render($name, $context)`.
    fn render(&self, arguments: &[Value]) -> Result<Value, Error> {
        const METHOD: &str = "Twig\\Environment::render";
        let name = string_argument(arguments, 0, METHOD)?;
        let context = match arguments.get(1) {
            None | Some(Value::Null) => PhpArray::new(),
            Some(Value::Array(context)) => context.clone(),
            Some(other) => return Err(type_error(METHOD, 1, "array", other)),
        };
        let rendered = self.environment()?.render(&name, context)?;
        Ok(Value::String(PhpString::from(rendered)))
    }

    /// `register*Callback($callable)`.
    fn register_callback(&self, method: &str, arguments: &[Value]) -> Result<(), Error> {
        let callable = argument(arguments, 0, method)?.clone();
        check_callable(&callable, method)?;
        match method {
            "Twig\\Environment::registerUndefinedFilterCallback" => self.defer(move |env| {
                env.register_undefined_filter_callback(move |name| {
                    callable_result(&callable, name)
                });
                Ok(())
            }),
            "Twig\\Environment::registerUndefinedFunctionCallback" => self.defer(move |env| {
                env.register_undefined_function_callback(move |name| {
                    callable_result(&callable, name)
                });
                Ok(())
            }),
            _ => self.defer(move |env| {
                env.register_undefined_token_parser_callback(move |name| {
                    callable_result::<Rc<dyn TokenParser>>(&callable, name)
                });
                Ok(())
            }),
        }
    }
}

impl Bound for EnvironmentObject {
    fn call_method(
        self: Rc<Self>,
        name: &str,
        arguments: &[Value],
    ) -> Option<Result<Value, Error>> {
        let result = match name.to_ascii_lowercase().as_str() {
            "addextension" => self.add_extension(arguments).map(|()| Value::Null),
            "getextension" => self.get_extension(arguments),
            "hasextension" => self.has_extension(arguments),
            "addglobal" => (|| {
                const METHOD: &str = "Twig\\Environment::addGlobal";
                let name =
                    String::from_utf8_lossy(&string_argument(arguments, 0, METHOD)?).into_owned();
                let value = argument(arguments, 1, METHOD)?.clone();
                self.defer(move |env| env.add_global(&name, value))
                    .map(|()| Value::Null)
            })(),
            "addruntimeloader" => (|| {
                const METHOD: &str = "Twig\\Environment::addRuntimeLoader";
                let value = argument(arguments, 0, METHOD)?;
                let loader = bound_argument(
                    arguments,
                    0,
                    METHOD,
                    "Twig\\RuntimeLoader\\RuntimeLoaderInterface",
                )?
                .runtime_loader()
                .ok_or_else(|| {
                    type_error(
                        METHOD,
                        0,
                        "Twig\\RuntimeLoader\\RuntimeLoaderInterface",
                        value,
                    )
                })?;
                self.defer(move |env| {
                    env.add_runtime_loader(loader);
                    Ok(())
                })
                .map(|()| Value::Null)
            })(),
            "setloader" => (|| {
                const METHOD: &str = "Twig\\Environment::setLoader";
                let value = argument(arguments, 0, METHOD)?;
                let loader = template_loader(value, METHOD)?;
                *self.loader.borrow_mut() = value.clone();
                self.defer(move |env| {
                    env.set_loader(loader);
                    Ok(())
                })
                .map(|()| Value::Null)
            })(),
            "getloader" => Ok(self.loader.borrow().clone()),
            "registerundefinedfiltercallback" => self
                .register_callback(
                    "Twig\\Environment::registerUndefinedFilterCallback",
                    arguments,
                )
                .map(|()| Value::Null),
            "registerundefinedfunctioncallback" => self
                .register_callback(
                    "Twig\\Environment::registerUndefinedFunctionCallback",
                    arguments,
                )
                .map(|()| Value::Null),
            "registerundefinedtokenparsercallback" => self
                .register_callback(
                    "Twig\\Environment::registerUndefinedTokenParserCallback",
                    arguments,
                )
                .map(|()| Value::Null),
            "render" => self.render(arguments),
            "getcharset" => self
                .environment()
                .map(|env| Value::String(PhpString::from(env.charset().to_vec()))),
            "isdebug" => Ok(Value::Bool(self.debug)),
            "isstrictvariables" => Ok(Value::Bool(self.strict_variables)),
            "getglobals" => self.environment().map(|env| Value::Array(env.globals())),
            "resetglobals" => self.environment().map(|env| {
                env.reset_globals();
                Value::Null
            }),
            _ => return None,
        };
        Some(result)
    }

    fn methods(&self) -> Vec<String> {
        [
            "addExtension",
            "getExtension",
            "hasExtension",
            "addGlobal",
            "addRuntimeLoader",
            "setLoader",
            "getLoader",
            "registerUndefinedFilterCallback",
            "registerUndefinedFunctionCallback",
            "registerUndefinedTokenParserCallback",
            "render",
            "getCharset",
            "isDebug",
            "isStrictVariables",
            "getGlobals",
            "resetGlobals",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect()
    }
}

/// `Twig\Extension\CoreExtension` of a built environment: its options.
pub struct CoreExtensionObject(pub Rc<Environment>);

impl Bound for CoreExtensionObject {
    fn call_method(
        self: Rc<Self>,
        name: &str,
        arguments: &[Value],
    ) -> Option<Result<Value, Error>> {
        let result = match name.to_ascii_lowercase().as_str() {
            // setDateFormat($format = null, $dateIntervalFormat = null)
            "setdateformat" => (|| {
                const METHOD: &str = "Twig\\Extension\\CoreExtension::setDateFormat";
                let mut options = self.0.core_options_mut();
                for (position, format) in options.date_formats.iter_mut().enumerate() {
                    if arguments.get(position).is_some_and(|v| !v.is_null()) {
                        *format = string_argument(arguments, position, METHOD)?;
                    }
                }
                Ok(Value::Null)
            })(),
            "getdateformat" => {
                let options = self.0.core_options();
                Ok(Value::Array(list(
                    options
                        .date_formats
                        .iter()
                        .map(|f| Value::String(PhpString::from(f.clone()))),
                )))
            }
            // setTimezone($timezone): a name (a `DateTimeZone` is not
            // supported).
            "settimezone" => {
                string_argument(arguments, 0, "Twig\\Extension\\CoreExtension::setTimezone").map(
                    |timezone| {
                        self.0.core_options_mut().timezone =
                            Some(String::from_utf8_lossy(&timezone).into_owned());
                        Value::Null
                    },
                )
            }
            // setNumberFormat($decimal, $decimalPoint, $thousandSep)
            "setnumberformat" => (|| {
                const METHOD: &str = "Twig\\Extension\\CoreExtension::setNumberFormat";
                let decimals = match argument(arguments, 0, METHOD)? {
                    Value::Int(i) => *i,
                    other => to_int(other),
                };
                let point = string_argument(arguments, 1, METHOD)?;
                let separator = string_argument(arguments, 2, METHOD)?;
                self.0.core_options_mut().number_format = (decimals, point, separator);
                Ok(Value::Null)
            })(),
            "getnumberformat" => {
                let options = self.0.core_options();
                let (decimals, point, separator) = &options.number_format;
                Ok(Value::Array(list([
                    Value::Int(*decimals),
                    Value::String(PhpString::from(point.clone())),
                    Value::String(PhpString::from(separator.clone())),
                ])))
            }
            _ => return None,
        };
        Some(result)
    }

    fn methods(&self) -> Vec<String> {
        [
            "setDateFormat",
            "getDateFormat",
            "setTimezone",
            "setNumberFormat",
            "getNumberFormat",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect()
    }

    fn instance_of(&self, class: &str) -> bool {
        class.eq_ignore_ascii_case("Twig\\Extension\\ExtensionInterface")
            || class.eq_ignore_ascii_case("Twig\\Extension\\AbstractExtension")
    }

    fn extension(self: Rc<Self>) -> Option<Rc<dyn Extension>> {
        self.0.extension(CORE_EXTENSIONS[0]).ok()
    }
}

/// The compiled templates of a loader object: a source loader's templates
/// among the application's compiled ones.
fn template_loader(value: &Value, method: &str) -> Result<Rc<dyn TemplateLoader>, Error> {
    let object = ThreadBound::object(value)
        .ok_or_else(|| type_error(method, 0, "Twig\\Loader\\LoaderInterface", value))?;
    if let Some(loader) = object.clone().template_loader() {
        return Ok(loader);
    }
    let loader = object
        .loader()
        .ok_or_else(|| type_error(method, 0, "Twig\\Loader\\LoaderInterface", value))?;
    let compiled = COMPILED.with(|compiled| compiled.borrow().clone());
    Ok(Rc::new(CompiledLoader::new(loader, compiled)))
}

/// The options of `new Environment($loader, $options)`.
fn environment_options(options: &PhpArray) -> Result<EnvironmentOptions, Error> {
    let get = |name: &str| options.get(&Key::from(name));
    let mut result = EnvironmentOptions::default();
    if let Some(debug) = get("debug") {
        result.debug = debug.is_truthy();
    }
    if let Some(charset) = get("charset")
        && let Some(charset) = charset.to_php_string()
    {
        result.charset = charset.as_bytes().to_vec();
    }
    if let Some(strict) = get("strict_variables") {
        result.strict_variables = strict.is_truthy();
    }
    if let Some(optimizations) = get("optimizations") {
        result.optimizations = to_int(optimizations);
    }
    match get("autoescape") {
        None => {}
        Some(Value::Bool(false)) => result.autoescape = Autoescape::Off,
        Some(Value::String(s)) if s.as_bytes() == b"name" => result.autoescape = Autoescape::Name,
        Some(Value::String(s)) => result.autoescape = Autoescape::Strategy(s.as_bytes().to_vec()),
        Some(other) => {
            return Err(Error::logic(format!(
                "An \"autoescape\" option of type {} (a callable) is not supported by this port.",
                other.debug_type()
            )));
        }
    }
    Ok(result)
}

/// A PHP callable a container gives: `[$object, 'method']` or a
/// `Closure`.
fn check_callable(callable: &Value, method: &str) -> Result<(), Error> {
    let ok = match callable {
        Value::Array(pair) => {
            pair.len() == 2
                && matches!(pair.get(&Key::Int(0)), Some(Value::Object(_)))
                && matches!(pair.get(&Key::Int(1)), Some(Value::String(_)))
        }
        Value::Object(object) => object.class() == Closure::CLASS,
        _ => false,
    };
    if ok {
        Ok(())
    } else {
        Err(type_error(method, 0, "callable", callable))
    }
}

/// Calls an undefined-callable callback with the name: `false` is no
/// callable; what it throws is thrown.
fn callable_result<T>(callable: &Value, name: &[u8]) -> Result<Option<T>, Error> {
    let arguments = [Value::String(PhpString::from(name))];
    let result = match callable {
        Value::Array(pair) => {
            let (Some(Value::Object(object)), Some(Value::String(method))) =
                (pair.get(&Key::Int(0)), pair.get(&Key::Int(1)))
            else {
                return Err(Error::logic("The callback is not callable."));
            };
            let method = method.to_string_lossy();
            object.call_method(&method, &arguments).unwrap_or_else(|| {
                Err(Thrown::new(
                    "Error",
                    format!("Call to undefined method {}::{method}()", object.class()),
                    0,
                ))
            })?
        }
        Value::Object(object) => match object.downcast_ref::<Closure>() {
            Some(closure) => closure.call(&arguments).returned()?,
            None => return Err(Error::logic("The callback is not callable.")),
        },
        _ => return Err(Error::logic("The callback is not callable.")),
    };
    match result {
        Value::Bool(false) => Ok(None),
        other => Err(Error::logic(format!(
            "An undefined-callable callback that returns {} (a Twig callable made in PHP) is not supported by this port.",
            other.debug_type()
        ))),
    }
}
