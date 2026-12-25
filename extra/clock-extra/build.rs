//! Compiles the templates of `tests/clock_extension_test.rs` with
//! `twig::compiler`, as a Twig cache would hold them, into
//! `templates.rs` (`TEMPLATES`).
//!
//! Upstream: none

#![allow(clippy::unwrap_used)]

use std::path::Path;
use std::rc::Rc;
use std::{env, fs};

use twig::{Environment, EnvironmentOptions, compiler};

#[path = "src/callables.rs"]
mod callables;

const TEMPLATES: &[(&str, &str)] = &[
    ("now", r#"{{ now()|date("Y-m-d H:i:s") }}"#),
    ("today", r#"{{ today()|date("Y-m-d H:i:s") }}"#),
    ("today_iso", r#"{{ today()|date("c") }}"#),
    ("today_minutes", r#"{{ today()|date("Y-m-d H:i") }}"#),
    (
        "compare",
        r#"{{ due < today() ? "overdue" : (due < now() ? "due today" : "open") }}"#,
    ),
    ("static", r#"{{ "static" }}"#),
];

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/callables.rs");
    let env = Environment::with_options(
        vec![Rc::new(callables::attribute_extension())],
        EnvironmentOptions::default(),
    )
    .unwrap();
    let templates: Vec<(Vec<u8>, Vec<u8>)> = TEMPLATES
        .iter()
        .map(|(name, code)| (name.as_bytes().to_vec(), code.as_bytes().to_vec()))
        .collect();
    let out = Path::new(&env::var("OUT_DIR").unwrap()).join("templates.rs");
    fs::write(out, compiler::compile_set(&env, &templates).unwrap()).unwrap();
}
