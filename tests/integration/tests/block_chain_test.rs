//! BlockChainTest.php at twig/twig 8e37d923b298a6a82023b741ec49db46bf443689.
//! Each test's templates are a set of `tests/data/block_chain_templates.json`,
//! compiled by the build script. Names and assertions are PHPUnit's.
//!
//! The `yieldModes` provider (`use_yield` false and true) has one case
//! here: output is always collected. `streamBlock()` is not ported
//! (decision T019, DECISIONS.md): the tests that stream render instead.
//!
//! Upstream: twig/twig tests/BlockChainTest.php

use std::fmt;
use std::rc::Rc;

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::value::Value;
use twig::block_chain::{BlockChain, ChainTemplate};
use twig::error::{Error, ErrorKind};
use twig::extension::Extension;
use twig::extension::profiler::ProfilerExtension;
use twig::extension::sandbox::SandboxExtension;
use twig::loader::{CompiledArrayLoader, CompiledEntry};
use twig::profiler::Profile;
use twig::sandbox::SecurityPolicy;
use twig::source::Source;
use twig::template::{Blocks, CompiledTemplate, Context, Template, TemplateWrapper};
use twig::{Autoescape, Environment, EnvironmentOptions};
use twig_integration::engine;

#[allow(
    clippy::all,
    clippy::pedantic,
    clippy::absolute_paths,
    reason = "build.rs output (compiled Twig templates)"
)]
mod compiled {
    include!(concat!(env!("OUT_DIR"), "/block_chain_sets.rs"));
}

fn templates(name: &str) -> &'static [CompiledEntry] {
    let (_, set) = compiled::BLOCK_CHAIN_SETS
        .iter()
        .find(|(n, _)| *n == name)
        .unwrap_or_else(|| panic!("no template set \"{name}\""));
    set.unwrap_or_else(|e| {
        panic!(
            "set \"{name}\" did not compile: {}",
            String::from_utf8_lossy(e)
        )
    })
}

/// `new Environment(new ArrayLoader($templates), ['autoescape' => false])`
/// with the set's templates, and the sandbox extension when given.
fn env_with(set: &str, strict_variables: bool, sandbox: Option<SandboxExtension>) -> Environment {
    let mut extensions: Vec<Rc<dyn Extension>> = Vec::new();
    if let Some(sandbox) = sandbox {
        extensions.push(Rc::new(sandbox));
    }
    env_with_extensions(set, strict_variables, extensions)
}

/// The environment of a set with the extensions given.
fn env_with_extensions(
    set: &str,
    strict_variables: bool,
    extensions: Vec<Rc<dyn Extension>>,
) -> Environment {
    let env = Environment::with_options(
        extensions,
        EnvironmentOptions {
            autoescape: Autoescape::Off,
            strict_variables,
            ..EnvironmentOptions::default()
        },
    )
    .expect("an environment");
    engine::set_loader(
        &env,
        Rc::new(CompiledArrayLoader {
            templates: templates(set),
        }),
    );
    env
}

fn env(set: &str) -> Environment {
    env_with(set, false, None)
}

/// `new SandboxExtension(new SecurityPolicy($tags, $filters, functions: $functions), true)`.
fn sandboxed(tags: &[&str], filters: &[&str], functions: &[&str]) -> SandboxExtension {
    SandboxExtension::new(
        Rc::new(SecurityPolicy::new(tags, filters, &[], &[], functions, &[])),
        true,
        None,
    )
}

fn policy(tags: &[&str], filters: &[&str], functions: &[&str]) -> Rc<SecurityPolicy> {
    Rc::new(SecurityPolicy::new(tags, filters, &[], &[], functions, &[]))
}

fn ctx(entries: &[(&str, &str)]) -> Context {
    let mut context = PhpArray::new();
    for (key, value) in entries {
        context.insert(*key, Value::from(*value));
    }
    context
}

fn chain(env: &Environment, templates: Vec<ChainTemplate>, context: Context) -> Rc<BlockChain> {
    Rc::new(BlockChain::new(env, templates, context).expect("a block chain"))
}

fn names(templates: &[&str]) -> Vec<ChainTemplate> {
    templates.iter().map(|&n| ChainTemplate::from(n)).collect()
}

fn render(
    chain: &BlockChain,
    env: &Environment,
    name: &str,
    context: Context,
) -> Result<String, Error> {
    chain
        .render_block(env, name.as_bytes(), context)
        .map(|out| String::from_utf8(out).expect("UTF-8 output"))
}

fn rendered(chain: &BlockChain, env: &Environment, name: &str, context: Context) -> String {
    render(chain, env, name, context).unwrap_or_else(|e| panic!("{e}"))
}

fn block_names(chain: &BlockChain, env: &Environment, context: Context) -> Vec<String> {
    chain
        .block_names(env, context)
        .unwrap_or_else(|e| panic!("{e}"))
        .into_iter()
        .map(|n| String::from_utf8(n).expect("a UTF-8 name"))
        .collect()
}

fn render_template(env: &Environment, name: &str, context: Context) -> Result<String, Error> {
    env.load(name.as_bytes())?
        .render(env, context)
        .map(|out| String::from_utf8(out).expect("UTF-8 output"))
}

fn message(error: &Error) -> String {
    String::from_utf8_lossy(error.message()).into_owned()
}

fn assert_error(result: Result<impl fmt::Debug, Error>, kind: ErrorKind, text: &str) {
    let error = result.expect_err("an error");
    assert_eq!(error.kind(), kind, "{error}");
    assert!(
        message(&error).contains(text),
        "{:?} does not contain {text:?}",
        message(&error)
    );
}

#[test]
fn testComposesCompleteTemplateLineagesInPrecedenceOrder() {
    let twig = env("lineages");
    let theme2 = twig.load(b"theme2").unwrap();
    let chain = chain(&twig, vec!["theme1".into(), theme2.into()], PhpArray::new());

    assert_eq!(
        block_names(&chain, &twig, PhpArray::new()),
        ["first", "shared", "parent1", "second", "parent2"]
    );
    assert!(chain.has_block(&twig, b"shared", PhpArray::new()).unwrap());
    assert!(!chain.has_block(&twig, b"missing", PhpArray::new()).unwrap());
    assert_eq!(
        rendered(&chain, &twig, "shared", PhpArray::new()),
        "parent1"
    );
    assert_eq!(rendered(&chain, &twig, "second", PhpArray::new()), "theme2");
}

#[test]
fn testNestedBlocksUseTheComposedSetAndParentUsesTheRenderContextLineage() {
    let twig = env("nested_parent");
    let chain = chain(
        &twig,
        names(&["theme", "suffix"]),
        ctx(&[("parent", "parent1")]),
    );

    assert_eq!(
        rendered(&chain, &twig, "field", PhpArray::new()),
        "theme/parent1/suffix"
    );
    assert_eq!(
        rendered(&chain, &twig, "field", ctx(&[("parent", "parent2")])),
        "theme/parent2/suffix"
    );
}

#[test]
fn testExplicitTemplateBlockCallsResolveOutsideTheChainNamespace() {
    let twig = env("explicit");
    let chain = chain(&twig, names(&["theme", "chain"]), PhpArray::new());

    assert_eq!(
        rendered(&chain, &twig, "field", PhpArray::new()),
        "explicit"
    );
}

#[test]
fn testTheConstructorContextIsADefaultTheRenderContextCanOverride() {
    let twig = env("dynamic_parent");
    let chain = chain(&twig, names(&["theme"]), ctx(&[("parent", "parent1")]));

    assert_eq!(rendered(&chain, &twig, "field", PhpArray::new()), "one");
    assert_eq!(
        rendered(&chain, &twig, "field", ctx(&[("parent", "parent2")])),
        "two"
    );
    assert_eq!(rendered(&chain, &twig, "field", PhpArray::new()), "one");
}

#[test]
fn testIntrospectionAndRenderingAgreeOnTheSameContext() {
    let twig = env("introspection");
    let chain = chain(&twig, names(&["theme"]), ctx(&[("parent", "parent1")]));

    assert_eq!(
        block_names(&chain, &twig, PhpArray::new()),
        ["field", "only1"]
    );
    assert!(chain.has_block(&twig, b"only1", PhpArray::new()).unwrap());
    assert!(!chain.has_block(&twig, b"only2", PhpArray::new()).unwrap());

    let context = ctx(&[("parent", "parent2")]);
    assert_eq!(
        block_names(&chain, &twig, context.clone()),
        ["field", "only2"]
    );
    assert!(!chain.has_block(&twig, b"only1", context.clone()).unwrap());
    assert!(chain.has_block(&twig, b"only2", context.clone()).unwrap());
    assert_eq!(rendered(&chain, &twig, "field", context), "two");
}

#[test]
fn testRenderingThroughTheChainDoesNotChangeTheLoadedTemplate() {
    let twig = env("dynamic_parent");
    let template = twig.load(b"theme").unwrap();
    let chain = chain(
        &twig,
        vec![template.clone().into()],
        ctx(&[("parent", "parent1")]),
    );

    assert_eq!(rendered(&chain, &twig, "field", PhpArray::new()), "one");
    assert_eq!(
        String::from_utf8(
            template
                .render_block(&twig, b"field", ctx(&[("parent", "parent2")]))
                .unwrap()
        )
        .unwrap(),
        "two"
    );
    assert_eq!(rendered(&chain, &twig, "field", PhpArray::new()), "one");
}

#[test]
fn testStructuralContextIncludesEnvironmentGlobals() {
    let twig = env("globals_layout");
    twig.add_global("layout", Value::from("parent")).unwrap();

    let chain = chain(&twig, names(&["theme"]), PhpArray::new());

    assert_eq!(rendered(&chain, &twig, "field", PhpArray::new()), "parent");
}

#[test]
fn testTraitAliasesKeepTheirLocalParentLineage() {
    let twig = env("trait_aliases");
    let chain = chain(&twig, names(&["theme"]), PhpArray::new());

    assert_eq!(block_names(&chain, &twig, PhpArray::new()), ["aliased"]);
    assert_eq!(
        rendered(&chain, &twig, "aliased", PhpArray::new()),
        "trait/base"
    );
}

/// `EchoingBlockChainTemplate`: a hand-written template whose `field`
/// block echoes, then yields. Here both go to the one output.
struct EchoingBlockChainTemplate;

impl CompiledTemplate for EchoingBlockChainTemplate {
    fn template_name(&self) -> &'static [u8] {
        b"echoing"
    }

    fn source_context(&self) -> Source {
        Source::new("", "echoing")
    }

    fn construct(&self, this: &Rc<Template>, _env: &Environment) -> Result<(), Error> {
        this.set_parent(None);
        let mut blocks = Blocks::new();
        blocks.insert("field", this.block_ref(b"field"));
        this.set_blocks(blocks);
        Ok(())
    }

    fn do_display(
        &self,
        _this: &Rc<Template>,
        _env: &Environment,
        _context: Context,
        _blocks: &Blocks,
        _out: &mut Vec<u8>,
    ) -> Result<(), Error> {
        Ok(())
    }

    fn call_block(
        &self,
        name: &[u8],
        _this: &Rc<Template>,
        _env: &Environment,
        _context: Context,
        _blocks: &Blocks,
        out: &mut Vec<u8>,
    ) -> Result<(), Error> {
        assert_eq!(name, b"field");
        out.extend_from_slice(b"echo/");
        out.extend_from_slice(b"yield");
        Ok(())
    }
}

static ECHOING: EchoingBlockChainTemplate = EchoingBlockChainTemplate;
static ECHOING_TEMPLATES: [CompiledEntry; 1] = [(b"echoing", None, &ECHOING, b"")];

#[test]
fn testRenderCapturesLegacyEchoingBlocks() {
    let twig = Environment::default();
    twig.set_loader(Rc::new(CompiledArrayLoader {
        templates: &ECHOING_TEMPLATES,
    }));
    let wrapper = TemplateWrapper::new("echoing", None, twig.id());
    let chain = chain(&twig, vec![wrapper.into()], PhpArray::new());

    assert_eq!(
        rendered(&chain, &twig, "field", PhpArray::new()),
        "echo/yield"
    );
}

/// `displayBlock()` writes to the given output; `streamBlock()` is not
/// ported (T019).
#[test]
fn testRenderingDisplayingAndStreamingAddGlobals() {
    let twig = env("add_globals");
    twig.add_global("global", Value::from("GLOBAL")).unwrap();
    let chain = chain(&twig, names(&["theme"]), PhpArray::new());

    assert_eq!(
        rendered(&chain, &twig, "field", ctx(&[("local", "LOCAL")])),
        "LOCAL:GLOBAL"
    );

    let mut out = Vec::new();
    chain
        .display_block(&twig, b"field", ctx(&[("local", "LOCAL")]), &mut out)
        .unwrap();
    assert_eq!(out, b"LOCAL:GLOBAL");
}

#[test]
fn testRejectsTemplatesThatAreNotStringsWrappersOrChains() {
    let twig = env("empty_theme");
    let object = StdClass::object(PhpArray::new());

    assert_error(
        BlockChain::new(&twig, vec![ChainTemplate::Other(object)], PhpArray::new()),
        ErrorKind::Exception,
        r#"Block chain templates must be strings, "Twig\TemplateWrapper" or "Twig\BlockChain" instances, "stdClass" given."#,
    );
}

#[test]
fn testAChainedChainKeepsItsPositionInThePrecedenceOrder() {
    let twig = env("chained_position");
    let base = chain(&twig, names(&["base"]), PhpArray::new());
    let chain = chain(
        &twig,
        vec!["override".into(), base.clone().into(), "fallback".into()],
        PhpArray::new(),
    );

    assert_eq!(
        block_names(&chain, &twig, PhpArray::new()),
        ["field", "shared", "last"]
    );
    assert_eq!(
        rendered(&chain, &twig, "field", PhpArray::new()),
        "override"
    );
    assert_eq!(rendered(&chain, &twig, "shared", PhpArray::new()), "base");
    assert_eq!(rendered(&chain, &twig, "last", PhpArray::new()), "fallback");

    // the chained chain is left untouched
    assert_eq!(
        block_names(&base, &twig, PhpArray::new()),
        ["field", "shared"]
    );
    assert_eq!(rendered(&base, &twig, "field", PhpArray::new()), "base");
}

#[test]
fn testNestedBlockCallsSeeTheBlocksOfAChainedChain() {
    let twig = env("chained_nested_calls");
    let base = chain(&twig, names(&["base"]), PhpArray::new());
    let chain = chain(&twig, vec!["override".into(), base.into()], PhpArray::new());

    assert_eq!(
        rendered(&chain, &twig, "field", PhpArray::new()),
        "override/base-widget"
    );
}

#[test]
fn testAChainedChainIsComposedThroughItsWholeLineage() {
    let twig = env("chained_lineage");
    let base = chain(&twig, names(&["base"]), PhpArray::new());
    let chain = chain(&twig, vec!["override".into(), base.into()], PhpArray::new());

    assert_eq!(
        block_names(&chain, &twig, PhpArray::new()),
        ["field", "widget", "row"]
    );
    assert_eq!(
        rendered(&chain, &twig, "field", PhpArray::new()),
        "override"
    );
    assert_eq!(
        rendered(&chain, &twig, "row", PhpArray::new()),
        "layout-row"
    );
}

#[test]
fn testAChainedChainKeepsItsOwnDefaultContext() {
    let twig = env("chained_dynamic");
    let base = chain(&twig, names(&["theme"]), ctx(&[("parent", "parent1")]));
    let chain = chain(&twig, vec![base.into()], PhpArray::new());

    assert_eq!(rendered(&chain, &twig, "field", PhpArray::new()), "one");
    assert_eq!(
        rendered(&chain, &twig, "field", ctx(&[("parent", "parent2")])),
        "two"
    );
    assert_eq!(rendered(&chain, &twig, "field", PhpArray::new()), "one");
}

#[test]
fn testAChainedChainWithADynamicParentIsResolvedAgainstTheRenderContext() {
    let twig = env("chained_dynamic");
    let base = chain(&twig, names(&["theme"]), PhpArray::new());
    let chain = chain(&twig, vec![base.into()], PhpArray::new());

    let context = ctx(&[("parent", "parent1")]);
    assert_eq!(
        block_names(&chain, &twig, context.clone()),
        ["field", "only1"]
    );
    assert_eq!(rendered(&chain, &twig, "field", context), "one");

    let context = ctx(&[("parent", "parent2")]);
    assert_eq!(
        block_names(&chain, &twig, context.clone()),
        ["field", "only2"]
    );
    assert_eq!(rendered(&chain, &twig, "field", context), "two");
}

#[test]
fn testRejectsChainsFromAnotherEnvironment() {
    let twig = env("empty_theme");
    let other = env("empty_theme");
    let nested = chain(&other, names(&["theme"]), PhpArray::new());

    assert_error(
        BlockChain::new(&twig, vec![nested.into()], PhpArray::new()),
        ErrorKind::Logic,
        "A block chain cannot contain a block chain from a different Twig environment.",
    );
}

#[test]
fn testRejectsWrappersFromAnotherEnvironment() {
    let twig = env("empty_theme");
    let other = env("empty_theme");

    assert_error(
        BlockChain::new(
            &twig,
            vec![other.load(b"theme").unwrap().into()],
            PhpArray::new(),
        ),
        ErrorKind::Logic,
        "A block chain cannot contain templates from different Twig environments.",
    );
}

#[test]
fn testRejectsDynamicParentsFromAnotherEnvironment() {
    let twig = env("extends_parent");
    let other = env("other_parent");
    let mut context = PhpArray::new();
    context.insert("parent", other.load(b"parent").unwrap().value());
    let chain = chain(&twig, names(&["theme"]), context);

    let error = chain
        .block_names(&twig, PhpArray::new())
        .expect_err("an error");
    assert_eq!(error.kind(), ErrorKind::Runtime);
    assert_eq!(
        message(&error),
        r#"A "Twig\TemplateWrapper" can only be used with the "Twig\Environment" that created it in "theme" at line 1."#
    );
}

#[test]
fn testDynamicParentSecurityIsCheckedWhenTheLineageIsResolved() {
    let twig = env_with(
        "sandbox_dynamic_parent",
        false,
        Some(sandboxed(&["extends"], &[], &[])),
    );
    let chain = chain(&twig, names(&["theme"]), ctx(&[("parent", "parent")]));

    assert_error(
        chain.block_names(&twig, PhpArray::new()),
        ErrorKind::SecurityNotAllowedFilter,
        "",
    );
}

#[test]
fn testDefiningTemplateSecurityIsCheckedDuringRendering() {
    let twig = env_with(
        "sandbox_defining",
        false,
        Some(sandboxed(&["block"], &[], &[])),
    );
    let chain = chain(&twig, names(&["theme"]), PhpArray::new());

    assert_error(
        render(&chain, &twig, "field", ctx(&[("value", "value")])),
        ErrorKind::SecurityNotAllowedFilter,
        "",
    );
}

#[test]
fn testSandboxPolicyChangesAreObservedAfterConstruction() {
    let twig = env_with(
        "sandbox_policy",
        false,
        Some(sandboxed(&["extends", "block"], &["upper"], &[])),
    );
    let chain = chain(&twig, names(&["policy_theme"]), PhpArray::new());

    assert_eq!(
        rendered(&chain, &twig, "field", ctx(&[("value", "value")])),
        "VALUE"
    );

    twig.sandbox()
        .unwrap()
        .set_security_policy(policy(&["extends", "block"], &[], &[]));
    assert_error(
        render(&chain, &twig, "field", ctx(&[("value", "value")])),
        ErrorKind::SecurityNotAllowedFilter,
        "",
    );
}

#[test]
fn testSandboxPolicyChangesAreCheckedOnIntermediateParents() {
    let twig = env_with(
        "sandbox_intermediate",
        false,
        Some(sandboxed(&["extends", "block"], &["upper"], &["parent"])),
    );
    let chain = chain(&twig, names(&["theme"]), ctx(&[("parent", "grandparent")]));

    assert_eq!(rendered(&chain, &twig, "field", PhpArray::new()), "safe");

    twig.sandbox()
        .unwrap()
        .set_security_policy(policy(&["extends", "block"], &[], &["parent"]));
    assert_error(
        render(&chain, &twig, "field", PhpArray::new()),
        ErrorKind::SecurityNotAllowedFilter,
        "",
    );
}

#[test]
fn testImportedMacroNamespacesObserveSandboxPolicyChanges() {
    let twig = env_with(
        "sandbox_imported_macros",
        false,
        Some(sandboxed(
            &["extends", "import", "block", "macro"],
            &["upper"],
            &["block"],
        )),
    );
    let chain = chain(&twig, names(&["theme"]), PhpArray::new());

    assert_eq!(
        render_template(&twig, "theme", ctx(&[("value", "value")])).unwrap(),
        "VALUE"
    );
    assert_eq!(
        rendered(&chain, &twig, "field", ctx(&[("value", "value")])),
        "VALUE"
    );

    twig.sandbox().unwrap().set_security_policy(policy(
        &["extends", "import", "block", "macro"],
        &[],
        &["block"],
    ));
    assert_error(
        render(&chain, &twig, "field", ctx(&[("value", "value")])),
        ErrorKind::SecurityNotAllowedFilter,
        "",
    );
}

#[test]
fn testProfilerKeepsTheDefiningTemplateAndBlockAttribution() {
    let profile = Rc::new(Profile::root());
    let twig = env_with_extensions(
        "profiler",
        false,
        vec![Rc::new(ProfilerExtension::new(Rc::clone(&profile)))],
    );
    let chain = chain(&twig, names(&["theme"]), PhpArray::new());

    rendered(&chain, &twig, "field", PhpArray::new());

    let profiles = profile.profiles();
    assert_eq!(profiles.len(), 1);
    assert_eq!(profiles[0].template(), b"theme");
    assert_eq!(profiles[0].kind(), Profile::BLOCK.as_bytes());
    assert_eq!(profiles[0].name(), b"field");
}

#[test]
fn testMacrosStayOwnedByTheirDefiningTemplate() {
    let twig = env("macro_owner");
    let chain = chain(&twig, names(&["theme1", "theme2"]), PhpArray::new());

    assert_eq!(rendered(&chain, &twig, "field", PhpArray::new()), "one");
}

#[test]
fn testInheritedMacroLookupUsesTheRenderContextLineage() {
    let twig = env("inherited_macro");
    let chain = chain(&twig, names(&["theme"]), ctx(&[("parent", "parent1")]));

    assert_eq!(rendered(&chain, &twig, "field", PhpArray::new()), "one");
    assert_eq!(
        rendered(&chain, &twig, "field", ctx(&[("parent", "parent2")])),
        "two"
    );
}

#[test]
fn testSelfMacroImportsUseTheRenderContextLineage() {
    let twig = env("self_import");
    let chain = chain(&twig, names(&["theme"]), ctx(&[("parent", "parent1")]));

    assert_eq!(
        render_template(&twig, "theme", ctx(&[("parent", "parent2")])).unwrap(),
        "two"
    );
    assert_eq!(rendered(&chain, &twig, "field", PhpArray::new()), "one");
    assert_eq!(
        rendered(&chain, &twig, "field", ctx(&[("parent", "parent2")])),
        "two"
    );
}

#[test]
fn testFromSelfImportsResolveThroughTheLineage() {
    let twig = env("from_self");
    let chain = chain(&twig, names(&["theme"]), PhpArray::new());

    assert_eq!(rendered(&chain, &twig, "field", PhpArray::new()), "one/one");
}

#[test]
fn testImportedMacroNamespacesKeepTheirOwnLineage() {
    let twig = env("imported_lineage");
    let chain = chain(
        &twig,
        names(&["theme"]),
        ctx(&[("parent", "parent1"), ("macros", "parent2")]),
    );

    assert_eq!(rendered(&chain, &twig, "field", PhpArray::new()), "two");
}

#[test]
fn testModuleImportsAreNotAvailableOnceTheBodyIsRendered() {
    let twig = env("module_imports");
    let chain = chain(&twig, names(&["theme"]), PhpArray::new());

    assert_eq!(
        render_template(&twig, "theme", ctx(&[("helper", "macros1")])).unwrap(),
        "one"
    );
    assert_eq!(
        render_template(&twig, "theme", ctx(&[("helper", "macros2")])).unwrap(),
        "two"
    );

    assert_error(
        render(&chain, &twig, "field", ctx(&[("helper", "macros1")])),
        ErrorKind::Runtime,
        "Macros imported in the body of template \"theme\" are not available because the body was not rendered",
    );
}

#[test]
fn testSelfMacroImportsInMacroBodiesResolveThroughTheLineage() {
    let twig = env("self_import_in_macro");
    let chain = chain(&twig, names(&["theme"]), PhpArray::new());

    assert_eq!(rendered(&chain, &twig, "field", PhpArray::new()), "one");
}

#[test]
fn testMacroBodiesCannotResolveADynamicParentJustLikeADirectRender() {
    let twig = env("macro_dynamic_parent");
    let chain = chain(&twig, names(&["theme"]), ctx(&[("parent", "parent")]));

    // a macro body only receives the macro arguments, so the "parent" variable is out of reach either way
    let direct = render_template(&twig, "theme", ctx(&[("parent", "parent")]))
        .expect_err("rendering the template directly must fail");
    assert_eq!(direct.kind(), ErrorKind::Runtime, "{direct}");

    let error = render(&chain, &twig, "field", PhpArray::new()).expect_err("an error");
    assert_eq!(error.kind(), ErrorKind::Runtime, "{error}");
}

#[test]
fn testMacroBodiesObserveImportUpdatesAfterConstruction() {
    let twig = env("macro_import_updates");
    assert_eq!(
        render_template(&twig, "theme", ctx(&[("helper", "macros1")])).unwrap(),
        "one"
    );
    assert_eq!(
        render_template(&twig, "theme", ctx(&[("helper", "macros2")])).unwrap(),
        "two"
    );
}

#[test]
fn testExternalMacroImportsAreNotReboundByChainOrder() {
    let twig = env("external_imports");
    assert_eq!(
        render_template(&twig, "theme", ctx(&[("macro_parent", "macros2")])).unwrap(),
        "two"
    );

    let context = ctx(&[("macro_parent", "macros1")]);
    let render_context = ctx(&[("macro_parent", "macros2")]);

    let first = chain(&twig, names(&["macros", "theme"]), context.clone());
    assert_eq!(
        rendered(&first, &twig, "field", render_context.clone()),
        "two"
    );
    let second = chain(&twig, names(&["theme", "macros"]), context);
    assert_eq!(rendered(&second, &twig, "field", render_context), "two");
}

/// Streams are not ported (T019): the two chains render one after the
/// other, each with its own dynamic parent.
#[test]
fn testChainsWithDifferentDynamicParentsCanBeStreamedInterleaved() {
    let twig = env("interleaved");
    let chain1 = chain(&twig, names(&["theme"]), ctx(&[("parent", "parent1")]));
    let chain2 = chain(&twig, names(&["theme"]), ctx(&[("parent", "parent2")]));

    let output1 = rendered(&chain1, &twig, "field", PhpArray::new());
    let output2 = rendered(&chain2, &twig, "field", PhpArray::new());

    assert_eq!(output1, "before/one/after");
    assert_eq!(output2, "before/two/after");
}

/// `assertBlockSource()`.
fn assert_block_source(
    expected_name: &str,
    expected_line: Option<i64>,
    (chain, env): (&BlockChain, &Environment),
    name: &str,
    context: Context,
) {
    let (source, line) = chain
        .block_source(env, name.as_bytes(), context)
        .unwrap_or_else(|e| panic!("{e}"));

    assert_eq!(expected_name, source.name());
    assert_eq!(expected_line, line, "{name}");
}

#[test]
fn testGetBlockSourceReturnsTheDefiningTemplateAndTheLineOfTheBlockTag() {
    let twig = env("block_source");
    let chained = chain(&twig, names(&["chained"]), PhpArray::new());
    let chain = chain(&twig, vec!["theme".into(), chained.into()], PhpArray::new());

    for (template, line, name) in [
        ("theme", 4, "first"),
        ("theme", 5, "nested"),
        ("theme", 7, "short"),
        ("parent", 2, "inherited"),
        ("trait", 3, "aliased"),
        ("chained", 4, "chained"),
    ] {
        assert_block_source(template, Some(line), (&chain, &twig), name, PhpArray::new());
    }
}

#[test]
fn testGetBlockSourceResolvesTheLineageAgainstTheRenderContext() {
    let twig = env("block_source_lineage");
    let chain = chain(&twig, names(&["theme"]), ctx(&[("parent", "parent1")]));

    assert_block_source(
        "parent1",
        Some(1),
        (&chain, &twig),
        "field",
        PhpArray::new(),
    );
    assert_block_source(
        "parent2",
        Some(2),
        (&chain, &twig),
        "field",
        ctx(&[("parent", "parent2")]),
    );
}

#[test]
fn testGetBlockSourceHasNoLineForTemplatesWithoutDebugInfo() {
    let twig = Environment::default();
    twig.set_loader(Rc::new(CompiledArrayLoader {
        templates: &ECHOING_TEMPLATES,
    }));
    let wrapper = TemplateWrapper::new("echoing", None, twig.id());
    let chain = chain(&twig, vec![wrapper.into()], PhpArray::new());

    assert_block_source("echoing", None, (&chain, &twig), "field", PhpArray::new());
}

#[test]
fn testGetBlockSourceRejectsUnknownBlocks() {
    let twig = env("empty_theme");
    let chain = chain(&twig, names(&["theme"]), PhpArray::new());

    assert_error(
        chain.block_source(&twig, b"missing", PhpArray::new()),
        ErrorKind::Runtime,
        r#"Block "missing" on template "theme" does not exist in "theme"."#,
    );
}

#[test]
fn testErrorsKeepTheDefiningSourceAndLine() {
    let twig = env_with("error_line", true, None);
    let chain = chain(&twig, names(&["theme"]), PhpArray::new());

    let error = render(&chain, &twig, "field", PhpArray::new()).expect_err("rendering must fail");
    assert_eq!(error.kind(), ErrorKind::Runtime);
    assert_eq!(
        error
            .source_context()
            .map(|s| s.name().to_owned())
            .as_deref(),
        Some("theme")
    );
    assert_eq!(error.template_line(), 2);
}

#[test]
fn testUnknownBlockUsesTheFirstTemplateAsErrorContext() {
    let twig = env("empty_theme");
    let chain = chain(&twig, names(&["theme"]), PhpArray::new());

    assert_error(
        render(&chain, &twig, "missing", PhpArray::new()),
        ErrorKind::Runtime,
        r#"Block "missing" on template "theme" does not exist in "theme"."#,
    );
}

#[test]
fn testUnknownBlockUsesTheFirstTemplateOfAChainedChainAsErrorContext() {
    let twig = env("empty_theme");
    let nested = chain(&twig, names(&["theme"]), PhpArray::new());
    let chain = chain(&twig, vec![nested.into()], PhpArray::new());

    assert_error(
        render(&chain, &twig, "missing", PhpArray::new()),
        ErrorKind::Runtime,
        r#"Block "missing" on template "theme" does not exist in "theme"."#,
    );
}

#[test]
fn testCircularInheritanceIsRejected() {
    let twig = env("circular");
    let chain = chain(&twig, names(&["one"]), PhpArray::new());

    assert_error(
        chain.block_names(&twig, PhpArray::new()),
        ErrorKind::Logic,
        r#"Circular template inheritance detected while building a block chain from "one"."#,
    );
}

#[test]
fn testRequiresAtLeastOneTemplate() {
    let twig = Environment::default();

    assert_error(
        BlockChain::new(&twig, Vec::new(), PhpArray::new()),
        ErrorKind::InvalidArgument,
        "A block chain requires at least one template.",
    );
}
