//! Port of DependencyInjection/Configuration.php: the `twig_extra`
//! config tree.
//!
//! Upstream's `class_exists($class)` asks the autoloader whether an
//! extra package is installed; the port asks the container's class
//! registry (the classes a build knows), which the extension passes in.
//!
//! Twig source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: twig/extra-bundle DependencyInjection/Configuration.php

#![expect(
    clippy::disallowed_types,
    reason = "symfony-rs's ContainerBuilder shares its class registry (Arc)"
)]

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_config::definition::ConfigurationInterface;
use symfony_config::definition::builder::TreeBuilder;
use symfony_config::definition::exception::Error;
use symfony_dependency_injection::ClassRegistry;

use crate::Extensions;

/// `Configuration`.
pub struct Configuration {
    classes: Arc<ClassRegistry>,
}

impl Configuration {
    pub const CLASS: &'static str =
        "Twig\\Extra\\TwigExtraBundle\\DependencyInjection\\Configuration";

    /// `new Configuration()`, whose `class_exists()` asks `classes`.
    pub const fn new(classes: Arc<ClassRegistry>) -> Self {
        Self { classes }
    }

    /// `addCommonMarkConfiguration($rootNode)`: the full configuration
    /// from <https://commonmark.thephpleague.com/2.7/configuration>.
    fn add_common_mark_configuration(tree_builder: &TreeBuilder) -> Result<(), Error> {
        let markers = Value::Array(PhpArray::list(["-", "*", "+"].map(Value::from)));
        tree_builder
            .get_root_node()
            .children()
            .array_node("commonmark", None)?
            .ignore_extra_keys(false)
            .children()
            .array_node("renderer", None)?
            .info("Array of options for rendering HTML.")
            .children()
            .scalar_node("block_separator")?
            .end()
            .scalar_node("inner_separator")?
            .end()
            .scalar_node("soft_break")?
            .end()
            .end()
            .end()
            .enum_node("html_input")?
            .info("How to handle HTML input.")
            .values(["strip", "allow", "escape"].map(Value::from).to_vec())?
            .end()
            .boolean_node("allow_unsafe_links")?
            .info("Remove risky link and image URLs by setting this to false.")
            .default_true()?
            .end()
            .integer_node("max_nesting_level")?
            .info("The maximum nesting level for blocks.")
            .default_value(Value::Int(i64::MAX))?
            .end()
            .integer_node("max_delimiters_per_line")?
            .info("The maximum number of strong/emphasis delimiters per line.")
            .default_value(Value::Int(i64::MAX))?
            .end()
            .array_node("slug_normalizer", None)?
            .info("Array of options for configuring how URL-safe slugs are created.")
            .children()
            .variable_node("instance")?
            .end()
            .integer_node("max_length")?
            .default_value(Value::Int(255))?
            .end()
            .variable_node("unique")?
            .end()
            .end()
            .end()
            .array_node("commonmark", None)?
            .info("Array of options for configuring the CommonMark core extension.")
            .children()
            .boolean_node("enable_em")?
            .default_true()?
            .end()
            .boolean_node("enable_strong")?
            .default_true()?
            .end()
            .boolean_node("use_asterisk")?
            .default_true()?
            .end()
            .boolean_node("use_underscore")?
            .default_true()?
            .end()
            .array_node("unordered_list_markers", None)?
            .scalar_prototype()?
            .end()
            .default_value(markers)?
            .end()
            .end()
            .end()
            .end()
            .end();
        Ok(())
    }
}

impl ConfigurationInterface for Configuration {
    /// `getConfigTreeBuilder()`.
    fn get_config_tree_builder(&self) -> Result<TreeBuilder, Error> {
        let tree_builder = TreeBuilder::new("twig_extra")?;
        let root_node = tree_builder.get_root_node();

        for (name, class) in Extensions::get_classes() {
            let node = root_node.children().array_node(name, None)?;
            if self.classes.class(class).is_some() {
                node.can_be_disabled(None)?;
            } else {
                node.can_be_enabled(None)?;
            }
        }

        Self::add_common_mark_configuration(&tree_builder)?;

        Ok(tree_builder)
    }
}
