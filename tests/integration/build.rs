//! Compiles the templates of each case of `tests/data/integration.json`
//! (Twig's integration fixtures, recorded by
//! `oracle/recorders/twig_integration.php`) with `twig::compiler`, as a
//! Twig cache would hold them: one module per case, with its templates and
//! the deprecations the compiler triggered. A case that does not compile
//! keeps its error ("Class: message").
//!
//! It also compiles the template sets of `tests/data/sandbox_templates.json`
//! (the templates of tests/Sandbox/SandboxTest.php, run by
//! `tests/sandbox_test.rs`) into `sandbox_sets.rs`: a set marked `sandbox`
//! with the sandbox extension, as the environment of a `Sandbox` has it.
//! The sets of `tests/data/legacy_sandbox_templates.json` (the templates
//! of tests/Extension/SandboxTest.php, run by
//! `tests/legacy_sandbox_test.rs`) go into `legacy_sandbox_sets.rs`.
//!
//! Upstream: none

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fmt::Write as _;
use std::path::Path;
use std::rc::Rc;
use std::thread::Builder;
use std::{env, fs};

use php2rs_compatibility_tools::value::base64;
use serde_json::{Value as Json, json};
use twig::extension::Extension;
use twig::extension::debug::DebugExtension;
use twig::extension::profiler::ProfilerExtension;
use twig::extension::sandbox::SandboxExtension;
use twig::extension::sandbox_bridge::SandboxBridgeExtension;
use twig::extension::string_loader::StringLoaderExtension;
use twig::loader::{FilesystemLoader, Loader};
use twig::profiler::Profile;
use twig::sandbox::SecurityPolicy;
use twig::{Autoescape, Environment, EnvironmentOptions, LexerOptions, Source, compiler};

#[path = "src/extension.rs"]
mod extension;
#[path = "src/extension_api_extension.rs"]
mod extension_api_extension;
#[path = "src/findings_extension.rs"]
mod findings_extension;
#[path = "src/legacy_sandbox_extension.rs"]
mod legacy_sandbox_extension;
#[path = "src/sandbox_extension.rs"]
mod sandbox_extension;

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

/// The environment options of a case's `--CONFIG--`, or the name of an
/// option this port does not read.
///
/// # Panics
///
/// If the recorder wrote a boolean option (tag `b`) whose value is not a
/// boolean.
pub fn options(config: &serde_json::Map<String, Json>) -> Result<EnvironmentOptions, String> {
    let mut options = EnvironmentOptions::default();
    for (key, value) in config {
        let tag = value[0].as_str().unwrap_or_default();
        match (key.as_str(), tag) {
            ("strict_variables", "b") => options.strict_variables = value[1].as_bool().unwrap(),
            ("debug", "b") => options.debug = value[1].as_bool().unwrap(),
            ("autoescape", "b") if value[1] == Json::Bool(false) => {
                options.autoescape = Autoescape::Off;
            }
            ("autoescape", "s") => {
                let strategy = decode(&value[1]);
                options.autoescape = if strategy == b"name" {
                    Autoescape::Name
                } else {
                    Autoescape::Strategy(strategy)
                };
            }
            ("charset", "s") => options.charset = decode(&value[1]),
            ("optimizations", "i") => options.optimizations = value[1].as_i64().unwrap(),
            _ => return Err(format!("the \"{key}\" option")),
        }
    }
    Ok(options)
}

/// The stack of the build thread. The parser and the compiler recurse
/// once for each level of a node tree, and Windows gives the main thread
/// only 1 MB (8 MB on Linux), which some fixtures need more than.
const STACK_SIZE: usize = 64 * 1024 * 1024;

fn main() {
    Builder::new()
        .name("twig-integration-build".to_owned())
        .stack_size(STACK_SIZE)
        .spawn(build)
        .unwrap()
        .join()
        .unwrap();
}

fn build() {
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/integration.json");
    println!("cargo:rerun-if-changed={data}");
    println!("cargo:rerun-if-changed=src/extension.rs");
    println!("cargo:rerun-if-changed=build.rs");
    let records: Vec<Json> = serde_json::from_str(&fs::read_to_string(data).unwrap()).unwrap();
    let mut code = String::from(
        "/// A case's templates and the deprecations their compilation triggered, or why it did not compile and the deprecations triggered before.\npub type Compiled = Result<(&'static [::twig::loader::CompiledEntry], &'static [&'static [u8]]), (&'static [u8], &'static [&'static [u8]])>;\n",
    );
    let mut entries = Vec::new();
    for (i, record) in records.iter().enumerate() {
        if record.get("skipped").is_some() {
            entries.push("Err((b\"skipped\", &[]))".to_owned());
            continue;
        }
        let options = match options(record["config"].as_object().unwrap()) {
            Ok(o) => o,
            Err(e) => {
                entries.push(format!(
                    "Err(({}, &[]))",
                    byte_lit(format!("unsupported: {e}").as_bytes())
                ));
                continue;
            }
        };
        let env = match Environment::with_options(extension::extensions(), options) {
            Ok(env) => env,
            Err(e) => {
                entries.push(format!("Err(({}, &[]))", byte_lit(&error_text(&e))));
                continue;
            }
        };
        extension::register_enums(&env);
        extension::register_runtimes(&env);
        let templates: Vec<(Vec<u8>, Vec<u8>)> = record["templates"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| (decode(&t[0]), decode(&t[1])))
            .collect();
        let (result, deprecations) =
            symfony_deprecation_contracts::collect(|| compiler::compile_set(&env, &templates));
        let deprecations: Vec<String> = deprecations.iter().map(|d| byte_lit(&d.message)).collect();
        match result {
            Ok(module) => {
                let _ = writeln!(
                    code,
                    "#[allow(warnings, clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]\npub mod c{i} {{\n{module}\n}}"
                );
                entries.push(format!(
                    "Ok((c{i}::TEMPLATES, &[{}]))",
                    deprecations.join(", ")
                ));
            }
            Err(e) => entries.push(format!(
                "Err(({}, &[{}]))",
                byte_lit(&error_text(&e)),
                deprecations.join(", ")
            )),
        }
    }
    let _ = writeln!(
        code,
        "pub static COMPILED: &[Compiled] = &[\n    {}\n];",
        entries.join(",\n    ")
    );
    let out = Path::new(&env::var("OUT_DIR").unwrap()).join("cases.rs");
    fs::write(out, code).unwrap();
    function_lists();
    sandbox_sets();
    legacy_sandbox_sets();
    findings_sets();
    extension_api_sets();
    block_chain_sets();
    profiler_sets();
    filesystem_sets();
    string_template_sets();
}

/// The Rust functions of the test extensions, for the templates that are
/// read at run time (`src/engine.rs`), into `functions.rs`.
fn function_lists() {
    // the extension of a legacy set has callables for its variant
    let legacy = fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/data/legacy_sandbox_templates.json"
    ));
    let legacy: Vec<Json> = serde_json::from_str(&legacy.unwrap()).unwrap();
    let mut variants: Vec<&str> = legacy
        .iter()
        .filter_map(|set| set["variant"].as_str())
        .collect();
    variants.sort_unstable();
    variants.dedup();
    let mut environments = vec![
        extension::extensions(),
        set_extensions(&Json::Null, Kind::Sandbox),
        set_extensions(&Json::Null, Kind::LegacySandbox),
        set_extensions(&Json::Null, Kind::Findings),
        set_extensions(&Json::Null, Kind::ExtensionApi),
    ];
    environments.extend(
        variants
            .iter()
            .map(|variant| set_extensions(&json!({ "variant": variant }), Kind::LegacySandbox)),
    );
    let mut code = String::new();
    let mut lists = Vec::new();
    for (i, extensions) in environments.into_iter().enumerate() {
        let env = Environment::new(extensions).unwrap();
        let _ = writeln!(code, "mod f{i} {{\n{}}}", compiler::compile_functions(&env));
        lists.push(format!("f{i}::FUNCTIONS"));
    }
    let _ = writeln!(
        code,
        "/// The functions of each test extension.\npub static FUNCTION_LISTS: &[&[::twig::interpreter::functions::NamedFunction]] = &[{}];",
        lists.join(", ")
    );
    let out = Path::new(&env::var("OUT_DIR").unwrap()).join("functions.rs");
    fs::write(out, code).unwrap();
}

/// The template sets of `tests/data/sandbox_templates.json`.
fn sandbox_sets() {
    template_sets(
        "sandbox_templates",
        "sandbox_sets",
        "SANDBOX_SETS",
        Kind::Sandbox,
    );
}

/// The template sets of `tests/data/legacy_sandbox_templates.json`: the
/// templates of tests/Extension/SandboxTest.php, run by
/// `tests/legacy_sandbox_test.rs`.
fn legacy_sandbox_sets() {
    println!("cargo:rerun-if-changed=src/legacy_sandbox_extension.rs");
    template_sets(
        "legacy_sandbox_templates",
        "legacy_sandbox_sets",
        "LEGACY_SANDBOX_SETS",
        Kind::LegacySandbox,
    );
}

/// The template sets of `tests/data/findings_templates.json`: the
/// scenarios of the PLAN.md findings, run by `tests/findings_test.rs`.
fn findings_sets() {
    println!("cargo:rerun-if-changed=src/findings_extension.rs");
    template_sets(
        "findings_templates",
        "findings_sets",
        "FINDINGS_SETS",
        Kind::Findings,
    );
}

/// The template sets of `tests/data/extension_api_templates.json`: a
/// third-party extension's tags, nodes and lexer, run by
/// `tests/extension_api_test.rs`.
fn extension_api_sets() {
    println!("cargo:rerun-if-changed=src/extension_api_extension.rs");
    template_sets(
        "extension_api_templates",
        "extension_api_sets",
        "EXTENSION_API_SETS",
        Kind::ExtensionApi,
    );
}

/// The template sets of `tests/data/block_chain_templates.json`, run by
/// `tests/block_chain_test.rs` (tests/BlockChainTest.php).
fn block_chain_sets() {
    template_sets(
        "block_chain_templates",
        "block_chain_sets",
        "BLOCK_CHAIN_SETS",
        Kind::BlockChain,
    );
}

/// The scenarios of `tests/data/profiler.json`, run by
/// `tests/profiler_test.rs`.
fn profiler_sets() {
    template_sets("profiler", "profiler_sets", "PROFILER_SETS", Kind::Profiler);
}

/// The templates of the loaders of `tests/data/string_templates.json`, run
/// by `tests/string_template_test.rs`; the strings of its cases are read
/// at run time.
fn string_template_sets() {
    template_sets(
        "string_templates",
        "string_template_sets",
        "STRING_TEMPLATE_SETS",
        Kind::StringTemplates,
    );
}

/// The fixtures of the loader tests: twig/twig's `tests/` directory.
const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../data/twig/tests");

/// The templates of the tests that load templates with a
/// `FilesystemLoader`, compiled as a build step would compile an
/// application's: the loader lists them (`template_names()`) and gives
/// their sources. Each set: name, the paths of each namespace (relative
/// to [`FIXTURES`]), `strict_variables` and `debug`, and templates
/// given as strings (the files a test writes).
#[allow(clippy::type_complexity)]
const FILESYSTEM_SETS: &[(&str, &[(&str, &[&str])], bool, bool, &[(&str, &str)])] = &[
    // FilesystemTest::testLoadTemplateAndRenderBlockWithCache()
    (
        "themes",
        &[
            (
                "__main__",
                &[
                    "Loader/Fixtures/themes/theme2",
                    "Loader/Fixtures/themes/theme1",
                ],
            ),
            ("default_theme", &["Loader/Fixtures/themes/theme1"]),
        ],
        false,
        false,
        &[],
    ),
    // FilesystemTest::testArrayInheritance()
    (
        "inheritance",
        &[("__main__", &["Loader/Fixtures/inheritance"])],
        false,
        false,
        &[],
    ),
    // ErrorTest::testTwigExceptionGuessWith*AndFilesystemLoader()
    (
        "errors",
        &[("__main__", &["Fixtures/errors"])],
        true,
        true,
        &[],
    ),
    // ErrorTest::testTwigExceptionGuessWithFilesystemLoaderOutsideDebugMode()
    (
        "errors_without_debug",
        &[("__main__", &["Fixtures/errors"])],
        true,
        false,
        &[],
    ),
    // ErrorTest::testErrorFromFilesystemLoader()
    (
        "errors_extends",
        &[("__main__", &["Fixtures/errors/extends"])],
        false,
        true,
        &[],
    ),
    // EnvironmentTest::testLoadFollowsALoaderThatResolvesANameDifferently():
    // the two files the test writes
    ("loader_change_a", &[], false, false, &[("index.twig", "a")]),
    ("loader_change_b", &[], false, false, &[("index.twig", "b")]),
    // EnvironmentTest: the files that the tests of the template path write
    (
        "relocated",
        &[],
        true,
        false,
        &[
            (
                "relocated.twig",
                "{% embed \"relocated_layout.twig\" %}{% block content %}{{ foo }}{% endblock %}{% endembed %}",
            ),
            ("relocated_layout.twig", "{% block content %}{% endblock %}"),
        ],
    ),
    (
        "lazy_path",
        &[],
        true,
        false,
        &[
            ("lazy_path.twig", "{{ foo }}"),
            ("loader_swap.twig", "{{ foo }}"),
            ("failing_loader.twig", "{{ foo }}"),
        ],
    ),
    // environment_object_test.rs: the file the test writes
    (
        "environment_object",
        &[],
        true,
        true,
        &[(
            "index.twig",
            "{{ app }}: {{ name|upper }} {{ 1234.567|number_format }} {{ 86400|date }}",
        )],
    ),
];

/// Compiles [`FILESYSTEM_SETS`] into `filesystem_sets.rs`, as the static
/// `FILESYSTEM_SETS` (set name, compiled templates). A template that
/// does not compile gives its error when it is loaded, as in PHP.
fn filesystem_sets() {
    println!("cargo:rerun-if-changed={FIXTURES}");
    let mut code = String::from(
        "/// The compiled templates of each set, by name.
pub static FILESYSTEM_SETS: &[(&str, &[::twig::loader::CompiledEntry])] = &[
",
    );
    let mut modules = String::new();
    for (i, (name, namespaces, strict_variables, debug, strings)) in
        FILESYSTEM_SETS.iter().enumerate()
    {
        let options = EnvironmentOptions {
            strict_variables: *strict_variables,
            debug: *debug,
            ..EnvironmentOptions::default()
        };
        let env = Environment::with_options(Vec::new(), options).unwrap();
        let loader = FilesystemLoader::new(Vec::<String>::new(), None).unwrap();
        for (namespace, paths) in *namespaces {
            for path in *paths {
                loader
                    .add_path(&format!("{FIXTURES}/{path}"), namespace)
                    .unwrap();
            }
        }
        let mut sources: Vec<Source> = loader
            .template_names()
            .unwrap()
            .iter()
            .map(|n| loader.get_source_context(n).unwrap())
            .collect();
        sources.extend(strings.iter().map(|(n, c)| {
            // a file has a path, which only debug templates keep
            let path = if *debug {
                String::new()
            } else {
                format!("/{n}")
            };
            Source::with_path(*c, *n, path)
        }));
        let module = compiler::compile_sources(&env, &sources, &[], true).unwrap();
        let _ = writeln!(
            modules,
            "#[allow(warnings, clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]
pub mod s{i} {{
{module}
}}"
        );
        let _ = writeln!(code, "    ({name:?}, s{i}::TEMPLATES),");
    }
    code.push_str(
        "];
",
    );
    code.push_str(&modules);
    let out = Path::new(&env::var("OUT_DIR").unwrap()).join("filesystem_sets.rs");
    fs::write(out, code).unwrap();
}

/// The extensions a template set is compiled with.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// tests/Sandbox/SandboxTest.php.
    Sandbox,
    /// tests/Extension/SandboxTest.php.
    LegacySandbox,
    /// The PLAN.md finding scenarios.
    Findings,
    /// The third-party extension of `src/extension_api_extension.rs`.
    ExtensionApi,
    /// tests/BlockChainTest.php.
    BlockChain,
    /// The `ProfilerExtension` renderings of tests/data/profiler.json.
    Profiler,
    /// The templates that load a template of a string.
    StringTemplates,
}

/// Compiles the sets of `tests/data/<data>.json` into `<out>.rs`, as the
/// static `<name>`. A legacy set is compiled with the extensions of
/// tests/Extension/SandboxTest.php; it keeps its templates that do not
/// compile (as does a set with `keep_broken`), and compiles its
/// `strings` as `createTemplate()` would.
/// The extensions a set's templates compile with.
fn set_extensions(set: &Json, kind: Kind) -> Vec<Rc<dyn Extension>> {
    let mut extensions: Vec<Rc<dyn Extension>> = match kind {
        Kind::LegacySandbox => vec![
            Rc::new(legacy_sandbox_extension::LegacySandboxTestExtension {
                variant: set["variant"].as_str().unwrap_or_default().to_owned(),
            }),
            Rc::new(StringLoaderExtension),
        ],
        Kind::Sandbox => vec![Rc::new(sandbox_extension::SandboxTestExtension)],
        Kind::Findings => vec![Rc::new(findings_extension::FindingsExtension)],
        Kind::ExtensionApi => vec![Rc::new(
            extension_api_extension::ExtensionApiExtension::default(),
        )],
        Kind::BlockChain | Kind::StringTemplates => Vec::new(),
        Kind::Profiler => vec![Rc::new(ProfilerExtension::new(Rc::new(Profile::root())))],
    };
    if set["string_loader"].as_bool().unwrap_or(false) {
        extensions.push(Rc::new(StringLoaderExtension));
    }
    if set["debug_extension"].as_bool().unwrap_or(false) {
        extensions.push(Rc::new(DebugExtension::new(true)));
    }
    if set["profiler"].as_bool().unwrap_or(false) {
        extensions.push(Rc::new(ProfilerExtension::new(Rc::new(Profile::root()))));
    }
    if set["sandbox_bridge"].is_string() {
        extensions.push(Rc::new(SandboxBridgeExtension));
    }
    if set["sandbox"].as_bool().unwrap_or(!matches!(
        kind,
        Kind::Findings
            | Kind::ExtensionApi
            | Kind::BlockChain
            | Kind::Profiler
            | Kind::StringTemplates
    )) {
        extensions.push(Rc::new(SandboxExtension::new(
            Rc::new(SecurityPolicy::default()),
            false,
            None,
        )));
    }
    extensions
}

fn template_sets(data: &str, out: &str, name: &str, kind: Kind) {
    let data = format!("{}/tests/data/{data}.json", env!("CARGO_MANIFEST_DIR"));
    println!("cargo:rerun-if-changed={data}");
    println!("cargo:rerun-if-changed=src/sandbox_extension.rs");
    let sets: Vec<Json> = serde_json::from_str(&fs::read_to_string(data).unwrap()).unwrap();
    let mut code = format!(
        "/// A set's compiled templates, or why the set did not compile.\npub type Set = Result<&'static [::twig::loader::CompiledEntry], &'static [u8]>;\n\n/// The compiled template sets, by name.\npub static {name}: &[(&str, Set)] = &[\n",
    );
    let mut modules = String::new();
    let mut deprecation_code = format!(
        "/// The deprecations each set's compilation triggered, by set name.\n#[allow(dead_code, reason = \"not every test file reads them\")]\npub static {name}_DEPRECATIONS: &[(&str, &[&[u8]])] = &[\n",
    );
    for (i, set) in sets.iter().enumerate() {
        let name = set["name"].as_str().unwrap();
        let extensions = set_extensions(set, kind);
        let mut options = EnvironmentOptions::default();
        if set["autoescape"] == "name" {
            options.autoescape = Autoescape::Name;
        } else if set["autoescape"] == "template_name" {
            options.autoescape = Autoescape::Callback(|name| Some(name.to_vec()));
        } else if let Some(strategy) = set["autoescape"].as_str() {
            options.autoescape = Autoescape::Strategy(strategy.as_bytes().to_vec());
        } else {
            options.autoescape = Autoescape::Off;
        }
        options.strict_variables = set["strict_variables"].as_bool().unwrap_or(false);
        options.debug = set["debug"].as_bool().unwrap_or(false);
        if let Some(charset) = set["charset"].as_str() {
            options.charset = charset.as_bytes().to_vec();
        }
        let mut env = Environment::with_options(extensions, options).unwrap();
        if set["lexer"].as_bool().unwrap_or(false) {
            // `$twig->setLexer(new FrameLexer($twig))`
            let lexer = env
                .new_lexer(LexerOptions::default())
                .with_override(Rc::new(extension_api_extension::FrameLexer));
            env.set_lexer(lexer);
        }
        if set["undefined_callbacks"].as_bool().unwrap_or(false) {
            legacy_sandbox_extension::register_undefined_callbacks(&env);
        }
        let templates: Vec<(Vec<u8>, Vec<u8>)> = set["templates"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(n, t)| {
                (
                    n.as_bytes().to_vec(),
                    t.as_str().unwrap().as_bytes().to_vec(),
                )
            })
            .collect();
        let strings: Vec<(Option<Vec<u8>>, Vec<u8>)> =
            set["strings"].as_array().map_or_default(|strings| {
                strings
                    .iter()
                    .map(|pair| {
                        (
                            pair[0].as_str().map(|n| n.as_bytes().to_vec()),
                            pair[1].as_str().unwrap().as_bytes().to_vec(),
                        )
                    })
                    .collect()
            });
        let keep_failures =
            kind == Kind::LegacySandbox || set["keep_broken"].as_bool().unwrap_or(false);
        let (result, deprecations) = symfony_deprecation_contracts::collect(|| {
            compiler::compile_set_with(&env, &templates, &strings, keep_failures)
        });
        let deprecations: Vec<String> = deprecations.iter().map(|d| byte_lit(&d.message)).collect();
        let _ = writeln!(
            deprecation_code,
            "    ({name:?}, &[{}]),",
            deprecations.join(", ")
        );
        match result {
            Ok(module) => {
                let _ = writeln!(
                    modules,
                    "#[allow(warnings, clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]\npub mod s{i} {{\n{module}\n}}"
                );
                let _ = writeln!(code, "    ({name:?}, Ok(s{i}::TEMPLATES)),");
            }
            Err(e) => {
                let _ = writeln!(code, "    ({name:?}, Err({})),", byte_lit(&error_text(&e)));
            }
        }
    }
    code.push_str("];\n");
    deprecation_code.push_str("];\n");
    code.push_str(&deprecation_code);
    code.push_str(&modules);
    let out = Path::new(&env::var("OUT_DIR").unwrap()).join(format!("{out}.rs"));
    fs::write(out, code).unwrap();
}

/// `sprintf('%s: %s', $e::class, $e->getMessage())`.
fn error_text(e: &twig::Error) -> Vec<u8> {
    let mut text = e.class().as_bytes().to_vec();
    text.extend_from_slice(b": ");
    text.extend_from_slice(e.message());
    text
}
