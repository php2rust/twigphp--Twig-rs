//! Compiles the test templates with `twig::compiler`, as a Twig cache
//! would hold them, into `templates.rs`:
//!
//! - `FIXTURES`: the templates of each case of the markdown-extra fixtures
//!   (`tests/data/markdown_extra.json`, recorded by
//!   `oracle/recorders/twig_markdown_extra.php`), in the environment
//!   `IntegrationTestCase` makes (`strict_variables`), or why they did not
//!   compile;
//! - `FUNCTIONAL`: the templates of Tests/FunctionalTest.php, by set name.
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

/// The extension, as the compiler sees it.
struct MarkdownExtension;

impl Extension for MarkdownExtension {
    fn name(&self) -> &'static str {
        "Twig\\Extra\\Markdown\\MarkdownExtension"
    }

    fn filters(&self) -> Vec<TwigCallable> {
        callables::filters()
    }
}

/// The template sets of `FunctionalTest`: name, templates.
const FUNCTIONAL: &[(&str, &[(&str, &str)])] = &[
    // getMarkdownTests(), with the "html" template of testMarkdown()
    (
        "markdown_0",
        &[
            (
                "index",
                "{% apply markdown_to_html %}\n# Hello\n\nGreat!\n{% endapply %}",
            ),
            ("html", "# Hello\n\nGreat!"),
        ],
    ),
    (
        "markdown_1",
        &[
            (
                "index",
                "{% apply markdown_to_html %}\n    # Hello\n\n    Great!\n{% endapply %}",
            ),
            ("html", "# Hello\n\nGreat!"),
        ],
    ),
    (
        "markdown_2",
        &[
            ("index", "{{ include('html')|markdown_to_html }}"),
            ("html", "# Hello\n\nGreat!"),
        ],
    ),
    (
        "markdown_3",
        &[
            (
                "index",
                "{% apply markdown_to_html %}\n\nParagraph 1\n\nParagraph 2\n{% endapply %}",
            ),
            ("html", "# Hello\n\nGreat!"),
        ],
    ),
    // testMarkdownToHtmlIsNotSafeInJsContext()
    (
        "js_context",
        &[(
            "index",
            "{% autoescape 'js' %}{{ '# Hello'|markdown_to_html }}{% endautoescape %}",
        )],
    ),
];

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

fn extensions() -> Vec<Rc<dyn Extension>> {
    vec![Rc::new(MarkdownExtension)]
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

fn main() {
    let data = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/data/markdown_extra.json"
    );
    println!("cargo:rerun-if-changed={data}");
    println!("cargo:rerun-if-changed=src/callables.rs");
    println!("cargo:rerun-if-changed=build.rs");
    let records: Json = serde_json::from_str(&fs::read_to_string(data).unwrap()).unwrap();
    let mut modules = String::new();
    let mut code = String::from(
        "/// The compiled templates of each fixture case, or why they did not compile.\npub static FIXTURES: &[Result<&[::twig::loader::CompiledEntry], &[u8]>] = &[\n",
    );
    for (i, record) in records["fixtures"].as_array().unwrap().iter().enumerate() {
        let options = EnvironmentOptions {
            strict_variables: true,
            ..EnvironmentOptions::default()
        };
        let env = Environment::with_options(extensions(), options).unwrap();
        let templates: Vec<(Vec<u8>, Vec<u8>)> = record["templates"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| (decode(&t[0]), decode(&t[1])))
            .collect();
        match compile(&env, &templates) {
            Ok(module) => {
                let _ = writeln!(
                    modules,
                    "#[allow(warnings, clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]\npub mod f{i} {{\n{module}\n}}"
                );
                let _ = writeln!(code, "    Ok(f{i}::TEMPLATES),");
            }
            Err(e) => {
                let _ = writeln!(code, "    Err({}),", byte_lit(&e));
            }
        }
    }
    code.push_str("];\n\n/// The compiled FunctionalTest templates, by set name.\npub static FUNCTIONAL: &[(&str, &[::twig::loader::CompiledEntry])] = &[\n");
    for (i, (name, templates)) in FUNCTIONAL.iter().enumerate() {
        let env = Environment::with_options(extensions(), EnvironmentOptions::default()).unwrap();
        let templates: Vec<(Vec<u8>, Vec<u8>)> = templates
            .iter()
            .map(|(n, t)| (n.as_bytes().to_vec(), t.as_bytes().to_vec()))
            .collect();
        let module = compile(&env, &templates).unwrap();
        let _ = writeln!(
            modules,
            "#[allow(warnings, clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]\npub mod s{i} {{\n{module}\n}}"
        );
        let _ = writeln!(code, "    ({name:?}, s{i}::TEMPLATES),");
    }
    code.push_str("];\n");
    code.push_str(&modules);
    let out = Path::new(&env::var("OUT_DIR").unwrap()).join("templates.rs");
    fs::write(out, code).unwrap();
}
