//! EnvironmentTest.php at twig/twig 8e37d923b298a6a82023b741ec49db46bf443689:
//! the methods that need compiled templates (the `environment_*` sets of
//! `tests/data/findings_templates.json`, which real Twig renders into
//! `tests/data/findings.json`). PHPUnit's mock loader, which gives an
//! empty source for any name, is the `index` template of the set. Names
//! and assertions are PHPUnit's.
//!
//! Upstream: twig/twig tests/EnvironmentTest.php

use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;
use std::{env, fs, process};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_deprecation_contracts::collect;
use twig::environment::{
    EXTRA_VERSION, MAJOR_VERSION, MINOR_VERSION, RELEASE_VERSION, VERSION, VERSION_ID,
};
use twig::expression_parser::{Associativity, ExpressionParser, ExpressionParserType};
use twig::extension::Extension;
use twig::extension::attribute::{AttributeExtension, ClassMetadata};
use twig::loader::{CompiledArrayLoader, CompiledLoader, FilesystemLoader, Loader, TemplateLoader};
use twig::node_visitor::NodeVisitor;
use twig::runtime_loader::{FactoryRuntimeLoader, Runtime};
use twig::template::CompiledTemplate;
use twig::token_parser::TokenParser;
use twig::{
    Autoescape, Environment, EnvironmentOptions, Error, ErrorKind, Node, NodeClass, Parser, Source,
    Token, TokenType, TwigCallable,
};

use crate::filesystem_loader_test as filesystem;
use crate::findings_test::{environment, environment_with, recorded, sets};

fn twig(extensions: Vec<Rc<dyn Extension>>) -> Environment {
    environment_with(&set("environment_globals"), extensions)
}

fn set(name: &str) -> serde_json::Value {
    sets()
        .into_iter()
        .find(|s| s["name"] == name)
        .unwrap_or_else(|| panic!("the {name} set"))
}

fn new_twig() -> Environment {
    twig(Vec::new())
}

fn global(twig: &Environment, name: &str) -> Option<Value> {
    twig.globals()
        .get(&Key::from_bytes(name.as_bytes()))
        .cloned()
}

/// `addGlobal('bar', 'bar')` fails with a `LogicException`, and `bar` is
/// not a global.
fn assert_cannot_add_bar(twig: &Environment) {
    let error = twig
        .add_global("bar", Value::from("bar"))
        .expect_err("a LogicException");
    assert_eq!(error.kind(), ErrorKind::Logic);
    assert_eq!(global(twig, "bar"), None);
}

#[test]
fn testGlobals() {
    // globals can be added after calling getGlobals
    let twig = new_twig();
    twig.add_global("foo", Value::from("foo")).unwrap();
    twig.globals();
    twig.add_global("foo", Value::from("bar")).unwrap();
    assert_eq!(global(&twig, "foo"), Some(Value::from("bar")));

    // globals can be modified after a template has been loaded
    let twig = new_twig();
    twig.add_global("foo", Value::from("foo")).unwrap();
    twig.globals();
    twig.load(b"index").unwrap();
    twig.add_global("foo", Value::from("bar")).unwrap();
    assert_eq!(global(&twig, "foo"), Some(Value::from("bar")));

    // globals can be modified after extensions init
    let twig = new_twig();
    twig.add_global("foo", Value::from("foo")).unwrap();
    twig.globals();
    twig.function_names();
    twig.add_global("foo", Value::from("bar")).unwrap();
    assert_eq!(global(&twig, "foo"), Some(Value::from("bar")));

    // globals can be modified after extensions and a template has been loaded
    let twig = new_twig();
    twig.add_global("foo", Value::from("foo")).unwrap();
    twig.globals();
    twig.function_names();
    twig.load(b"index").unwrap();
    twig.add_global("foo", Value::from("bar")).unwrap();
    assert_eq!(global(&twig, "foo"), Some(Value::from("bar")));

    let twig = new_twig();
    twig.globals();
    twig.add_global("foo", Value::from("bar")).unwrap();
    let template = twig.load(b"index").unwrap();
    assert_eq!(template.render(&twig, PhpArray::new()).unwrap(), b"bar");

    // globals cannot be added after a template has been loaded
    let twig = new_twig();
    twig.add_global("foo", Value::from("foo")).unwrap();
    twig.globals();
    twig.load(b"index").unwrap();
    assert_cannot_add_bar(&twig);

    // globals cannot be added after extensions init
    let twig = new_twig();
    twig.add_global("foo", Value::from("foo")).unwrap();
    twig.globals();
    twig.function_names();
    assert_cannot_add_bar(&twig);

    // globals cannot be added after extensions and a template has been loaded
    let twig = new_twig();
    twig.add_global("foo", Value::from("foo")).unwrap();
    twig.globals();
    twig.function_names();
    twig.load(b"index").unwrap();
    assert_cannot_add_bar(&twig);

    // test adding globals after a template has been loaded without call to getGlobals
    let twig = new_twig();
    twig.load(b"index").unwrap();
    assert_cannot_add_bar(&twig);
}

/// An extension whose `getGlobals()` gives a new `global_ext` at each
/// call (upstream: `bin2hex(random_bytes(16))`).
struct ChangingGlobals {
    calls: Cell<i64>,
}

impl Extension for ChangingGlobals {
    fn name(&self) -> &'static str {
        "ChangingGlobals"
    }

    fn globals(&self) -> PhpArray {
        self.calls.set(self.calls.get() + 1);
        let mut globals = PhpArray::new();
        globals.insert("global_ext", Value::Int(self.calls.get()));
        globals
    }
}

#[test]
fn testResettingGlobals() {
    let twig = twig(vec![Rc::new(ChangingGlobals {
        calls: Cell::new(0),
    })]);

    // Force extensions initialization
    twig.load(b"index").unwrap();

    // Simulate request
    let g1 = global(&twig, "global_ext");
    // Simulate another call from request 1 (the globals are cached)
    let g2 = global(&twig, "global_ext");
    assert_eq!(g1, g2);

    // Simulate request 2
    twig.reset_globals();
    let g3 = global(&twig, "global_ext");
    assert_ne!(g3, g2);
}

#[test]
fn testVersionConstants() {
    let exploded: Vec<&str> = VERSION.split('-').collect();
    assert_eq!(EXTRA_VERSION, exploded.get(1).copied().unwrap_or(""));

    let exploded: Vec<&str> = exploded[0].split('.').collect();
    assert_eq!(MAJOR_VERSION.to_string(), exploded[0]);
    assert_eq!(MINOR_VERSION.to_string(), exploded[1]);
    assert_eq!(RELEASE_VERSION.to_string(), exploded[2]);

    assert_eq!(
        VERSION_ID,
        MAJOR_VERSION * 10000 + MINOR_VERSION * 100 + RELEASE_VERSION
    );
}

/// The `environment_autoescape` set: `autoescape` is a callback that gives
/// the template name (`escapingStrategyCallback`).
#[test]
fn testAutoescapeOption() {
    let twig = environment(&set("environment_autoescape"));
    let mut context = PhpArray::new();
    context.insert("foo", Value::from("foo<br/ >"));
    assert_eq!(
        String::from_utf8(twig.render(b"html", context).unwrap()).unwrap(),
        "foo&lt;br/ &gt; foo&lt;br/ &gt;"
    );
    let mut context = PhpArray::new();
    context.insert("bar", Value::from("foo<br/ >"));
    assert_eq!(
        String::from_utf8(twig.render(b"js", context).unwrap()).unwrap(),
        r"foo\u003Cbr\/\u0020\u003E foo\u003Cbr\/\u0020\u003E"
    );
}

#[test]
fn testRejectsTemplateWrapperFromAnotherEnvironment() {
    let foreign = twig(Vec::new());
    let twig = new_twig();

    let error = twig
        .load_wrapper(&foreign.load(b"index").unwrap())
        .expect_err("a RuntimeError");
    assert_eq!(error.kind(), ErrorKind::Runtime);
    assert!(
        String::from_utf8_lossy(error.message())
            .contains(r#"can only be used with the "Twig\Environment" that created it"#),
        "{error}"
    );
}

/// `EnvironmentTest_TokenParser`: `{% test %}` (upstream gives a legacy
/// echoing node, which Rust nodes cannot be; T037).
struct EnvironmentTestTokenParser;

impl TokenParser for EnvironmentTestTokenParser {
    fn parse(&self, parser: &mut Parser<'_>, _token: &Token) -> Result<Node, Error> {
        parser.stream_mut().expect(TokenType::BlockEnd)?;
        Ok(Node::empty(1))
    }

    fn tag(&self) -> &'static str {
        "test"
    }
}

/// `EnvironmentTest_NodeVisitor`: leaves nodes as they are, and records
/// that it ran, which stands for upstream's `instanceof` check.
struct EnvironmentTestNodeVisitor(Rc<Cell<bool>>);

impl NodeVisitor for EnvironmentTestNodeVisitor {
    fn enter_node(&mut self, node: Node, _env: &Environment) -> Result<Node, Error> {
        self.0.set(true);
        Ok(node)
    }

    fn leave_node(&mut self, node: Node, _env: &Environment) -> Result<Option<Node>, Error> {
        Ok(Some(node))
    }

    fn priority(&self) -> i64 {
        0
    }
}

/// `EnvironmentTest_Extension`. Upstream's operators have no node class
/// (`''`); a Rust operator needs one, so they build negation and addition.
#[derive(Default)]
struct EnvironmentTestExtension {
    visited: Rc<Cell<bool>>,
}

impl Extension for EnvironmentTestExtension {
    fn name(&self) -> &'static str {
        "Twig\\Tests\\EnvironmentTest_Extension"
    }

    fn token_parsers(&self) -> Vec<Rc<dyn TokenParser>> {
        vec![Rc::new(EnvironmentTestTokenParser)]
    }

    fn node_visitors(&self) -> Vec<Box<dyn NodeVisitor>> {
        vec![Box::new(EnvironmentTestNodeVisitor(Rc::clone(
            &self.visited,
        )))]
    }

    fn filters(&self) -> Vec<TwigCallable> {
        vec![TwigCallable::filter("foo_filter", None)]
    }

    fn tests(&self) -> Vec<TwigCallable> {
        vec![TwigCallable::test("foo_test", None)]
    }

    fn functions(&self) -> Vec<TwigCallable> {
        vec![TwigCallable::function("foo_function", None)]
    }

    fn expression_parsers(&self) -> Vec<ExpressionParser> {
        vec![
            ExpressionParser::unary(NodeClass::NegUnary, "foo_unary", 0),
            ExpressionParser::binary(NodeClass::AddBinary, "foo_binary", 0, Associativity::Left),
        ]
    }

    fn globals(&self) -> PhpArray {
        let mut globals = PhpArray::new();
        globals.insert("foo_global", Value::from("foo_global"));
        globals
    }
}

/// `assertSame($ext, getExtension(...))`: the same extension object.
#[test]
fn testHasGetExtensionByClassName() {
    let ext: Rc<dyn Extension> = Rc::new(EnvironmentTestExtension::default());
    let twig = Environment::new(vec![Rc::clone(&ext)]).unwrap();
    for _ in 0..2 {
        let found = twig
            .extension("Twig\\Tests\\EnvironmentTest_Extension")
            .unwrap();
        assert!(Rc::ptr_eq(&ext, &found));
    }
}

#[test]
fn testAddExtension() {
    let ext = EnvironmentTestExtension::default();
    let visited = Rc::clone(&ext.visited);
    let twig = Environment::new(vec![Rc::new(ext)]).unwrap();

    assert!(twig.token_parser_tags().contains(&b"test".to_vec()));
    assert!(twig.filter_names().contains(&b"foo_filter".to_vec()));
    assert!(twig.function_names().contains(&b"foo_function".to_vec()));
    assert!(twig.test_names().contains(&b"foo_test".to_vec()));
    assert!(
        twig.expression_parsers()
            .by_name(ExpressionParserType::Prefix, b"foo_unary")
            .is_some()
    );
    assert!(
        twig.expression_parsers()
            .by_name(ExpressionParserType::Infix, b"foo_binary")
            .is_some()
    );
    assert!(twig.globals().contains_key(&Key::from_bytes(b"foo_global")));
    for mut visitor in twig.extension_set().node_visitors() {
        visitor.enter_node(Node::empty(1), &twig).unwrap();
    }
    assert!(visited.get());
}

#[test]
fn testOverrideExtension() {
    let Err(error) = Environment::new(vec![
        Rc::new(EnvironmentTestExtension::default()),
        Rc::new(EnvironmentTestExtension::default()),
    ]) else {
        panic!("a LogicException");
    };
    assert_eq!(error.kind(), ErrorKind::Logic);
    assert_eq!(
        String::from_utf8_lossy(error.message()),
        r#"Unable to register extension "Twig\Tests\EnvironmentTest_Extension" as it is already registered."#
    );
}

#[test]
fn testUndefinedFunctionCallback() {
    let twig = Environment::default();
    twig.register_undefined_function_callback(|name| {
        Ok((name == b"dynamic").then(|| TwigCallable::function("dynamic", None)))
    });

    assert!(twig.function(b"does_not_exist").unwrap().is_none());
    let function = twig.function(b"dynamic").unwrap().expect("a TwigFunction");
    assert_eq!(function.name(), b"dynamic");
}

#[test]
fn testUndefinedFilterCallback() {
    let twig = Environment::default();
    twig.register_undefined_filter_callback(|name| {
        Ok((name == b"dynamic").then(|| TwigCallable::filter("dynamic", None)))
    });

    assert!(twig.filter(b"does_not_exist").unwrap().is_none());
    let filter = twig.filter(b"dynamic").unwrap().expect("a TwigFilter");
    assert_eq!(filter.name(), b"dynamic");
}

#[test]
fn testUndefinedTestCallback() {
    let twig = Environment::default();
    twig.register_undefined_test_callback(|name| {
        Ok((name == b"dynamic").then(|| TwigCallable::test("dynamic", None)))
    });

    assert!(twig.test(b"does_not_exist").unwrap().is_none());
    let test = twig.test(b"dynamic").unwrap().expect("a TwigTest");
    assert_eq!(test.name(), b"dynamic");
}

/// `DynamicTokenParser`: the mock's tag.
struct DynamicTokenParser;

impl TokenParser for DynamicTokenParser {
    fn parse(&self, _parser: &mut Parser<'_>, _token: &Token) -> Result<Node, Error> {
        Ok(Node::empty(1))
    }

    fn tag(&self) -> &'static str {
        "dynamic"
    }
}

#[test]
fn testUndefinedTokenParserCallback() {
    let twig = Environment::default();
    twig.register_undefined_token_parser_callback(|name| {
        Ok((name == b"dynamic").then(|| Rc::new(DynamicTokenParser) as Rc<dyn TokenParser>))
    });

    assert!(twig.token_parser(b"does_not_exist").unwrap().is_none());
    let parser = twig
        .token_parser(b"dynamic")
        .unwrap()
        .expect("a TokenParserInterface");
    assert_eq!(parser.tag(), "dynamic");
}

/// `assertSame()` of the wrappers: equal wrappers of the same loaded
/// template.
#[test]
fn testLoadReusesTheWrapperOfAnAlreadyLoadedTemplate() {
    let twig = new_twig();
    let (a, b) = (twig.load(b"index").unwrap(), twig.load(b"index").unwrap());
    assert_eq!(a, b);
    assert!(Rc::ptr_eq(
        &a.unwrap_template(&twig).unwrap(),
        &b.unwrap_template(&twig).unwrap()
    ));
}

/// The `environment_runtime_loader` set (recorded from PHP): the
/// `from_runtime_*` functions run on `EnvironmentTest_Runtime`, which a
/// factory runtime loader gives (upstream: a mock loader).
#[test]
fn testAddRuntimeLoader() {
    let twig = environment(&set("environment_runtime_loader"));

    for (name, expected) in [
        ("func_array", "foo"),
        ("func_array_default", "bar"),
        ("func_array_named_args", "foo"),
        ("func_string", "foo"),
        ("func_string_default", "bar"),
        ("func_string_named_args", "foo"),
    ] {
        assert_eq!(
            String::from_utf8(twig.render(name.as_bytes(), PhpArray::new()).unwrap()).unwrap(),
            expected,
            "{name}"
        );
    }
}

/// T055: `setCharset()` upper-cases the name, gives `UTF8` as `UTF-8` and
/// keeps an empty charset, both from the constructor's `charset` option
/// and from a later call (recorded from PHP).
#[test]
fn charset_is_normalized_as_in_php() {
    for case in recorded()["charsets"]
        .as_array()
        .expect("the charset cases")
    {
        let given = case[0].as_str().unwrap().as_bytes();
        let twig = Environment::with_options(
            Vec::new(),
            EnvironmentOptions {
                charset: given.to_vec(),
                ..EnvironmentOptions::default()
            },
        )
        .unwrap();
        assert_eq!(&*twig.charset(), case[1].as_str().unwrap().as_bytes());

        let twig = Environment::new(Vec::new()).unwrap();
        twig.set_charset(given);
        assert_eq!(&*twig.charset(), case[2].as_str().unwrap().as_bytes());
    }
}

/// `FilesystemHelper::removeDir($dir)` in the test's `finally`.
struct RemoveDir(PathBuf);

impl RemoveDir {
    /// A new empty directory for one test of this process.
    fn new(name: &str) -> Self {
        let dir = env::temp_dir().join(format!("twig-{name}-test-{}", process::id()));
        if dir.is_dir() {
            fs::remove_dir_all(&dir).unwrap();
        }
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    /// `realpath($dir.'/'.$file)`.
    fn realpath(&self, file: &str) -> Vec<u8> {
        let path = dunce::canonicalize(self.0.join(file)).unwrap();
        path.into_os_string().into_string().unwrap().into_bytes()
    }
}

impl Drop for RemoveDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The files the test writes are compiled by the build script (the
/// `loader_change_*` sets, see `filesystem_loader_test.rs`); the test
/// writes them and loads them through a `FilesystemLoader`. The
/// directory name has the process id, so parallel runs do not share it.
#[test]
fn testLoadFollowsALoaderThatResolvesANameDifferently() {
    let dir = env::temp_dir().join(format!("twig-loader-change-test-{}", process::id()));
    if dir.is_dir() {
        fs::remove_dir_all(&dir).unwrap();
    }
    fs::create_dir_all(dir.join("a")).unwrap();
    fs::create_dir_all(dir.join("b")).unwrap();
    fs::write(dir.join("a/index.twig"), "a").unwrap();
    fs::write(dir.join("b/index.twig"), "b").unwrap();
    let dir = RemoveDir(dir);
    let dir_str = dir.0.to_str().unwrap();

    let loader = Rc::new(FilesystemLoader::new([format!("{dir_str}/a")], None).unwrap());
    let twig = filesystem::environment(
        Rc::clone(&loader) as Rc<dyn Loader>,
        &["loader_change_a", "loader_change_b"],
        EnvironmentOptions::default(),
    );
    let render = || {
        let template = twig.load(b"index.twig").unwrap();
        template.render(&twig, PhpArray::new()).unwrap()
    };

    assert_eq!(b"a", render().as_slice());

    // the loader now resolves the same name to another file
    loader
        .prepend_path(&format!("{dir_str}/b"), "__main__")
        .unwrap();

    assert_eq!(b"b", render().as_slice());
}

/// An extension with these globals, as upstream's anonymous class.
struct IntegerGlobals;

impl Extension for IntegerGlobals {
    fn name(&self) -> &'static str {
        "Twig\\Extension\\AbstractExtension@anonymous"
    }

    fn globals(&self) -> PhpArray {
        let mut globals = PhpArray::new();
        globals.insert(Key::Int(-42), Value::from("reindexed"));
        globals
    }
}

/// Renders `name`; the output and the deprecations.
fn render_with_deprecations(twig: &Environment, name: &str) -> (String, Vec<String>) {
    let (output, deprecations) = collect(|| twig.render(name.as_bytes(), PhpArray::new()));
    (
        String::from_utf8(output.unwrap()).unwrap(),
        deprecations
            .iter()
            .map(|d| String::from_utf8_lossy(&d.message).into_owned())
            .collect(),
    )
}

#[test]
fn testReindexingIntegerKeysInEnvironmentGlobalsIsDeprecated() {
    let twig = environment(&set("environment_integer_globals"));

    let ((), deprecations) = collect(|| {
        twig.add_global("42", Value::from("reindexed")).unwrap();
        twig.add_global("042", Value::from("unchanged")).unwrap();
    });
    let (output, later) = render_with_deprecations(&twig, "globals");

    assert_eq!(output, "reindexed unchanged");
    let expected = r#"Since twig/twig 3.32: Using the integer name "42" for a global is deprecated as Twig might reindex it; Twig 4.0 will preserve it. Use a non-integer name instead."#;
    assert!(
        deprecations
            .iter()
            .map(|d| String::from_utf8_lossy(&d.message).into_owned())
            .chain(later)
            .any(|m| m == expected)
    );
}

#[test]
fn testReindexingIntegerKeysInExtensionGlobalsIsDeprecated() {
    let twig = environment_with(
        &set("environment_integer_globals"),
        vec![Rc::new(IntegerGlobals)],
    );

    let (output, deprecations) = render_with_deprecations(&twig, "extension_globals");

    assert_eq!(output, "reindexed");
    let expected = r#"Since twig/twig 3.32: Using the integer name "-42" for a global in extension "Twig\Extension\AbstractExtension@anonymous" is deprecated as Twig might reindex it; Twig 4.0 will preserve it. Use a non-integer name instead."#;
    assert!(
        deprecations.iter().any(|m| m == expected),
        "{deprecations:?}"
    );
}

/// `EnvironmentTest_ExtensionWithAttributes`: a class with attributes that
/// is an extension itself.
struct ExtensionWithAttributes(&'static str);

const EXTENSION_WITH_ATTRIBUTES: &str = "Twig\\Tests\\EnvironmentTest_ExtensionWithAttributes";

impl Extension for ExtensionWithAttributes {
    fn name(&self) -> &'static str {
        EXTENSION_WITH_ATTRIBUTES
    }
}

/// `new AttributeExtension($class)`, without methods: the functions of an
/// attribute extension are tested in `attribute_extension_test.rs`.
fn attribute_extension(class: &str) -> AttributeExtension {
    AttributeExtension::new(ClassMetadata {
        name: class.to_owned(),
        methods: Vec::new(),
    })
}

fn runtime_loader(suffix: &'static str) -> Rc<FactoryRuntimeLoader> {
    Rc::new(
        FactoryRuntimeLoader::default().with(EXTENSION_WITH_ATTRIBUTES, move || {
            Ok(Rc::new(ExtensionWithAttributes(suffix)) as Runtime)
        }),
    )
}

#[test]
fn testGetExtensionReturnsTheRuntimeOfAnExtensionRegisteredWithAttributes() {
    let extension = attribute_extension(EXTENSION_WITH_ATTRIBUTES).of_extension();
    let twig = Environment::new(vec![Rc::new(extension)]).unwrap();
    twig.add_runtime_loader(runtime_loader("bar"));

    let extension = twig.extension_object(EXTENSION_WITH_ATTRIBUTES).unwrap();

    assert!(Rc::ptr_eq(
        &twig.runtime(EXTENSION_WITH_ATTRIBUTES).unwrap(),
        &extension
    ));
    let extension = extension.downcast::<ExtensionWithAttributes>().unwrap();
    assert_eq!(extension.0, "bar");
}

#[test]
fn testGetExtensionReturnsTheAttributeExtensionOfAClassThatIsNotAnExtension() {
    let extension: Rc<AttributeExtension> =
        Rc::new(attribute_extension("Twig\\Tests\\EnvironmentTest_Runtime"));
    let twig = Environment::new(vec![Rc::clone(&extension) as Rc<dyn Extension>]).unwrap();

    let found = twig
        .extension_object("Twig\\Tests\\EnvironmentTest_Runtime")
        .unwrap();
    assert!(Rc::ptr_eq(&extension, &found.downcast().unwrap()));
}

#[test]
fn testGetRuntimeFallsBackToTheRegisteredExtension() {
    let extension = Rc::new(ExtensionWithAttributes("bar"));
    let twig = Environment::new(vec![Rc::clone(&extension) as Rc<dyn Extension>]).unwrap();

    let found = twig.runtime(EXTENSION_WITH_ATTRIBUTES).unwrap();
    assert!(Rc::ptr_eq(&extension, &found.downcast().unwrap()));
}

#[test]
fn testGetExtensionReturnsTheExtensionRegisteredWithItsOwnClass() {
    let extension = Rc::new(ExtensionWithAttributes("bar"));
    let twig = Environment::new(vec![Rc::clone(&extension) as Rc<dyn Extension>]).unwrap();
    twig.add_runtime_loader(runtime_loader("runtime"));

    let found = twig.extension_object(EXTENSION_WITH_ATTRIBUTES).unwrap();
    assert!(Rc::ptr_eq(&extension, &found.downcast().unwrap()));
    let runtime = twig.runtime(EXTENSION_WITH_ATTRIBUTES).unwrap();
    let runtime = runtime.downcast::<ExtensionWithAttributes>().unwrap();
    assert_eq!(runtime.0, "runtime");
}

/// `['strict_variables' => true]`.
fn strict() -> EnvironmentOptions {
    EnvironmentOptions {
        strict_variables: true,
        ..EnvironmentOptions::default()
    }
}

fn filesystem_loader(dir: &RemoveDir, path: &str) -> FilesystemLoader {
    FilesystemLoader::new([dir.0.join(path).to_str().unwrap()], None).unwrap()
}

/// Both environments use the same compiled templates (upstream compares
/// the generated classes).
#[test]
fn testCompiledTemplatesDoNotDependOnTheLocationOfTheirSource() {
    let dir = RemoveDir::new("relocation");
    for project in ["a", "b"] {
        let templates = dir.0.join(project).join("templates");
        fs::create_dir_all(&templates).unwrap();
        fs::write(
            templates.join("relocated.twig"),
            r#"{% embed "relocated_layout.twig" %}{% block content %}{{ foo }}{% endblock %}{% endembed %}"#,
        )
        .unwrap();
        fs::write(
            templates.join("relocated_layout.twig"),
            "{% block content %}{% endblock %}",
        )
        .unwrap();
    }

    for project in ["a", "b"] {
        let loader = filesystem_loader(&dir, &format!("{project}/templates"));
        let twig = filesystem::environment(Rc::new(loader), &["relocated"], strict());
        let path = dir.realpath(&format!("{project}/templates/relocated.twig"));

        let template = twig.load(b"relocated.twig").unwrap();
        let template = template.unwrap_template(&twig).unwrap();
        assert_eq!(template.source_context().path(), path);

        let e = twig.render(b"relocated.twig", PhpArray::new()).unwrap_err();
        assert_eq!(
            String::from_utf8_lossy(e.message()),
            r#"Variable "foo" does not exist in "relocated.twig" at line 1."#
        );
        assert_eq!(e.file(), Some(path.as_slice()));
        assert_eq!(e.line(), Some(1));
    }
}

/// Compiled templates whose sources are counted, or fail once the
/// storage is down.
struct WatchedLoader {
    loader: Box<dyn TemplateLoader>,
    reads: Cell<usize>,
    down: Cell<bool>,
}

impl WatchedLoader {
    fn new(loader: impl TemplateLoader + 'static) -> Rc<Self> {
        Rc::new(Self {
            loader: Box::new(loader),
            reads: Cell::new(0),
            down: Cell::new(false),
        })
    }
}

impl TemplateLoader for WatchedLoader {
    fn compiled(
        &self,
        name: &[u8],
        index: Option<i64>,
    ) -> Result<&'static dyn CompiledTemplate, Error> {
        self.loader.compiled(name, index)
    }

    fn source_context(&self, name: &[u8]) -> Result<Source, Error> {
        if self.down.get() {
            return Err(Error::exception("RuntimeException", "The storage is down."));
        }
        self.reads.set(self.reads.get() + 1);
        self.loader.source_context(name)
    }
}

#[test]
fn testCompiledTemplatesOnlyAskTheLoaderForTheirPathWhenNeeded() {
    let dir = RemoveDir::new("lazy-path");
    fs::write(dir.0.join("lazy_path.twig"), "{{ foo }}").unwrap();
    let path = dir.realpath("lazy_path.twig");
    let loader = WatchedLoader::new(CompiledLoader::new(
        Rc::new(filesystem_loader(&dir, "")),
        filesystem::compiled(&["lazy_path"]),
    ));
    let twig = Environment::with_options(Vec::new(), strict()).unwrap();
    twig.set_loader(Rc::clone(&loader) as Rc<dyn TemplateLoader>);

    let template = twig.load(b"lazy_path.twig").unwrap();
    let mut context = PhpArray::new();
    context.insert("foo", Value::from("bar"));
    assert_eq!(template.render(&twig, context).unwrap(), b"bar");
    assert_eq!(loader.reads.get(), 0);

    for _ in 0..2 {
        let e = template.render(&twig, PhpArray::new()).unwrap_err();
        assert_eq!(e.file(), Some(path.as_slice()));
    }
    let template = template.unwrap_template(&twig).unwrap();
    assert_eq!(template.source_context().path(), path);
    assert_eq!(loader.reads.get(), 1);
}

#[test]
fn testCompiledTemplatesResolveTheirPathWithTheLoaderTheyWereLoadedWith() {
    let dir = RemoveDir::new("loader-swap");
    fs::write(dir.0.join("loader_swap.twig"), "{{ foo }}").unwrap();
    let loader = filesystem_loader(&dir, "");
    let twig = filesystem::environment(Rc::new(loader), &["lazy_path"], strict());
    let template = twig.load(b"loader_swap.twig").unwrap();
    let template = template.unwrap_template(&twig).unwrap();
    twig.set_loader(Rc::new(CompiledArrayLoader { templates: &[] }));

    let e = template.render(&twig, PhpArray::new()).unwrap_err();
    assert_eq!(e.file(), Some(dir.realpath("loader_swap.twig").as_slice()));
}

#[test]
fn testCompiledTemplatesKeepTheirErrorWhenTheLoaderFailsToResolveTheirPath() {
    let dir = RemoveDir::new("failing-loader");
    fs::write(dir.0.join("failing_loader.twig"), "{{ foo }}").unwrap();
    let loader = WatchedLoader::new(CompiledLoader::new(
        Rc::new(filesystem_loader(&dir, "")),
        filesystem::compiled(&["lazy_path"]),
    ));
    let twig = Environment::with_options(Vec::new(), strict()).unwrap();
    twig.set_loader(Rc::clone(&loader) as Rc<dyn TemplateLoader>);
    let template = twig.load(b"failing_loader.twig").unwrap();
    loader.down.set(true);

    let e = template.render(&twig, PhpArray::new()).unwrap_err();
    assert_eq!(
        String::from_utf8_lossy(e.message()),
        r#"Variable "foo" does not exist in "failing_loader.twig" at line 1."#
    );
    assert_eq!(e.source_context().unwrap().path(), b"");
}

/// A template from a string is in the loader that the build step makes.
#[test]
fn testStringTemplatesHaveNoPath() {
    let twig = environment(&set("environment_strict_variable"));

    let e = twig
        .render(b"failing_loader.twig", PhpArray::new())
        .unwrap_err();
    assert_eq!(e.source_context().unwrap().path(), b"");
}

thread_local! {
    static INVOCATIONS: Cell<usize> = const { Cell::new(0) };
}

/// EnvironmentOptionsHashTest.php: the callback gives another strategy
/// after its first call.
#[test]
fn testAutoescapeCallbackIsResolvedOncePerTemplate() {
    INVOCATIONS.set(0);
    let twig = Environment::with_options(
        Vec::new(),
        EnvironmentOptions {
            autoescape: Autoescape::Callback(|_| {
                INVOCATIONS.set(INVOCATIONS.get() + 1);
                (INVOCATIONS.get() == 1).then(|| b"html".to_vec())
            }),
            ..EnvironmentOptions::default()
        },
    )
    .unwrap();

    for _ in 0..4 {
        assert_eq!(
            twig.default_escaping_strategy("callback_once"),
            Some(b"html".to_vec())
        );
    }
    assert_eq!(INVOCATIONS.get(), 1);
}

#[test]
fn testResolvedAutoescapeStrategiesAreBounded() {
    INVOCATIONS.set(0);
    let twig = Environment::with_options(
        Vec::new(),
        EnvironmentOptions {
            autoescape: Autoescape::Callback(|name| {
                INVOCATIONS.set(INVOCATIONS.get() + 1);
                Some([b"strategy", name].concat())
            }),
            ..EnvironmentOptions::default()
        },
    )
    .unwrap();
    let strategy =
        |name: &str| String::from_utf8(twig.default_escaping_strategy(name).unwrap()).unwrap();

    for i in 0..=1000 {
        strategy(&i.to_string());
    }

    assert_eq!(strategy("1"), "strategy1");
    assert_eq!(strategy("1000"), "strategy1000");
    assert_eq!(INVOCATIONS.get(), 1001);

    assert_eq!(strategy("0"), "strategy0");
    assert_eq!(INVOCATIONS.get(), 1002);
}
