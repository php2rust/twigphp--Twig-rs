//! `twig::object`: Twig's objects as PHP objects for a container, called
//! as a container calls them (`call_method()` on the values), on the
//! thread that made them and on another one.
//!
//! Upstream: none

use std::rc::Rc;
use std::{slice, thread};

use php2rs_compatibility_tools::value::value::same_object;
use php2rs_compatibility_tools::value::{
    Key, PhpArray, PhpObject, PhpString, Thrown, Value, php_array,
};
use twig::extension::Extension;
use twig::extension::debug::DebugExtension;
use twig::object::{
    Bound, EnvironmentObject, ExtensionObject, FilesystemLoaderObject, RuntimeLoaderObject,
    ThreadBound,
};
use twig::{Environment, Error};

/// `$object->$method(...$arguments)`, its exception as `Class: message`.
fn call(object: &Value, method: &str, arguments: &[Value]) -> Result<Value, String> {
    object
        .as_object()
        .unwrap()
        .call_method(method, arguments)
        .unwrap_or_else(|| panic!("{method}() is not a method"))
        .map_err(|e| format!("{}: {}", e.class, e.message.to_string_lossy()))
}

fn string(s: &str) -> Value {
    Value::String(PhpString::from(s))
}

fn loader() -> Value {
    FilesystemLoaderObject::construct(&Value::Array(PhpArray::new()), &Value::Null).unwrap()
}

#[test]
fn a_filesystem_loader_takes_its_paths_from_calls() {
    let dir = env!("CARGO_MANIFEST_DIR").replace('\\', "/") + "/tests";
    let loader = loader();
    assert_eq!(
        "Twig\\Loader\\FilesystemLoader",
        loader.as_object().unwrap().class()
    );
    assert!(
        loader
            .as_object()
            .unwrap()
            .instance_of("Twig\\Loader\\LoaderInterface")
    );

    call(&loader, "addPath", &[string(&dir)]).unwrap();
    call(&loader, "addPath", &[string(&dir), string("ns")]).unwrap();

    let Value::Array(paths) = call(&loader, "getPaths", &[]).unwrap() else {
        panic!("getPaths() is not an array");
    };
    assert_eq!(Some(&string(&dir)), paths.get(&Key::Int(0)));
    let Value::Array(namespaces) = call(&loader, "getNamespaces", &[]).unwrap() else {
        panic!("getNamespaces() is not an array");
    };
    assert_eq!(2, namespaces.len());
    assert_eq!(
        Err("Twig\\Error\\LoaderError: The \"/does/not/exist\" directory does not exist (\"/does/not/exist\").".to_owned()),
        call(&loader, "addPath", &[string("/does/not/exist")]).map(|_| ())
    );
}

#[test]
fn an_environment_keeps_its_calls_until_it_is_needed() {
    let twig = EnvironmentObject::construct(
        &loader(),
        &Value::Array(php_array!["debug" => true, "strict_variables" => true]),
    )
    .unwrap();
    assert_eq!("Twig\\Environment", twig.as_object().unwrap().class());
    assert_eq!(Ok(Value::Bool(true)), call(&twig, "isDebug", &[]));

    let debug = ExtensionObject::value(Rc::new(DebugExtension::new(false)));
    call(&twig, "addExtension", slice::from_ref(&debug)).unwrap();
    assert_eq!(
        Ok(Value::Bool(true)),
        call(
            &twig,
            "hasExtension",
            &[string("Twig\\Extension\\DebugExtension")]
        )
    );
    assert_eq!(
        Err("LogicException: Unable to register extension \"Twig\\Extension\\DebugExtension\" as it is already registered.".to_owned()),
        call(&twig, "addExtension", slice::from_ref(&debug)).map(|_| ())
    );
    call(&twig, "addGlobal", &[string("app"), string("the app")]).unwrap();

    // getExtension() gives the object that was added, without building.
    let same = call(
        &twig,
        "getExtension",
        &[string("\\Twig\\Extension\\DebugExtension")],
    )
    .unwrap();
    assert!(same_object(
        debug.as_object().unwrap(),
        same.as_object().unwrap()
    ));

    // The core extension's options, as EnvironmentConfigurator sets them.
    let core = call(
        &twig,
        "getExtension",
        &[string("Twig\\Extension\\CoreExtension")],
    )
    .unwrap();
    call(&core, "setDateFormat", &[string("Y-m-d"), Value::Null]).unwrap();
    call(
        &core,
        "setNumberFormat",
        &[Value::Int(2), string(","), string(" ")],
    )
    .unwrap();
    call(&core, "setTimezone", &[string("Europe/Paris")]).unwrap();

    let env = ThreadBound::get::<EnvironmentObject>(&twig)
        .unwrap()
        .environment()
        .unwrap();
    let options = env.core_options();
    assert_eq!(
        [b"Y-m-d".to_vec(), b"%d days".to_vec()],
        options.date_formats
    );
    assert_eq!((2, b",".to_vec(), b" ".to_vec()), options.number_format);
    assert_eq!(Some("Europe/Paris".to_owned()), options.timezone);
    drop(options);
    assert_eq!(
        Some(&string("the app")),
        env.globals().get(&Key::from("app"))
    );
    assert!(env.has_extension("Twig\\Extension\\DebugExtension"));

    // The extensions are initialized: PHP's LogicException.
    let other = ExtensionObject::value(Rc::new(OtherExtension));
    assert_eq!(
        Err("LogicException: Unable to register extension \"OtherExtension\" as extensions have already been initialized.".to_owned()),
        call(&twig, "addExtension", &[other]).map(|_| ())
    );
}

struct OtherExtension;

impl Extension for OtherExtension {
    fn name(&self) -> &'static str {
        "OtherExtension"
    }
}

#[test]
fn arguments_of_the_wrong_type_are_type_errors() {
    assert_eq!(
        Some("TypeError".to_owned()),
        EnvironmentObject::construct(&string("loader"), &Value::Null)
            .err()
            .map(|e| e.class().to_owned())
    );
    let twig = EnvironmentObject::construct(&loader(), &Value::Null).unwrap();
    assert!(
        call(&twig, "addExtension", &[string("x")])
            .unwrap_err()
            .starts_with("TypeError: Twig\\Environment::addExtension(): Argument #1 must be of type Twig\\Extension\\ExtensionInterface, string given")
    );
    assert!(
        call(&twig, "addExtension", &[])
            .unwrap_err()
            .starts_with("ArgumentCountError: ")
    );
}

/// A runtime of a container.
struct GreetingRuntime(&'static str);

impl Bound for GreetingRuntime {}

/// A `ServiceLocator` with one service.
#[derive(Debug)]
struct Locator(&'static str, Value);

impl PhpObject for Locator {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\DependencyInjection\\ServiceLocator"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let id = arguments.first()?.to_php_string()?;
        let known = id.as_bytes() == self.0.as_bytes();
        match name {
            "has" => Some(Ok(Value::Bool(known))),
            "get" if known => Some(Ok(self.1.clone())),
            "get" => Some(Err(Thrown::new(
                "Symfony\\Component\\DependencyInjection\\Exception\\ServiceNotFoundException",
                format!("Service \"{}\" not found.", id.to_string_lossy()),
                0,
            ))),
            _ => None,
        }
    }
}

#[test]
fn a_runtime_from_a_container_is_the_twig_object_behind_its_handle() {
    let runtime = ThreadBound::value("GreetingRuntime", Rc::new(GreetingRuntime("hello")));
    let locator = Value::new_object(Locator("GreetingRuntime", runtime));
    let loader = RuntimeLoaderObject::container(locator);
    assert!(
        loader
            .as_object()
            .unwrap()
            .instance_of("Twig\\RuntimeLoader\\RuntimeLoaderInterface")
    );

    let twig = EnvironmentObject::construct(&self::loader(), &Value::Null).unwrap();
    call(&twig, "addRuntimeLoader", &[loader]).unwrap();
    let env: Rc<Environment> = ThreadBound::get::<EnvironmentObject>(&twig)
        .unwrap()
        .environment()
        .unwrap();

    assert_eq!(
        "hello",
        env.runtime_of::<GreetingRuntime>("GreetingRuntime")
            .unwrap()
            .0
    );
    let error: Error = env.runtime_of::<GreetingRuntime>("Other").err().unwrap();
    assert_eq!(b"Unable to load the \"Other\" runtime.", error.message());
}

#[test]
fn on_another_thread_an_object_is_never_reached() {
    let twig = EnvironmentObject::construct(&loader(), &Value::Null).unwrap();
    let elsewhere = twig.clone();
    let result = thread::spawn(move || {
        let result = call(&elsewhere, "isDebug", &[]);
        assert!(ThreadBound::get::<EnvironmentObject>(&elsewhere).is_none());
        // Dropped on this thread: the object stays with its own.
        drop(elsewhere);
        result
    })
    .join()
    .unwrap();
    assert_eq!(
        Err("LogicException: The \"Twig\\Environment\" object belongs to another thread: Twig's objects are used on the thread that made them.".to_owned()),
        result
    );
    assert_eq!(Ok(Value::Bool(false)), call(&twig, "isDebug", &[]));
}
