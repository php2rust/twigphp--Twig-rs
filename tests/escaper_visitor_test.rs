//! NodeVisitor/EscaperTest.php: the escaping strategy of templates that
//! are parsed inside an `autoescape` tag, or after a template that did not
//! compile. PHP renders the templates; here the generated Rust is checked
//! for the call of the escaper runtime. The rendered tests are in
//! `tests/integration/tests/escaper_node_visitor_test.rs`.
//!
//! Upstream: twig/twig tests/NodeVisitor/EscaperTest.php

use std::rc::Rc;

use twig::compiler::core_callable;
use twig::extension::Extension;
use twig::node::statement;
use twig::node_visitor::NodeVisitor;
use twig::parser::{EndTest, Parser};
use twig::token::{Token, TokenType};
use twig::token_parser::{TokenParser, line_of};
use twig::{Autoescape, Environment, EnvironmentOptions, Error, Node, NodeClass, Source};

fn environment(autoescape: Autoescape, extension: TestExtension) -> Environment {
    Environment::with_options(
        vec![Rc::new(extension)],
        EnvironmentOptions {
            autoescape,
            ..EnvironmentOptions::default()
        },
    )
    .unwrap()
}

fn html() -> Autoescape {
    Autoescape::Strategy(b"html".to_vec())
}

fn compile(env: &Environment, name: &str, code: &str) -> Result<String, Error> {
    env.compile_source(Source::new(code, name))
}

/// The compiled code calls the escaper runtime.
fn escapes(code: &str) -> bool {
    let (escaper, _) = core_callable(r"Twig\Runtime\EscaperRuntime::escape")
        .expect("the escaper is a core callable");
    code.contains(escaper)
}

/// The tags and the visitor of the tests.
struct TestExtension;

impl Extension for TestExtension {
    fn name(&self) -> &'static str {
        "Twig\\Tests\\NodeVisitor\\EscaperTestExtension"
    }

    fn token_parsers(&self) -> Vec<Rc<dyn TokenParser>> {
        vec![Rc::new(EmbeddedTokenParser), Rc::new(LoadOtherTokenParser)]
    }

    fn node_visitors(&self) -> Vec<Box<dyn NodeVisitor>> {
        vec![Box::new(FailingVisitor)]
    }
}

/// `{% embedded %}...{% endembedded %}`: a tag that embeds a template.
struct EmbeddedTokenParser;

impl TokenParser for EmbeddedTokenParser {
    fn parse(&self, parser: &mut Parser<'_>, token: &Token) -> Result<Node, Error> {
        parser.stream_mut().expect(TokenType::BlockEnd)?;
        let end = EndTest::new("embedded", |token| token.test_name(b"endembedded"));
        let module = parser.parse_embedded(end, true)?;
        parser.embed_template(module.clone());
        parser.stream_mut().expect(TokenType::BlockEnd)?;
        let name = module.template_name().unwrap_or_default();
        let index = module.attr("index").and_then(|a| a.as_int()).unwrap();
        Ok(statement::embed(
            name.as_bytes(),
            index,
            None,
            false,
            false,
            line_of(token),
        ))
    }

    fn tag(&self) -> &'static str {
        "embedded"
    }
}

/// `{% load_other %}`: compiles another template while this one is parsed.
struct LoadOtherTokenParser;

impl TokenParser for LoadOtherTokenParser {
    fn parse(&self, parser: &mut Parser<'_>, token: &Token) -> Result<Node, Error> {
        parser.stream_mut().expect(TokenType::BlockEnd)?;
        let other = compile(parser.environment(), "other", "{{ foo }}")?;
        assert!(escapes(&other));
        Ok(Node::nodes(Vec::new(), line_of(token)))
    }

    fn tag(&self) -> &'static str {
        "load_other"
    }
}

/// Fails on the text `failing`, after the escaper has seen the
/// `autoescape` tag around it. Upstream's filter fails in its
/// `is_safe_callback`, which cannot fail in Rust.
struct FailingVisitor;

impl NodeVisitor for FailingVisitor {
    fn enter_node(&mut self, node: Node, _: &Environment) -> Result<Node, Error> {
        let failing = node.is(NodeClass::TextNode)
            && node
                .attr("data")
                .is_some_and(|data| data.as_bytes() == Some(b"failing"));
        if failing {
            return Err(Error::exception(
                "LogicException",
                "Unable to compute the safety of the filter.",
            ));
        }
        Ok(node)
    }

    fn leave_node(&mut self, node: Node, _: &Environment) -> Result<Option<Node>, Error> {
        Ok(Some(node))
    }

    fn priority(&self) -> i64 {
        0
    }
}

#[test]
fn testCompilationErrorInsideAnAutoescapeTagDoesNotAffectTheNextTemplate() {
    let env = environment(Autoescape::Name, TestExtension);

    compile(
        &env,
        "broken.html",
        "{% autoescape false %}{{ foo|nl2br }}failing{% endautoescape %}",
    )
    .expect_err("Compiling the template should fail.");

    assert!(!escapes(&compile(&env, "index.txt", "{{ foo }}").unwrap()));
    assert!(escapes(&compile(&env, "index.html", "{{ foo }}").unwrap()));
}

#[test]
fn testTemplatesEmbeddedByAnotherTagUseTheStrategyOfTheEnclosingAutoescapeTag() {
    let env = environment(html(), TestExtension);

    let code = compile(
        &env,
        "index",
        "{% autoescape 'css' %}{% embedded %}{{ foo }}{% endembedded %}{% endautoescape %}",
    )
    .unwrap();

    let (before, _) = code
        .split_once(
            core_callable(r"Twig\Runtime\EscaperRuntime::escape")
                .unwrap()
                .0,
        )
        .expect("a call of the escaper");
    let arguments = before.rsplit("let mut").next().unwrap();
    assert!(
        arguments.contains("css") && !arguments.contains("html"),
        "{arguments}"
    );
}

#[test]
fn testTemplatesCompiledWhileParsingAnAutoescapeTagKeepTheirOwnStrategy() {
    let env = environment(html(), TestExtension);

    let code = compile(
        &env,
        "index",
        "{% autoescape false %}{% load_other %}{{ foo }}{% endautoescape %}",
    )
    .unwrap();

    assert!(!escapes(&code));
    assert!(escapes(&compile(&env, "other", "{{ foo }}").unwrap()));
}

#[test]
fn testSyntaxErrorInsideAnEmbedTagDoesNotAffectTheNextTemplate() {
    let env = environment(html(), TestExtension);

    let error = compile(
        &env,
        "broken",
        "{% autoescape false %}{% embed 'layout' %}{% block content %}{{ foo( }}{% endblock %}{% endembed %}{% endautoescape %}",
    )
    .expect_err("Compiling the template should fail.");
    assert_eq!(error.kind(), twig::ErrorKind::Syntax);

    let code = compile(
        &env,
        "index",
        "{% embed 'layout' %}{% block content %}{{ foo }}{% endblock %}{% endembed %}",
    )
    .unwrap();
    assert!(escapes(&code));
}
