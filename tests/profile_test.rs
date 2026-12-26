//! ProfileTest.php at twig/twig 8e37d923b298a6a82023b741ec49db46bf443689.
//! Names and assertions are PHPUnit's; `new Profile($template, $type)`
//! takes the default name, `main`.
//!
//! Upstream: twig/twig tests/Profiler/ProfileTest.php

use std::rc::Rc;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use php2rs_compatibility_tools::value::object::GenericObject;
use php2rs_compatibility_tools::value::serialize::serialize;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use twig::profiler::Profile;

/// A PHP list.
fn list(values: impl IntoIterator<Item = Value>) -> PhpArray {
    (0_i64..).map(Key::Int).zip(values).collect()
}

/// `new Profile($template, $type)`.
fn profile(template: &str, kind: &str) -> Profile {
    Profile::new(template, kind, "main")
}

#[test]
fn testConstructor() {
    let profile = Profile::new("template", "type", "name");

    assert_eq!(profile.template(), b"template");
    assert_eq!(profile.kind(), b"type");
    assert_eq!(profile.name(), b"name");
}

#[test]
fn testIsRoot() {
    assert!(profile("template", Profile::ROOT).is_root());
    assert!(!profile("template", Profile::TEMPLATE).is_root());
}

#[test]
fn testIsTemplate() {
    assert!(profile("template", Profile::TEMPLATE).is_template());
    assert!(!profile("template", Profile::ROOT).is_template());
}

#[test]
fn testIsBlock() {
    assert!(profile("template", Profile::BLOCK).is_block());
    assert!(!profile("template", Profile::ROOT).is_block());
}

#[test]
fn testIsMacro() {
    assert!(profile("template", Profile::MACRO).is_macro());
    assert!(!profile("template", Profile::ROOT).is_macro());
}

#[test]
fn testGetAddProfile() {
    let profile = Profile::root();
    let a = Rc::new(Profile::root());
    let b = Rc::new(Profile::root());
    profile.add_profile(Rc::clone(&a));
    profile.add_profile(Rc::clone(&b));

    let profiles = profile.profiles();
    assert_eq!(profiles.len(), 2);
    assert!(Rc::ptr_eq(&profiles[0], &a));
    assert!(Rc::ptr_eq(&profiles[1], &b));
}

#[test]
fn testGetDuration() {
    let profile = Profile::root();
    thread::sleep(Duration::from_micros(1));
    profile.leave();

    assert!(
        profile.duration() > 0.0,
        "Expected duration > 0, got: {}",
        profile.duration()
    );
}

#[test]
fn testTimeAccessors() {
    let current = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("after the epoch")
        .as_secs_f64();
    let profile = Profile::root();

    assert!((current - profile.start_time()).abs() <= 1.0);
    assert_eq!(profile.end_time(), 0.0);
}

#[test]
#[expect(clippy::similar_names, reason = "PHPUnit's variable names")]
fn testSerialize() {
    let profile = Profile::new("template", "type", "name");
    let profile1 = Rc::new(Profile::new("template1", "type1", "name1"));
    profile.add_profile(Rc::clone(&profile1));
    profile.leave();
    profile1.leave();

    let profile2 = Profile::unserialize_object(&profile.serialize_object()).expect("a profile");
    let profiles = profile.profiles();
    assert_eq!(profiles.len(), 1);
    let profile3 = &profiles[0];

    assert_eq!(profile.template(), profile2.template());
    assert_eq!(profile.kind(), profile2.kind());
    assert_eq!(profile.name(), profile2.name());
    assert_eq!(profile.duration(), profile2.duration());

    assert_eq!(profile1.template(), profile3.template());
    assert_eq!(profile1.kind(), profile3.kind());
    assert_eq!(profile1.name(), profile3.name());

    // and through `Serializable` (`$profile->serialize()`)
    let profile4 = Profile::unserialize(&profile.serialize()).expect("a profile");
    assert_eq!(profile4.template(), b"template");
    assert_eq!(profile4.profiles()[0].name(), b"name1");
    assert_eq!(profile.duration(), profile4.duration());
}

/// An object of a class that is not allowed is an incomplete class: no
/// code of it runs (in Rust, none can), and it is no child profile.
#[test]
fn testUnserializeDoesNotInstantiateArbitraryClasses() {
    let probe = Value::new_object(GenericObject::new("ProfileTestProbe", PhpArray::new()));
    let payload = serialize(&Value::Array(list([
        Value::from("template"),
        Value::from("name"),
        Value::from(Profile::ROOT),
        Value::Array(PhpArray::new()),
        Value::Array(PhpArray::new()),
        Value::Array(list([probe])),
    ])));

    let profile = Profile::unserialize(&payload).expect("a profile");

    assert!(profile.profiles().is_empty());
    assert_eq!(profile.template(), b"template");
}

#[test]
fn testReset() {
    let profile = Profile::root();
    thread::sleep(Duration::from_micros(1));
    profile.leave();
    profile.reset();

    assert_eq!(profile.duration(), 0.0);
}
