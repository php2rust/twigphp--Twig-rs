//! `ObjectDestructuringSetTest::testCompile` at twig/twig
//! 8e37d923b298a6a82023b741ec49db46bf443689. PHP compares the PHP source
//! each provider node compiles to; here templates that build the same
//! nodes render as real Twig renders them (the `ObjectDestructuringSetTest/` templates of the
//! `node_compile*` sets of `tests/data/findings_templates.json`).
//!
//! Upstream: twig/twig tests/Node/Expression/Binary/ObjectDestructuringSetTest.php

#[test]
fn testCompile() {
    super::assert_renders_as_in_php("ObjectDestructuringSetTest/");
}
