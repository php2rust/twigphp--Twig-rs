//! Compiles the test templates with `twig::compiler`, as a Twig cache
//! would hold them, into `templates.rs`, from the recorded vectors
//! (`tests/data/intl_extra.json`, recorded by
//! `oracle/recorders/twig_intl_extra.php`), in the environment
//! `IntegrationTestCase` makes (`strict_variables`): `FIXTURES`, the
//! templates of each case of the intl-extra fixtures, `TEMPLATES`, the
//! edge-case templates, and `PROTOTYPES`, the steps of the prototype
//! cases; each is the compiled set or why it did not compile.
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
use twig::{Environment, EnvironmentOptions, TwigCallable, compiler};

#[path = "src/callables.rs"]
mod callables;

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

/// `IntlExtension` as the compiler sees it: its callables.
struct IntlExtension;

impl Extension for IntlExtension {
    fn name(&self) -> &'static str {
        "Twig\\Extra\\Intl\\IntlExtension"
    }

    fn filters(&self) -> Vec<TwigCallable> {
        callables::filters()
    }

    fn functions(&self) -> Vec<TwigCallable> {
        callables::functions()
    }
}

fn extensions() -> Vec<Rc<dyn Extension>> {
    vec![Rc::new(IntlExtension)]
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

/// Compiles each set into `modules` as `{prefix}{i}`; the list of results.
fn compile_all(sets: &[Vec<(Vec<u8>, Vec<u8>)>], prefix: &str, modules: &mut String) -> String {
    let mut code = String::new();
    for (i, templates) in sets.iter().enumerate() {
        let options = EnvironmentOptions {
            strict_variables: true,
            ..EnvironmentOptions::default()
        };
        let env = Environment::with_options(extensions(), options).unwrap();
        match compile(&env, templates) {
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
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/intl_extra.json");
    println!("cargo:rerun-if-changed={data}");
    println!("cargo:rerun-if-changed=src/callables.rs");
    println!("cargo:rerun-if-changed=build.rs");
    let records: Json = serde_json::from_str(&fs::read_to_string(data).unwrap()).unwrap();
    let fixtures: Vec<Vec<(Vec<u8>, Vec<u8>)>> = records["fixtures"]
        .as_array()
        .unwrap()
        .iter()
        .map(|record| {
            record["templates"]
                .as_array()
                .unwrap()
                .iter()
                .map(|t| (decode(&t[0]), decode(&t[1])))
                .collect()
        })
        .collect();
    let templates: Vec<Vec<(Vec<u8>, Vec<u8>)>> = records["templates"]
        .as_array()
        .unwrap()
        .iter()
        .map(|record| vec![(b"index.twig".to_vec(), decode(&record["template"]))])
        .collect();
    // Each step of each prototype case, in order.
    let prototypes: Vec<Vec<(Vec<u8>, Vec<u8>)>> = records["prototypes"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|record| record["steps"].as_array().unwrap())
        .map(|step| vec![(b"index.twig".to_vec(), decode(&step["template"]))])
        .collect();
    let mut modules = String::new();
    let mut code = String::from(
        "/// The compiled templates of each fixture case, or why they did not compile.
pub static FIXTURES: &[Result<&[::twig::loader::CompiledEntry], &[u8]>] = &[
",
    );
    code.push_str(&compile_all(&fixtures, "f", &mut modules));
    code.push_str(
        "];

/// The compiled edge-case templates, or why they did not compile.
pub static TEMPLATES: &[Result<&[::twig::loader::CompiledEntry], &[u8]>] = &[
",
    );
    code.push_str(&compile_all(&templates, "t", &mut modules));
    code.push_str(
        "];

/// The compiled templates of each step of the prototype cases, in order.
pub static PROTOTYPES: &[Result<&[::twig::loader::CompiledEntry], &[u8]>] = &[
",
    );
    code.push_str(&compile_all(&prototypes, "p", &mut modules));
    code.push_str(
        "];
",
    );
    code.push_str(&modules);
    let out = Path::new(&env::var("OUT_DIR").unwrap()).join("templates.rs");
    fs::write(out, code).unwrap();
}
