//! The filters, functions, tests, tags and node visitors added to the
//! environment itself (StagingExtension): the steps of
//! `oracle/recorders/twig_staging_extension.php`, against what PHP gave
//! (`data/staging_extension.json`).
//!
//! Upstream: none

use std::cell::Cell;
use std::rc::Rc;

use rstest::rstest;
use serde_json::Value as Json;
use twig::extension::staging::NodeVisitorFactory;
use twig::node::Node;
use twig::node_visitor::NodeVisitor;
use twig::source::Source;
use twig::token_parser::do_tag::DoTokenParser;
use twig::{Environment, Error, TwigCallable};

/// The recorded cases.
fn cases() -> Json {
    serde_json::from_str(include_str!("data/staging_extension.json")).unwrap()
}

/// Counts the nodes it enters.
struct CountingVisitor(Rc<Cell<i64>>);

impl NodeVisitor for CountingVisitor {
    fn enter_node(&mut self, node: Node, _env: &Environment) -> Result<Node, Error> {
        self.0.set(self.0.get() + 1);
        Ok(node)
    }

    fn leave_node(&mut self, node: Node, _env: &Environment) -> Result<Option<Node>, Error> {
        Ok(Some(node))
    }

    fn priority(&self) -> i64 {
        0
    }
}

/// `var_export()` of a callable name.
fn export(callable: Option<&str>) -> String {
    callable.map_or_else(|| "NULL".to_owned(), |c| format!("'{c}'"))
}

/// "Class: message".
fn error_text(e: &Error) -> String {
    format!("{}: {}", e.class(), String::from_utf8_lossy(e.message()))
}

/// What a lookup gives.
fn found(kind: &str, name: &str, callable: Option<Rc<TwigCallable>>) -> String {
    callable.map_or_else(
        || "missing".to_owned(),
        |c| format!("{kind} {name}: {}", export(c.callable())),
    )
}

/// The last 3 names, comma-separated.
fn last_three(names: &[Vec<u8>]) -> String {
    names[names.len().saturating_sub(3)..]
        .iter()
        .map(|n| String::from_utf8_lossy(n).into_owned())
        .collect::<Vec<_>>()
        .join(",")
}

/// Runs one recorded step.
fn step(env: &mut Environment, step: &[Json], visited: &Rc<Cell<i64>>) -> Result<String, Error> {
    let arg = |i: usize| step.get(i).and_then(Json::as_str).unwrap_or_default();
    let callable = |i: usize| step.get(i).and_then(Json::as_str);
    let ok = |()| "ok".to_owned();
    // Compiled templates call a Rust function, not the PHP callable.
    let rust = |c: TwigCallable| c.rust("custom::staged", Vec::new());
    match arg(0) {
        "add_filter" => env
            .add_filter(rust(TwigCallable::filter(arg(1), callable(2))))
            .map(ok),
        "add_function" => env
            .add_function(rust(TwigCallable::function(arg(1), callable(2))))
            .map(ok),
        "add_test" => env
            .add_test(rust(TwigCallable::test(arg(1), callable(2))))
            .map(ok),
        "add_token_parser" => env.add_token_parser(Rc::new(DoTokenParser)).map(ok),
        "add_node_visitor" => {
            let counter = Rc::clone(visited);
            let make: NodeVisitorFactory =
                Rc::new(move || Box::new(CountingVisitor(Rc::clone(&counter))));
            env.add_node_visitor(make).map(ok)
        }
        "filter" => Ok(found("filter", arg(1), env.filter(arg(1).as_bytes())?)),
        "function" => Ok(found("function", arg(1), env.function(arg(1).as_bytes())?)),
        "test" => Ok(found("test", arg(1), env.test(arg(1).as_bytes())?)),
        "tags" => Ok(format!("tags: {}", last_three(&env.token_parser_tags()))),
        "names" => {
            let names = env.filter_names();
            let upper = names.iter().position(|n| n == b"upper").unwrap();
            Ok(format!("filters: {} upper at {upper}", last_three(&names)))
        }
        "has_staging" => Ok(format!(
            "staging listed: {}",
            env.has_extension("Twig\\Extension\\StagingExtension")
        )),
        "compile" => env
            .compile_source(Source::new(arg(1), "index"))
            .map(|_| "ok".to_owned()),
        "visit" => {
            visited.set(0);
            env.parse_source(Source::new(arg(1), "index"))?;
            Ok(format!("visited: {}", visited.get()))
        }
        other => panic!("no step {other}"),
    }
}

#[rstest]
#[case::twig_filter("filter")]
#[case::twig_function("function")]
#[case::twig_test("test")]
#[case::missing_filter("missing_filter")]
#[case::duplicate_filter("duplicate_filter")]
#[case::duplicate_function("duplicate_function")]
#[case::duplicate_test("duplicate_test")]
#[case::duplicate_tag("duplicate_tag")]
#[case::tag("tag")]
#[case::override_filter("override")]
#[case::dynamic("dynamic")]
#[case::after_init_filter("after_init_filter")]
#[case::after_init_function("after_init_function")]
#[case::after_init_test("after_init_test")]
#[case::after_init_tag("after_init_tag")]
#[case::after_init_visitor("after_init_visitor")]
#[case::error_keeps_staging("error_keeps_staging")]
#[case::visitor("visitor")]
#[case::two_visitors("two_visitors")]
fn staging_extension(#[case] name: &str) {
    let cases = cases();
    let case = cases["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == name)
        .unwrap();
    let mut env = Environment::default();
    let visited = Rc::new(Cell::new(0));
    let got: Vec<String> = case["steps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| step(&mut env, s.as_array().unwrap(), &visited).unwrap_or_else(|e| error_text(&e)))
        .collect();
    let expected: Vec<String> = case["results"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r.as_str().unwrap().to_owned())
        .collect();
    assert_eq!(expected, got);
}
