//! Tests/CvaTest.php at twig/html-extra 7147611979df81edb78baf7d003860b72e335c3f.
//! Names and assertions are PHPUnit's. The data providers' cases come
//! from the recording (`data/html_extra.json`, "cva" and
//! `cva_additional`), with what `Cva::apply()` returned in PHP, which the
//! recorder checks against the case's expected value.
//!
//! Upstream: twig/html-extra Tests/CvaTest.php

use php2rs_compatibility_tools::value::object::{ArrayObject, GenericObject};
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use twig_html_extra::{Cva, php};

use crate::{array_of, bytes, data, text, value};

fn array(value: Option<&Value>) -> PhpArray {
    value.cloned().map_or_else(PhpArray::new, array_of)
}

fn string(s: &str) -> Value {
    Value::from(s)
}

fn map(pairs: &[(&str, Value)]) -> Value {
    let mut array = PhpArray::new();
    for (k, v) in pairs {
        array.insert(*k, v.clone());
    }
    Value::Array(array)
}

fn list(values: &[&str]) -> Value {
    Value::Array(PhpArray::list(values.iter().map(|v| Value::from(*v))))
}

fn some(classes: &[Option<&str>]) -> Vec<Option<Vec<u8>>> {
    classes
        .iter()
        .map(|c| c.map(|c| c.as_bytes().to_vec()))
        .collect()
}

#[test]
fn testRecipes() {
    let data = data();
    let cases = data["cva"].as_array().unwrap();
    assert_eq!(35, cases.len());
    for case in cases {
        let recipe = array_of(value(&case["recipe"]));
        let recipes = array_of(value(&case["recipes"]));
        let expected = text(&case["expected"]);
        assert_eq!(expected, text(&case["output"]), "PHP passes its own test");

        let base = recipe
            .get(&Key::from("base"))
            .cloned()
            .unwrap_or_else(|| string(""));
        let recipe_class = Cva::new(
            &base,
            array(recipe.get(&Key::from("variants"))),
            array(recipe.get(&Key::from("compounds"))),
            array(recipe.get(&Key::from("defaultVariants"))),
        );

        assert_eq!(
            expected.as_bytes(),
            recipe_class.apply(&recipes, &[]).unwrap(),
            "{}",
            case["name"]
        );
    }
}

fn recipe() -> Cva {
    Cva::new(
        &string("font-semibold border rounded"),
        array_of(map(&[
            (
                "colors",
                map(&[
                    ("primary", string("text-primary")),
                    ("secondary", string("text-secondary")),
                ]),
            ),
            (
                "sizes",
                map(&[
                    ("sm", string("text-sm")),
                    ("md", string("text-md")),
                    ("lg", string("text-lg")),
                ]),
            ),
        ])),
        PhpArray::list([map(&[
            ("colors", list(&["primary"])),
            ("sizes", list(&["sm"])),
            ("class", string("text-red-500")),
        ])]),
        PhpArray::new(),
    )
}

fn recipes() -> PhpArray {
    array_of(map(&[
        ("colors", string("primary")),
        ("sizes", string("sm")),
    ]))
}

#[test]
fn testApply() {
    let recipe = recipe();

    assert_eq!(
        b"font-semibold border rounded text-primary text-sm text-red-500".to_vec(),
        recipe.apply(&recipes(), &[]).unwrap()
    );
}

#[test]
fn testApplyWithNullString() {
    let recipe = recipe();

    assert_eq!(
        b"font-semibold border rounded text-primary text-sm text-red-500 flex justify-center"
            .to_vec(),
        recipe
            .apply(
                &recipes(),
                &some(&[Some("flex"), None, Some("justify-center")])
            )
            .unwrap()
    );
}

#[test]
fn testApplyWithNullRecipeValue() {
    let recipe = Cva::new(
        &string("font-semibold"),
        array_of(map(&[
            ("colors", map(&[("primary", string("text-primary"))])),
            ("sizes", map(&[("sm", string("text-sm"))])),
        ])),
        PhpArray::new(),
        array_of(map(&[("sizes", string("sm"))])),
    );

    let recipes = array_of(map(&[("colors", Value::Null), ("sizes", Value::Null)]));
    assert_eq!(
        b"font-semibold text-sm".to_vec(),
        recipe.apply(&recipes, &[]).unwrap()
    );
}

#[test]
fn testApplySameRecipesAgain() {
    let create_recipe = || {
        Cva::new(
            &string("font-semibold  border\nrounded border"),
            array_of(map(&[(
                "colors",
                map(&[
                    ("primary", string("text-primary")),
                    ("secondary", string("text-secondary")),
                ]),
            )])),
            PhpArray::new(),
            PhpArray::new(),
        )
    };
    let recipe = create_recipe();
    let apply = |recipe: &Cva, color: &str| {
        let recipes = array_of(map(&[("colors", string(color))]));
        String::from_utf8(recipe.apply(&recipes, &[]).unwrap()).unwrap()
    };

    let primary = "font-semibold border rounded text-primary";
    assert_eq!(primary, apply(&recipe, "primary"));
    assert_eq!(
        "font-semibold border rounded text-secondary",
        apply(&recipe, "secondary")
    );
    assert_eq!(primary, apply(&recipe, "primary"));
    assert_eq!(primary, apply(&create_recipe(), "primary"));
}

/// `new Cva('base', ...)->apply($recipes)`.
fn apply_to_base(variants: Value, compounds: &[Value], defaults: &Value, recipes: Value) -> String {
    let cva = Cva::new(
        &string("base"),
        array_of(variants),
        PhpArray::list(compounds.iter().cloned()),
        array_of(defaults.clone()),
    );
    String::from_utf8(cva.apply(&array_of(recipes), &[]).unwrap()).unwrap()
}

#[test]
fn testObjectValuesDoNotExposeTheirProperties() {
    let Value::Array(properties) = map(&[("public", string("PUBLIC"))]) else {
        unreachable!()
    };
    let object = Value::new_object(GenericObject::new("class@anonymous", properties));
    let none = map(&[]);
    let c = |value: Value| map(&[("c", value)]);
    let p = |value: Value| c(map(&[("p", value)]));

    assert_eq!(
        "base",
        apply_to_base(p(object.clone()), &[], &none, c(string("p")))
    );
    let compound = map(&[("c", list(&["p"])), ("class", object.clone())]);
    assert_eq!(
        "base x",
        apply_to_base(p(string("x")), &[compound], &none, c(string("p")))
    );
    assert_eq!(
        "base",
        apply_to_base(p(object.clone()), &[], &c(string("p")), map(&[]))
    );
    let compound = map(&[("c", object), ("class", string("matched"))]);
    assert_eq!(
        "base",
        apply_to_base(map(&[]), &[compound], &none, c(string("PUBLIC")))
    );
}

/// Upstream renders `html_cva()` in a sandbox; the arguments reach `Cva`
/// as they are.
#[test]
fn testArrayAccessVariantsDoNotExposeTheirOffsets() {
    let bag = Value::new_object(ArrayObject::new(array_of(map(&[(
        "secret",
        string("SECRET"),
    )]))));
    let variants = map(&[("c", bag)]);
    let recipes = map(&[("c", string("secret"))]);

    assert_eq!(
        "base",
        apply_to_base(variants.clone(), &[], &map(&[]), recipes.clone())
    );
    assert_eq!("base", apply_to_base(variants, &[], &recipes, map(&[])));
}

/// The list of classes; PHP's cache of them has no visible effect.
#[test]
fn testApplyDoesNotCacheLongClassLists() {
    let apply = |base: &str| {
        apply_classes(&Cva::new(
            &string(base),
            PhpArray::new(),
            PhpArray::new(),
            PhpArray::new(),
        ))
    };

    assert_eq!("text-primary", apply(&"text-primary ".repeat(500)));
    assert_eq!(
        "font-semibold border",
        apply("font-semibold border font-semibold")
    );
}

fn apply_classes(cva: &Cva) -> String {
    String::from_utf8(cva.apply(&PhpArray::new(), &[]).unwrap()).unwrap()
}

#[test]
fn testAdditionalClasses() {
    let data = data();
    let cases = data["cva_additional"].as_array().unwrap();
    assert_eq!(5, cases.len());
    for case in cases {
        let base = value(&case["base"]);
        let additionals = value(&case["additionals"]);
        let expected = bytes(&case["expected"]);
        assert_eq!(expected, bytes(&case["output"]), "PHP passes its own test");

        let cva = Cva::new(&base, PhpArray::new(), PhpArray::new(), PhpArray::new());
        let output = if additionals.is_truthy() {
            let classes: Vec<Option<Vec<u8>>> = php::to_array(&additionals)
                .values()
                .map(|c| Some(php::string(c).unwrap()))
                .collect();
            cva.apply(&PhpArray::new(), &classes).unwrap()
        } else {
            cva.apply(&PhpArray::new(), &[]).unwrap()
        };

        assert_eq!(expected, output, "{}", case["name"]);
    }
}
