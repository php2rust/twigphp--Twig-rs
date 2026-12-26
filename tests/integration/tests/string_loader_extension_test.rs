//! Extension/StringLoaderExtensionTest.php at twig/twig 8e37d923b298a6a82023b741ec49db46bf443689.
//! Names and assertions are PHPUnit's. Templates are compiled ahead of
//! time (decision T035), so the string is one the `string_loader_include`
//! findings set compiles; PHP renders the same set
//! (`tests/data/findings.json`). `templateFromString()` gets the call of
//! that set's `index` template, which supplies the environment.
//!
//! Upstream: twig/twig tests/Extension/StringLoaderExtensionTest.php

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value, ops};
use twig::runtime::{Call, core, string_loader};

use crate::findings_test::{environment, sets};

#[test]
fn testIncludeWithTemplateStringAndNoSandbox() {
    let set = sets()
        .into_iter()
        .find(|s| s["name"] == "string_loader_include")
        .expect("the string_loader_include set");
    let twig = environment(&set);
    let index = twig
        .load(b"index")
        .and_then(|t| t.unwrap_template(&twig))
        .unwrap();
    let context = PhpArray::new();
    let call = Call {
        env: &twig,
        template: &index,
        context: &context,
        line: 1,
    };

    let template =
        string_loader::template_from_string(&call, vec![Value::from("something")]).unwrap();
    let included = core::include_template(
        &twig,
        &PhpArray::new(),
        &template,
        &Value::Array(PhpArray::new()),
        true,
        false,
    )
    .unwrap();
    assert_eq!(
        PhpString::from("something"),
        ops::to_string(&included).unwrap()
    );
}
