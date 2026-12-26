//! Twig's objects as PHP objects, for a container that builds them.
//!
//! A dependency-injection container (symfony-rs's `ContainerBuilder`,
//! through the class registry's constructors) makes `Twig\Environment`,
//! its loader, extensions and runtime loaders, and the runtimes, as
//! services.
//!
//! A container holds [`Value`]s, whose objects are `Send + Sync`. Twig's
//! types are not: they share state with `Rc` and `RefCell`, as a PHP
//! request runs on one thread. A [`ThreadBound`] object is a handle to a
//! Twig object kept by the thread that made it: on that thread its
//! methods run, as PHP's do; on another one each call is a
//! `LogicException`, and the object is never reached. Dropping the last
//! handle on its thread drops the object; dropped on another thread, the
//! object stays until its thread ends.
//!
//! What a handle can stand for is a [`Bound`] type: its PHP methods
//! ([`Bound::call_method`]) and the Twig roles it can play (a template
//! loader, an extension, a runtime loader), which the
//! [`EnvironmentObject`]'s methods (`addExtension()`, `addRuntimeLoader()`
//! ...) ask for. A runtime given by a container (`ContainerRuntimeLoader`)
//! is such a handle: [`crate::Environment::runtime_of`] finds the Twig
//! object behind it.
//!
//! Upstream: none

mod environment;

use std::any::Any;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
#[expect(
    clippy::disallowed_types,
    reason = "psr-container's Throwable is shared, as a PHP exception object is"
)]
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread::{self, ThreadId};
use std::{error, fmt};

pub use environment::{CoreExtensionObject, EnvironmentObject, add_compiled_templates};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, PhpString, Thrown, Value};
use psr_container::{ContainerInterface, Throwable};

use crate::error::Error;
use crate::extension::Extension;
use crate::loader::{FilesystemLoader, Loader, MAIN_NAMESPACE, TemplateLoader};
use crate::runtime_loader::{ContainerRuntimeLoader, RuntimeLoaderInterface};

/// A Twig object that a [`ThreadBound`] handle stands for.
pub trait Bound: Any {
    /// `$object->$name(...$arguments)` for a public method (PHP matches
    /// method names without case); `None` when there is no such method.
    fn call_method(
        self: Rc<Self>,
        _name: &str,
        _arguments: &[Value],
    ) -> Option<Result<Value, Error>> {
        None
    }

    /// The public methods, as `get_class_methods()` lists them.
    fn methods(&self) -> Vec<String> {
        Vec::new()
    }

    /// `$object instanceof $class` for a parent class or an interface.
    fn instance_of(&self, _class: &str) -> bool {
        false
    }

    /// The object as a `LoaderInterface`.
    fn loader(self: Rc<Self>) -> Option<Rc<dyn Loader>> {
        None
    }

    /// The object as the compiled templates of a loader.
    fn template_loader(self: Rc<Self>) -> Option<Rc<dyn TemplateLoader>> {
        None
    }

    /// The object as an `ExtensionInterface`.
    fn extension(self: Rc<Self>) -> Option<Rc<dyn Extension>> {
        None
    }

    /// The object as a `RuntimeLoaderInterface`.
    fn runtime_loader(self: Rc<Self>) -> Option<Rc<dyn RuntimeLoaderInterface>> {
        None
    }
}

thread_local! {
    /// The objects of this thread's handles, by handle id.
    static OBJECTS: RefCell<HashMap<u64, Rc<dyn Bound>>> = RefCell::new(HashMap::new());
}

/// The next handle id.
static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// A handle to a Twig object kept by the thread that made it.
pub struct ThreadBound {
    class: String,
    id: u64,
    thread: ThreadId,
}

impl ThreadBound {
    /// A handle to `object`, of the PHP class `class`, as a value.
    pub fn value<T: Bound>(class: impl Into<String>, object: Rc<T>) -> Value {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let object: Rc<dyn Bound> = object;
        OBJECTS.with(|objects| objects.borrow_mut().insert(id, object));
        Value::new_object(Self {
            class: class.into(),
            id,
            thread: thread::current().id(),
        })
    }

    /// The object behind a handle, on this thread; `None` for a value that
    /// is not a handle, a handle of another thread, or the object of a
    /// handle being dropped.
    pub fn object(value: &Value) -> Option<Rc<dyn Bound>> {
        let handle = value.as_object()?.downcast_ref::<Self>()?;
        handle.resolve().ok()
    }

    /// The object behind a handle as its Rust type, on this thread.
    pub fn get<T: Any>(value: &Value) -> Option<Rc<T>> {
        let object: Rc<dyn Any> = Self::object(value)?;
        object.downcast::<T>().ok()
    }

    /// The handle's object; on another thread, the `LogicException` each
    /// call is.
    fn resolve(&self) -> Result<Rc<dyn Bound>, Error> {
        if thread::current().id() != self.thread {
            return Err(Error::logic(format!(
                "The \"{}\" object belongs to another thread: Twig's objects are used on the thread that made them.",
                self.class
            )));
        }
        OBJECTS
            .try_with(|objects| objects.borrow().get(&self.id).cloned())
            .ok()
            .flatten()
            .ok_or_else(|| Error::logic(format!("The \"{}\" object is gone.", self.class)))
    }
}

impl Drop for ThreadBound {
    fn drop(&mut self) {
        if thread::current().id() != self.thread {
            return;
        }
        // Taken out of the map before it is dropped: its own handles may
        // be dropped with it.
        let object = OBJECTS
            .try_with(|objects| objects.borrow_mut().remove(&self.id))
            .ok()
            .flatten();
        drop(object);
    }
}

impl fmt::Debug for ThreadBound {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ThreadBound")
            .field("class", &self.class)
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

impl PhpObject for ThreadBound {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        self.class.eq_ignore_ascii_case(class)
            || self.resolve().is_ok_and(|object| object.instance_of(class))
    }

    fn methods(&self) -> Vec<String> {
        self.resolve()
            .map_or_else(|_| Vec::new(), |object| object.methods())
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let object = match self.resolve() {
            Ok(object) => object,
            Err(e) => return Some(Err(thrown(&e))),
        };
        object
            .call_method(name, arguments)
            .map(|result| result.map_err(|e| thrown(&e)))
    }
}

/// A list of values.
pub(crate) fn list(values: impl IntoIterator<Item = Value>) -> PhpArray {
    (0_i64..).map(Key::Int).zip(values).collect()
}

/// A Twig error as the exception PHP throws.
pub fn thrown(error: &Error) -> Thrown {
    Thrown::new(error.class(), PhpString::from(error.message()), 0)
}

/// The argument at `position`, or PHP's `ArgumentCountError` when the call
/// has fewer.
pub(crate) fn argument<'a>(
    arguments: &'a [Value],
    position: usize,
    method: &str,
) -> Result<&'a Value, Error> {
    arguments.get(position).ok_or_else(|| {
        Error::exception(
            "ArgumentCountError",
            format!(
                "Too few arguments to function {method}(), {} passed and at least {} expected",
                arguments.len(),
                position + 1
            ),
        )
    })
}

/// A string argument (PHP's coercion of a scalar).
pub(crate) fn string_argument(
    arguments: &[Value],
    position: usize,
    method: &str,
) -> Result<Vec<u8>, Error> {
    let value = argument(arguments, position, method)?;
    value
        .to_php_string()
        .map(|s| s.as_bytes().to_vec())
        .ok_or_else(|| type_error(method, position, "string", value))
}

/// PHP's `TypeError` for an argument of the wrong type.
pub(crate) fn type_error(method: &str, position: usize, expected: &str, given: &Value) -> Error {
    Error::exception(
        "TypeError",
        format!(
            "{method}(): Argument #{} must be of type {expected}, {} given",
            position + 1,
            given.debug_type()
        ),
    )
}

/// The Twig object of a handle argument, or a `TypeError`.
pub(crate) fn bound_argument(
    arguments: &[Value],
    position: usize,
    method: &str,
    expected: &str,
) -> Result<Rc<dyn Bound>, Error> {
    let value = argument(arguments, position, method)?;
    ThreadBound::object(value).ok_or_else(|| type_error(method, position, expected, value))
}

/// An `ExtensionInterface` object: any extension.
pub struct ExtensionObject(pub Rc<dyn Extension>);

impl ExtensionObject {
    /// The extension as a value of its class.
    pub fn value(extension: Rc<dyn Extension>) -> Value {
        let class = extension.name().to_owned();
        ThreadBound::value(class, Rc::new(Self(extension)))
    }
}

impl Bound for ExtensionObject {
    fn instance_of(&self, class: &str) -> bool {
        class.eq_ignore_ascii_case("Twig\\Extension\\ExtensionInterface")
    }

    fn extension(self: Rc<Self>) -> Option<Rc<dyn Extension>> {
        Some(self.0.clone())
    }
}

/// `Twig\Loader\FilesystemLoader`, with the methods a container calls.
pub struct FilesystemLoaderObject(pub Rc<FilesystemLoader>);

impl FilesystemLoaderObject {
    /// `Twig\Loader\FilesystemLoader`.
    pub const CLASS: &str = "Twig\\Loader\\FilesystemLoader";

    /// `new FilesystemLoader($paths, $rootPath)`.
    pub fn construct(paths: &Value, root_path: &Value) -> Result<Value, Error> {
        const METHOD: &str = "Twig\\Loader\\FilesystemLoader::__construct";
        let paths = match paths {
            Value::Array(paths) => paths
                .values()
                .filter_map(|p| p.to_php_string().map(|p| p.to_string_lossy().into_owned()))
                .collect(),
            Value::Null => Vec::new(),
            other => other
                .to_php_string()
                .map(|p| p.to_string_lossy().into_owned())
                .into_iter()
                .collect(),
        };
        let root = match root_path {
            Value::Null => None,
            Value::String(s) => Some(s.to_string_lossy().into_owned()),
            other => return Err(type_error(METHOD, 1, "?string", other)),
        };
        let loader = FilesystemLoader::new(paths, root.as_deref())?;
        Ok(ThreadBound::value(
            Self::CLASS,
            Rc::new(Self(Rc::new(loader))),
        ))
    }

    /// `$path` and `$namespace` of `addPath()` and `prependPath()`.
    fn path_and_namespace(arguments: &[Value], method: &str) -> Result<(String, String), Error> {
        let path = String::from_utf8_lossy(&string_argument(arguments, 0, method)?).into_owned();
        let namespace = match arguments.get(1) {
            None => MAIN_NAMESPACE.to_owned(),
            Some(_) => {
                String::from_utf8_lossy(&string_argument(arguments, 1, method)?).into_owned()
            }
        };
        Ok((path, namespace))
    }
}

impl Bound for FilesystemLoaderObject {
    fn call_method(
        self: Rc<Self>,
        name: &str,
        arguments: &[Value],
    ) -> Option<Result<Value, Error>> {
        let result = match name.to_ascii_lowercase().as_str() {
            "addpath" => {
                Self::path_and_namespace(arguments, "Twig\\Loader\\FilesystemLoader::addPath")
                    .and_then(|(path, namespace)| self.0.add_path(&path, &namespace))
                    .map(|()| Value::Null)
            }
            "prependpath" => {
                Self::path_and_namespace(arguments, "Twig\\Loader\\FilesystemLoader::prependPath")
                    .and_then(|(path, namespace)| self.0.prepend_path(&path, &namespace))
                    .map(|()| Value::Null)
            }
            "getpaths" => {
                let namespace = match arguments.first() {
                    None => Ok(MAIN_NAMESPACE.to_owned()),
                    Some(_) => {
                        string_argument(arguments, 0, "Twig\\Loader\\FilesystemLoader::getPaths")
                            .map(|n| String::from_utf8_lossy(&n).into_owned())
                    }
                };
                namespace.map(|namespace| {
                    Value::Array(list(self.0.paths(&namespace).into_iter().map(Value::from)))
                })
            }
            "getnamespaces" => Ok(Value::Array(list(
                self.0.namespaces().into_iter().map(Value::from),
            ))),
            "exists" => string_argument(arguments, 0, "Twig\\Loader\\FilesystemLoader::exists")
                .map(|name| Value::Bool(self.0.exists(&name))),
            _ => return None,
        };
        Some(result)
    }

    fn methods(&self) -> Vec<String> {
        [
            "addPath",
            "prependPath",
            "getPaths",
            "getNamespaces",
            "exists",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect()
    }

    fn instance_of(&self, class: &str) -> bool {
        class.eq_ignore_ascii_case("Twig\\Loader\\LoaderInterface")
    }

    fn loader(self: Rc<Self>) -> Option<Rc<dyn Loader>> {
        Some(self.0.clone())
    }
}

/// A `RuntimeLoaderInterface` object: any runtime loader.
pub struct RuntimeLoaderObject(pub Rc<dyn RuntimeLoaderInterface>);

impl RuntimeLoaderObject {
    /// `Twig\RuntimeLoader\ContainerRuntimeLoader`.
    pub const CONTAINER_RUNTIME_LOADER: &str = "Twig\\RuntimeLoader\\ContainerRuntimeLoader";

    /// The runtime loader as a value of the class `class`.
    pub fn value(class: impl Into<String>, loader: Rc<dyn RuntimeLoaderInterface>) -> Value {
        ThreadBound::value(class, Rc::new(Self(loader)))
    }

    /// `new ContainerRuntimeLoader($container)`, over a PSR-11 container
    /// object (a `ServiceLocator`).
    pub fn container(container: Value) -> Value {
        Self::value(
            Self::CONTAINER_RUNTIME_LOADER,
            Rc::new(ContainerRuntimeLoader::new(ObjectContainer(container))),
        )
    }
}

impl Bound for RuntimeLoaderObject {
    fn instance_of(&self, class: &str) -> bool {
        class.eq_ignore_ascii_case("Twig\\RuntimeLoader\\RuntimeLoaderInterface")
    }

    fn runtime_loader(self: Rc<Self>) -> Option<Rc<dyn RuntimeLoaderInterface>> {
        Some(self.0.clone())
    }
}

/// A PSR-11 container object as a [`ContainerInterface`]: its `has()` and
/// `get()` methods.
#[derive(Debug, Clone)]
pub struct ObjectContainer(pub Value);

/// What a container's method threw, as a PSR-11 error.
#[derive(Debug)]
struct ContainerError(Thrown);

impl fmt::Display for ContainerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0.message.to_string_lossy())
    }
}

impl error::Error for ContainerError {}

impl ObjectContainer {
    fn call(&self, method: &str, id: &[u8]) -> Result<Value, Thrown> {
        let Some(object) = self.0.as_object() else {
            return Err(Thrown::new(
                "Error",
                format!(
                    "Call to a member function {method}() on {}",
                    self.0.debug_type()
                ),
                0,
            ));
        };
        object
            .call_method(method, &[Value::String(PhpString::from(id))])
            .unwrap_or_else(|| {
                Err(Thrown::new(
                    "Error",
                    format!("Call to undefined method {}::{method}()", object.class()),
                    0,
                ))
            })
    }
}

impl ContainerInterface for ObjectContainer {
    #[expect(
        clippy::disallowed_types,
        reason = "psr-container's Throwable is shared, as a PHP exception object is"
    )]
    fn get(&self, id: &[u8]) -> Result<Value, Throwable> {
        self.call("get", id)
            .map_err(|thrown| -> Throwable { Arc::new(ContainerError(thrown)) })
    }

    fn has(&self, id: &[u8]) -> bool {
        self.call("has", id).is_ok_and(|v| v.is_truthy())
    }
}
