//! Compiles the test templates with `twig::compiler`, as a Twig cache
//! would hold them, into `templates.rs`, from the recorded vectors
//! (`tests/data/cache_extra.json`, recorded by
//! `oracle/recorders/twig_cache_extra.php`): `FUNCTIONAL`, the templates of
//! `FunctionalTest` in its environment (the default options), and
//! `TEMPLATES` and `FIXTURES`, the edge-case templates and the fixture
//! cases in the one `IntegrationTestCase` makes (`strict_variables`); each
//! is the compiled set or why it did not compile.
//!
//! Upstream: none

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fmt::Write as _;
use std::path::Path;
use std::rc::Rc;
use std::{env, fs};

use php2rs_compatibility_tools::value::base64;
use serde_json::Value as Json;
use twig::extension::Extension;
use twig::extension::sandbox::SandboxExtension;
use twig::sandbox::SecurityPolicy;
use twig::{Environment, EnvironmentOptions, compiler};

#[allow(dead_code, reason = "the build script uses the tag only")]
#[path = "src/extension.rs"]
mod extension;
#[path = "src/node.rs"]
mod node;
#[path = "src/token_parser.rs"]
mod token_parser;

/// `src/interpreted.rs` needs the run-time crates, and the build script
/// reads no template at run time.
mod interpreted {
    use twig::interpreter::{Expression, Interpreter};
    use twig::{Error, Node};

    pub fn node(_: &mut Interpreter<'_>, _: &Node) -> Result<Expression, Error> {
        Err(Error::logic("The build script compiles its templates."))
    }
}

fn decode(json: &Json) -> Vec<u8> {
    base64::decode(json.as_str().expect("base64").as_bytes())
}

fn byte_lit(bytes: &[u8]) -> String {
    let mut out = String::from("b\"");
    for &b in bytes {
        match b {
            b'"' => out.push_str("\\\""),
            b'\\' => out.push_str("\\\\"),
            0x20..=0x7e => out.push(char::from(b)),
            _ => {
                let _ = write!(out, "\\x{b:02x}");
            }
        }
    }
    out.push('"');
    out
}

/// `provideStringCoercedExpressions()`, compiled in a sandbox.
const SANDBOXED: [&str; 3] = [
    "{% cache obj %}{% endcache %}",
    "{% cache \"key\" tags(obj) %}{% endcache %}",
    "{% cache \"key\" tags([obj]) %}{% endcache %}",
];

/// The compiled `SANDBOXED` templates.
fn compile_sandboxed(modules: &mut String) -> String {
    let mut code = String::new();
    for (i, template) in SANDBOXED.iter().enumerate() {
        let policy = SecurityPolicy::new(&["cache"], &["raw"], &[], &[], &[], &[]);
        let mut extensions = extensions();
        extensions.push(Rc::new(SandboxExtension::new(Rc::new(policy), true, None)));
        let env = Environment::with_options(extensions, EnvironmentOptions::default()).unwrap();
        let templates = [(b"index".to_vec(), template.as_bytes().to_vec())];
        let module = compiler::compile_set(&env, &templates).unwrap();
        let _ = writeln!(
            modules,
            "#[allow(warnings, clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]
pub mod s{i} {{
{module}
}}"
        );
        let _ = writeln!(code, "    s{i}::TEMPLATES,");
    }
    code
}

fn extensions() -> Vec<Rc<dyn Extension>> {
    vec![Rc::new(extension::CacheExtension)]
}

/// A compiled module, or the error as "Class: message".
fn compile(env: &Environment, templates: &[(Vec<u8>, Vec<u8>)]) -> Result<String, Vec<u8>> {
    compiler::compile_set(env, templates).map_err(|e| {
        let mut text = e.class().as_bytes().to_vec();
        text.extend_from_slice(b": ");
        text.extend_from_slice(e.message());
        text
    })
}

/// Compiles the templates of each record into `modules` as `{prefix}{i}`;
/// the list of results.
fn compile_all(
    records: &Json,
    strict_variables: bool,
    prefix: &str,
    modules: &mut String,
) -> String {
    let mut code = String::new();
    for (i, record) in records.as_array().unwrap().iter().enumerate() {
        let templates: Vec<(Vec<u8>, Vec<u8>)> = record["templates"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| (decode(&t[0]), decode(&t[1])))
            .collect();
        let options = EnvironmentOptions {
            strict_variables,
            ..EnvironmentOptions::default()
        };
        let env = Environment::with_options(extensions(), options).unwrap();
        match compile(&env, &templates) {
            Ok(module) => {
                let _ = writeln!(
                    modules,
                    "#[allow(warnings, clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]
pub mod {prefix}{i} {{
{module}
}}"
                );
                let _ = writeln!(code, "    Ok({prefix}{i}::TEMPLATES),");
            }
            Err(e) => {
                let _ = writeln!(code, "    Err({}),", byte_lit(&e));
            }
        }
    }
    code
}

fn main() {
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/cache_extra.json");
    println!("cargo:rerun-if-changed={data}");
    for file in [
        "build.rs",
        "src/extension.rs",
        "src/node.rs",
        "src/token_parser.rs",
    ] {
        println!("cargo:rerun-if-changed={file}");
    }
    let records: Json = serde_json::from_str(&fs::read_to_string(data).unwrap()).unwrap();
    let mut modules = String::new();
    let mut code = String::new();
    for (name, key, strict, prefix, doc) in [
        (
            "FUNCTIONAL",
            "functional",
            false,
            "u",
            "FunctionalTest's templates",
        ),
        (
            "TEMPLATES",
            "templates",
            true,
            "t",
            "the edge-case templates",
        ),
        (
            "FIXTURES",
            "fixtures",
            true,
            "f",
            "the templates of each fixture case",
        ),
    ] {
        let _ = writeln!(
            code,
            "/// The compiled {doc}, or why they did not compile.
pub static {name}: &[Result<&[::twig::loader::CompiledEntry], &[u8]>] = &["
        );
        code.push_str(&compile_all(&records[key], strict, prefix, &mut modules));
        code.push_str("];\n\n");
    }
    let sandboxed = compile_sandboxed(&mut modules);
    let _ = writeln!(
        code,
        "/// The templates compiled in a sandbox.
pub static SANDBOXED: &[&[::twig::loader::CompiledEntry]] = &[
{sandboxed}];
"
    );
    code.push_str(&modules);
    let out = Path::new(&env::var("OUT_DIR").unwrap()).join("templates.rs");
    fs::write(out, code).unwrap();
}
