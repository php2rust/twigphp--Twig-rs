//! Port of `Cva`, the Class Variant Authority resolver that `html_cva()`
//! returns: base classes, variants by recipe, compound variants and
//! default variants.
//!
//! A `Cva` is a PHP object (`php2rs_compatibility_tools::value::PhpObject`): templates call its
//! one public method, `apply()`, with PHP's coercive typing of its
//! parameters.
//!
//! Upstream: twig/html-extra Cva.php

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, PhpString, Thrown, Value};
use twig::Error;

use crate::html_attr::to_thrown;
use crate::php::{self, spread, to_array};

/// `Cva::class`.
pub const CVA: &str = "Twig\\Extra\\Html\\Cva";

/// `Cva`.
#[derive(Debug, Clone, Default)]
pub struct Cva {
    base: PhpArray,
    variants: PhpArray,
    compound_variants: PhpArray,
    default_variants: PhpArray,
}

/// The PCRE `\s` characters (`preg_split('#\s+#', ...)`).
const fn is_space(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r')
}

/// `$array[$key] ?? []` on an array value; `isset()` on an array offset
/// cannot take an array or an object.
fn lookup(array: &Value, key: &Value) -> Result<Value, Error> {
    let Value::Array(array) = array else {
        return Ok(Value::Array(PhpArray::new()));
    };
    let Some(key) = Key::from_value(key) else {
        return Err(Error::exception(
            "TypeError",
            format!(
                "Cannot access offset of type {} in isset or empty",
                key.debug_type()
            ),
        ));
    };
    Ok(match array.get(&key) {
        Some(Value::Null) | None => Value::Array(PhpArray::new()),
        Some(v) => v.clone(),
    })
}

/// `toVariantName($value)`: a boolean's name, `''` for null.
fn to_variant_name(value: &Value) -> Value {
    match value {
        Value::Bool(true) => Value::from("true"),
        Value::Bool(false) => Value::from("false"),
        Value::Null => Value::from(""),
        other => other.clone(),
    }
}

/// `toList($value)`: an array as it is, any other value but null as its
/// one item (an object is not cast to its properties).
fn to_list(value: &Value) -> PhpArray {
    match value {
        Value::Null => PhpArray::new(),
        Value::Array(array) => array.clone(),
        other => PhpArray::list([other.clone()]),
    }
}

/// `isset($array[$key])`.
fn isset(array: &PhpArray, key: &Key) -> bool {
    !matches!(array.get(key), None | Some(Value::Null))
}

impl Cva {
    /// `new Cva($base, $variants, $compoundVariants, $defaultVariants)`;
    /// `$base` is a string or a list. A variant that is not an array is
    /// left out.
    #[must_use]
    pub fn new(
        base: &Value,
        mut variants: PhpArray,
        compound_variants: PhpArray,
        default_variants: PhpArray,
    ) -> Self {
        let others: Vec<Key> = variants
            .iter()
            .filter(|(_, variant)| !matches!(variant, Value::Array(_)))
            .map(|(name, _)| name.clone())
            .collect();
        for name in others {
            variants.remove(&name);
        }
        Self {
            base: to_array(base),
            variants,
            compound_variants,
            default_variants,
        }
    }

    /// `apply($recipes, ...$additionalClasses)`: the classes, each once,
    /// separated by a space.
    ///
    /// # Errors
    ///
    /// PHP's `TypeError` for a recipe value or a compound variant of the
    /// wrong type.
    pub fn apply(
        &self,
        recipes: &PhpArray,
        additional_classes: &[Option<Vec<u8>>],
    ) -> Result<Vec<u8>, Error> {
        let mut classes = Value::Array(self.base.clone());

        // Resolve recipes against variants
        for (name, value) in recipes.iter() {
            let variant = self.variants.get(name).cloned().unwrap_or(Value::Null);
            let recipe_classes = lookup(&variant, &to_variant_name(value))?;
            classes = Value::Array(spread(&[
                &classes,
                &Value::Array(to_list(&recipe_classes)),
            ])?);
        }

        // Resolve compound variants; compounds that already matched must
        // keep their precedence relative to defaults
        let mut default_dependent = Value::Array(PhpArray::new());
        for compound in self.compound_variants.values() {
            let Some((compound_classes, uses_default)) =
                self.resolve_compound_variant(compound, recipes)?
            else {
                continue;
            };
            let target = if uses_default {
                &mut default_dependent
            } else {
                &mut classes
            };
            *target = Value::Array(spread(&[target, &Value::Array(compound_classes)])?);
        }

        // Apply default variants if specific recipes aren't provided
        for (name, value) in self.default_variants.iter() {
            if !isset(recipes, name) {
                let variant = self.variants.get(name).cloned().unwrap_or(Value::Null);
                let variant_classes = lookup(&variant, &to_variant_name(value))?;
                classes = Value::Array(spread(&[
                    &classes,
                    &Value::Array(to_list(&variant_classes)),
                ])?);
            }
        }
        let additional = PhpArray::list(additional_classes.iter().map(|c| {
            c.as_ref()
                .map_or(Value::Null, |c| Value::String(PhpString::from(c.clone())))
        }));
        let Value::Array(classes) = Value::Array(spread(&[
            &classes,
            &default_dependent,
            &Value::Array(additional),
        ])?) else {
            return Ok(Vec::new());
        };

        let strings: Vec<&Value> = classes
            .values()
            .filter(|v| matches!(v, Value::String(_)))
            .collect();
        let joined = php::implode(b" ", strings)?;
        let split: Vec<Vec<u8>> = joined
            .split(|&b| is_space(b))
            .filter(|s| !s.is_empty())
            .map(<[u8]>::to_vec)
            .collect();

        Ok(php::unique(split).join(&b' '))
    }

    /// `resolveCompoundVariant()`: the matching classes and whether the
    /// match used a default.
    fn resolve_compound_variant(
        &self,
        compound: &Value,
        recipes: &PhpArray,
    ) -> Result<Option<(PhpArray, bool)>, Error> {
        let Value::Array(compound) = compound else {
            return Err(php::type_error(
                "Twig\\Extra\\Html\\Cva::resolveCompoundVariant",
                1,
                Some("compound"),
                "array",
                compound,
            ));
        };
        let mut uses_default = false;
        for (name, values) in compound.iter() {
            if name.as_str().is_some_and(|n| n.as_bytes() == b"class") {
                continue;
            }
            let given = isset(recipes, name);
            let source = if given {
                recipes
            } else {
                &self.default_variants
            };
            let Some(recipe) = source.get(name).filter(|v| !matches!(v, Value::Null)) else {
                return Ok(None);
            };
            if !to_list(values).values().any(|v| v.identical(recipe)) {
                return Ok(None);
            }
            uses_default |= !given;
        }

        let classes = to_list(compound.get(&Key::from("class")).unwrap_or(&Value::Null));
        Ok(Some((classes, uses_default)))
    }

    /// `apply()` as templates call it: the arguments in PHP's coercive
    /// typing mode.
    fn apply_method(&self, arguments: &[Value]) -> Result<Value, Error> {
        const METHOD: &str = "Twig\\Extra\\Html\\Cva::apply";
        let Some(recipes) = arguments.first() else {
            return Err(Error::exception(
                "ArgumentCountError",
                format!(
                    "Too few arguments to function {METHOD}(), 0 passed and exactly 1 expected"
                ),
            ));
        };
        let Value::Array(recipes) = recipes else {
            return Err(php::type_error(
                METHOD,
                1,
                Some("recipes"),
                "array",
                recipes,
            ));
        };
        let mut additional = Vec::with_capacity(arguments.len().saturating_sub(1));
        for (i, class) in arguments.iter().enumerate().skip(1) {
            if matches!(class, Value::Null) {
                additional.push(None);
                continue;
            }
            let Some(class) = php::string_parameter(class) else {
                return Err(php::type_error(METHOD, i + 1, None, "?string", class));
            };
            additional.push(Some(class));
        }
        Ok(Value::String(PhpString::from(
            self.apply(recipes, &additional)?,
        )))
    }
}

impl PhpObject for Cva {
    fn class(&self) -> &str {
        CVA
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        ["__construct", "apply"].map(str::to_owned).to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        name.eq_ignore_ascii_case("apply")
            .then(|| self.apply_method(arguments).map_err(|e| to_thrown(&e)))
    }
}
