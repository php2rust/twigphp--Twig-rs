//! Compiles the templates of `IntegrationTest`'s kernel
//! (`tests/fixture/views`, upstream's `Tests/Fixture/views`) with
//! `twig::compiler`, as an application compiles the templates its
//! container loads, into `kernel_templates.rs`. The environment has the
//! kernel's options (`debug` and `strict_variables` true, `autoescape`
//! `'name'`) and
//! markdown-extra's filters.
//!
//! Upstream: none

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "build script: a panic is a build failure"
)]

use std::path::Path;
use std::rc::Rc;
use std::{env, fs};

use twig::environment::Autoescape;
use twig::extension::Extension;
use twig::{Environment, EnvironmentOptions, TwigCallable, compiler};

#[path = "../markdown-extra/src/callables.rs"]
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

/// The kernel's `twig` environment, as the compiler sees it.
fn environment() -> Environment {
    let options = EnvironmentOptions {
        debug: true,
        strict_variables: true,
        autoescape: Autoescape::Name,
        ..EnvironmentOptions::default()
    };
    let extensions: Vec<Rc<dyn Extension>> = vec![Rc::new(MarkdownExtension)];
    Environment::with_options(extensions, options).unwrap()
}

fn main() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixture/views");
    println!("cargo:rerun-if-changed={}", dir.display());
    println!("cargo:rerun-if-changed=../markdown-extra/src/callables.rs");
    println!("cargo:rerun-if-changed=build.rs");
    let mut entries: Vec<_> = fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    entries.sort();
    let sources: Vec<(Vec<u8>, Vec<u8>)> = entries
        .iter()
        .map(|path| {
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            (name.into_bytes(), fs::read(path).unwrap())
        })
        .collect();
    let module = compiler::compile_set(&environment(), &sources).unwrap_or_else(|e| panic!("{e}"));
    let out = Path::new(&env::var("OUT_DIR").unwrap()).join("kernel_templates.rs");
    fs::write(out, module).unwrap();
}
