//! `twig::object::EnvironmentObject` renders a template its
//! `FilesystemLoader` object finds, as a container builds and configures
//! the `twig` service: the template is compiled by the build script (the
//! `environment_object` set) and written by the test; the global, the
//! core extension's options and the context are given through the
//! objects' methods.
//!
//! Upstream: none

use std::path::PathBuf;
use std::{env, fs, process};

use php2rs_compatibility_tools::value::value::same_object;
use php2rs_compatibility_tools::value::{PhpString, Value, php_array};
use twig::object::{EnvironmentObject, FilesystemLoaderObject, add_compiled_templates};

use crate::filesystem_loader_test as filesystem;

/// A directory removed when the test ends.
struct RemoveDir(PathBuf);

impl Drop for RemoveDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn call(object: &Value, method: &str, arguments: &[Value]) -> Value {
    object
        .as_object()
        .unwrap()
        .call_method(method, arguments)
        .unwrap()
        .unwrap_or_else(|e| panic!("{}: {}", e.class, e.message.to_string_lossy()))
}

fn string(s: &str) -> Value {
    Value::String(PhpString::from(s))
}

#[test]
fn the_environment_renders_through_its_loader_object() {
    let dir = env::temp_dir().join(format!("twig-environment-object-test-{}", process::id()));
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("index.twig"),
        "{{ app }}: {{ name|upper }} {{ 1234.567|number_format }} {{ 86400|date }}",
    )
    .unwrap();
    let dir = RemoveDir(dir);
    add_compiled_templates(&filesystem::compiled(&["environment_object"]));

    let loader =
        FilesystemLoaderObject::construct(&Value::Array(php_array![]), &Value::Null).unwrap();
    call(&loader, "addPath", &[string(dir.0.to_str().unwrap())]);
    let twig = EnvironmentObject::construct(
        &loader,
        &Value::Array(php_array![
            "cache" => "/unused/twig",
            "charset" => "UTF-8",
            "debug" => true,
            "strict_variables" => true,
            "autoescape" => "name",
        ]),
    )
    .unwrap();
    call(&twig, "addGlobal", &[string("app"), string("the app")]);

    let core = call(
        &twig,
        "getExtension",
        &[string("Twig\\Extension\\CoreExtension")],
    );
    call(
        &core,
        "setDateFormat",
        &[string("Y-m-d"), string("%d days")],
    );
    call(&core, "setTimezone", &[string("UTC")]);
    call(
        &core,
        "setNumberFormat",
        &[Value::Int(1), string("."), string(" ")],
    );

    assert_eq!(
        string("the app: TWIG 1 234.6 1970-01-02"),
        call(
            &twig,
            "render",
            &[
                string("index.twig"),
                Value::Array(php_array!["name" => "twig"])
            ]
        )
    );
    assert!(same_object(
        loader.as_object().unwrap(),
        call(&twig, "getLoader", &[]).as_object().unwrap()
    ));
}
