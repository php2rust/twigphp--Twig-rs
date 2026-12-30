//! A template is freed with its environment. PHP frees the cycles of a
//! `Template` (its `$blocks` hold `[$this, ...]`, its macro namespace holds
//! the template) with the garbage collector; here a template must not hold
//! itself, or each environment of a long-running server leaks its
//! templates. The templates are sets of `tests/data/findings_templates.json`.
//!
//! Upstream: none

use std::rc::Rc;

use php2rs_compatibility_tools::value::PhpArray;

use crate::findings_test::{environment, sets};

/// Renders `name` of the set, drops the environment and tells how many
/// owners the template still has.
fn owners_after_drop(set_name: &str, name: &str) -> usize {
    let set = sets()
        .into_iter()
        .find(|s| s["name"] == set_name)
        .unwrap_or_else(|| panic!("no set {set_name}"));
    let twig = environment(&set);
    let template = twig.load_template(name.as_bytes(), None).unwrap();
    template.render(&twig, PhpArray::new()).unwrap();
    let released = Rc::downgrade(&template);
    drop(template);
    drop(twig);
    released.strong_count()
}

#[test]
fn a_template_with_blocks_is_freed() {
    assert_eq!(owners_after_drop("wrapper_blocks", "index"), 0);
}

#[test]
fn a_template_with_the_blocks_of_a_trait_is_freed() {
    assert_eq!(owners_after_drop("wrapper_blocks", "index_with_use"), 0);
}

#[test]
fn a_template_with_a_parent_is_freed() {
    assert_eq!(owners_after_drop("wrapper_blocks", "index_with_extends"), 0);
}

#[test]
fn a_template_that_imports_its_own_macros_is_freed() {
    assert_eq!(owners_after_drop("macro_case_mismatch", "index"), 0);
}

#[test]
fn a_template_that_calls_its_own_macros_is_freed() {
    assert_eq!(owners_after_drop("macro_from_body_row", "index"), 0);
}
