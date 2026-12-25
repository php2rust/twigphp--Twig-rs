//! The extension of the PLAN.md finding scenarios
//! (`tests/data/findings_templates.json`, run by `tests/findings_test.rs`;
//! the same scenarios in PHP: `oracle/recorders/twig_findings.php`).
//!
//! `calls()` returns how many times it was called (a side effect to
//! observe evaluation order), `boom()` throws a `DomainException`
//! (`TemplateWrapperTest`), `fail()` a `RuntimeError` (`ErrorTest`), the `evil` filter and function count their
//! calls and give their argument (`SandboxStateChangeTest`), the
//! `from_runtime_*` functions call `EnvironmentTest_Runtime::fromRuntime()`
//! through the runtime loaders (`EnvironmentTest::testAddRuntimeLoader`),
//! and a node visitor builds the deprecated
//! node classes a template cannot spell: in a template whose name starts
//! with `legacy_conditional`, each print `X` becomes
//! `ConditionalExpression(X, X, 'no')` (PHP's Elvis form); with
//! `legacy_null_coalesce`, `NullCoalesceExpression(X, 'fallback')`; with
//! `late_escape`, the escape filter of
//! `NodeVisitor/EscaperTest::testEscapeFilterAddedByALaterVisitorStillEscapes`.
//! The build script includes this file too.
//!
//! Upstream: none

use twig::extension::Extension;
use twig::node::expression::{conditional_expression, constant, filter, null_coalesce_expression};
use twig::node::statement::print;
use twig::node_visitor::NodeVisitor;
use twig::util::callable_arguments::Parameter;
use twig::{Attr, Environment, Error, Node, NodeClass, TwigCallable};

/// `calls()` and the legacy-node visitor.
pub struct FindingsExtension;

const CLOSURE: &str = "{closure}";

fn nc_path(name: &str) -> String {
    format!("::twig_integration::node_compile::{name}")
}

fn nc_function(name: &str, callable: &str, rust: &str, parameters: Vec<Parameter>) -> TwigCallable {
    TwigCallable::function(name, Some(callable)).rust(&nc_path(rust), parameters)
}

fn nc_filter(name: &str, callable: &str, rust: &str, parameters: Vec<Parameter>) -> TwigCallable {
    TwigCallable::filter(name, Some(callable)).rust(&nc_path(rust), parameters)
}

fn req(name: &str) -> Parameter {
    Parameter::required(name)
}

fn null(name: &str) -> Parameter {
    Parameter::optional_null(name)
}

fn var(name: &str) -> Parameter {
    Parameter::variadic(name)
}

impl Extension for FindingsExtension {
    fn name(&self) -> &'static str {
        "Twig\\Tests\\FindingsExtension"
    }

    fn functions(&self) -> Vec<TwigCallable> {
        vec![
            TwigCallable::function("calls", Some("{closure}"))
                .rust("::twig_integration::findings::calls", Vec::new()),
            TwigCallable::function("next_value", Some("{closure}"))
                .rust("::twig_integration::findings::next_value", Vec::new()),
            TwigCallable::function("boom", Some("{closure}"))
                .rust("::twig_integration::findings::boom", Vec::new()),
            TwigCallable::function("fail", Some("{closure}"))
                .rust("::twig_integration::findings::fail", Vec::new()),
            TwigCallable::function(
                "from_runtime_array",
                Some("[Twig\\Tests\\EnvironmentTest_Runtime, fromRuntime]"),
            )
            .rust(
                "::twig_integration::findings::from_runtime",
                vec![Parameter::with_default("name", Attr::Str(b"bar".to_vec()))],
            ),
            TwigCallable::function(
                "from_runtime_string",
                Some("Twig\\Tests\\EnvironmentTest_Runtime::fromRuntime"),
            )
            .rust(
                "::twig_integration::findings::from_runtime",
                vec![Parameter::with_default("name", Attr::Str(b"bar".to_vec()))],
            ),
            TwigCallable::function("evil", Some("{closure}")).rust(
                "::twig_integration::findings::evil",
                vec![Parameter::required("v")],
            ),
            TwigCallable::function("array_access", Some("{closure}"))
                .rust("::twig_integration::findings::array_access", Vec::new()),
            TwigCallable::function("countable_array_access", Some("{closure}")).rust(
                "::twig_integration::findings::countable_array_access",
                Vec::new(),
            ),
            TwigCallable::function("log_iterator", Some("{closure}")).rust(
                "::twig_integration::findings::log_iterator",
                vec![Parameter::with_default("infinite", Attr::Bool(false))],
            ),
            TwigCallable::function("releasing_item", Some("{closure}"))
                .rust("::twig_integration::findings::releasing_item", Vec::new()),
            TwigCallable::function("is_released", Some("{closure}"))
                .rust("::twig_integration::findings::is_released", Vec::new()),
            TwigCallable::function("log_body", Some("{closure}")).rust(
                "::twig_integration::findings::log_body",
                vec![Parameter::required("it"), Parameter::required("text")],
            ),
            TwigCallable::function("iterator_log", Some("{closure}")).rust(
                "::twig_integration::findings::iterator_log",
                vec![Parameter::required("it")],
            ),
            // the node compile tests (`src/node_compile.rs`)
            nc_function("nc_anonymous", CLOSURE, "anonymous", vec![req("s")]),
            nc_function("nc_dummy", "Twig\\Tests\\nc_dummy", "dummy", vec![var("a")]),
            nc_function(
                "nc_dummy_closure",
                "Twig\\Tests\\nc_dummy",
                "dummy",
                vec![var("a")],
            ),
            nc_function(
                "nc_dummy_env",
                "Twig\\Tests\\nc_dummy_env",
                "dummy_env",
                vec![req("env"), var("a")],
            )
            .needs_environment(),
            nc_function(
                "nc_dummy_ctx",
                "Twig\\Tests\\nc_dummy_ctx",
                "dummy_ctx",
                vec![req("context"), var("a")],
            )
            .needs_context(),
            nc_function(
                "nc_dummy_env_ctx",
                "Twig\\Tests\\nc_dummy_env_ctx",
                "dummy_env_ctx",
                vec![req("env"), req("context"), var("a")],
            )
            .needs_environment()
            .needs_context(),
            nc_function(
                "nc_barbar",
                "Twig\\Tests\\nc_function_barbar",
                "function_barbar",
                vec![null("arg1"), null("arg2"), Parameter::array_default("args")],
            )
            .variadic(),
            nc_function("nc_object", CLOSURE, "object", Vec::new()),
            nc_function("nc_test_log", CLOSURE, "test_log", Vec::new()),
        ]
    }

    fn filters(&self) -> Vec<TwigCallable> {
        vec![
            TwigCallable::filter("evil", Some("{closure}")).rust(
                "::twig_integration::findings::evil",
                vec![Parameter::required("v")],
            ),
            // the node compile tests (`src/node_compile.rs`)
            nc_filter("nc_anonymous", CLOSURE, "anonymous", vec![req("s")]),
            nc_filter(
                "nc_env",
                "Twig\\Tests\\nc_filter_env",
                "filter_env",
                vec![
                    req("env"),
                    req("string"),
                    Parameter::with_default("arg", Attr::Str(b"none".to_vec())),
                ],
            )
            .needs_environment(),
            nc_filter(
                "nc_env_closure",
                "Twig\\Tests\\nc_filter_env",
                "filter_env",
                vec![
                    req("env"),
                    req("string"),
                    Parameter::with_default("arg", Attr::Str(b"none".to_vec())),
                ],
            )
            .needs_environment(),
            nc_filter(
                "nc_barbar",
                "Twig\\Tests\\nc_filter_barbar",
                "filter_barbar",
                vec![
                    req("context"),
                    req("string"),
                    null("arg1"),
                    null("arg2"),
                    Parameter::array_default("args"),
                ],
            )
            .needs_context()
            .variadic(),
            nc_filter(
                "nc_sandbox",
                "Twig\\Tests\\nc_filter_sandbox",
                "filter_sandbox",
                vec![req("isSandboxed"), req("string")],
            )
            .needs_is_sandboxed(),
            nc_filter(
                "nc_all",
                "Twig\\Tests\\nc_filter_all",
                "filter_all",
                vec![
                    req("charset"),
                    req("env"),
                    req("context"),
                    req("isSandboxed"),
                    req("string"),
                ],
            )
            .needs_charset()
            .needs_environment()
            .needs_context()
            .needs_is_sandboxed(),
            nc_filter(
                "nc_static",
                "Twig\\Tests\\NodeCompileExtension::staticMethod",
                "static_method",
                vec![req("string")],
            ),
            nc_filter(
                "nc_object",
                "[Twig\\Tests\\NodeCompileExtension, objectMethod]",
                "object_method",
                vec![req("string")],
            ),
            nc_filter("nc_foobar", CLOSURE, "foobar", vec![req("s")]),
            nc_filter(
                "nc_magic",
                "Twig\\Tests\\NodeCompileMagic::magicStaticCall",
                "magic_static_call",
                Vec::new(),
            ),
        ]
    }

    fn tests(&self) -> Vec<TwigCallable> {
        vec![
            TwigCallable::test("nc_anonymous", Some(CLOSURE))
                .rust(&nc_path("test_anonymous"), vec![req("s"), req("arg")]),
            TwigCallable::test("nc_barbar", Some("Twig\\Tests\\nc_test_barbar"))
                .rust(
                    &nc_path("test_barbar"),
                    vec![
                        req("string"),
                        null("arg1"),
                        null("arg2"),
                        Parameter::array_default("args"),
                    ],
                )
                .variadic(),
        ]
    }

    fn node_visitors(&self) -> Vec<Box<dyn NodeVisitor>> {
        vec![Box::new(LegacyNodesVisitor)]
    }
}

/// Wraps the print expressions of the `legacy_*` templates in a legacy
/// node, after the core visitors (priority 10).
struct LegacyNodesVisitor;

impl NodeVisitor for LegacyNodesVisitor {
    fn enter_node(&mut self, node: Node, _env: &Environment) -> Result<Node, Error> {
        Ok(node)
    }

    fn leave_node(&mut self, node: Node, env: &Environment) -> Result<Option<Node>, Error> {
        if !node.is(NodeClass::PrintNode) {
            return Ok(Some(node));
        }
        let name = node.template_name().unwrap_or_default();
        let expr = node.get_node("expr")?;
        let line = node.line();
        if name == "PrintTest/4" {
            // PrintTest's case 4: a method call that yields
            expr.set_attr("is_generator", true);
            return Ok(Some(node));
        }
        if name.starts_with("late_escape") {
            // new PrintNode(new $class($node->getNode('expr'), $filter,
            //     new Nodes([new ConstantExpression('html', 1)]), 1), 1)
            let escape = env
                .filter(b"escape")?
                .ok_or_else(|| Error::logic("Call to a member function getNodeClass() on null"))?;
            let class = escape.get_node_class();
            let arguments = Node::list(vec![constant("html", 1)], 0);
            return Ok(Some(print(filter(class, expr, escape, arguments, 1)?, 1)));
        }
        let wrapped = if name.starts_with("legacy_conditional") {
            conditional_expression(expr.clone(), expr, constant("no", line), line)
        } else if name.starts_with("legacy_null_coalesce") {
            null_coalesce_expression(expr, constant("fallback", line), line)?
        } else {
            return Ok(Some(node));
        };
        Ok(Some(print(wrapped, line)))
    }

    fn priority(&self) -> i64 {
        10
    }
}
