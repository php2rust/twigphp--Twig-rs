//! Port of Twig\Profiler\Profile.php: a node of a rendering's profile
//! (the root, a template, a block or a macro), with its start and end
//! times and the profiles it contains.
//!
//! The times are `microtime(true)`. PHP's `memory_get_usage()` and
//! `memory_get_peak_usage()` have no Rust counterpart (the Rust
//! allocator keeps no such counters): the memory figures are 0.
//!
//! Upstream: twig/twig src/Profiler/Profile.php

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::object::GenericObject;
use php2rs_compatibility_tools::value::serialize::{Classes, serialize, unserialize};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};

use crate::error::Error;
use crate::object::{Bound, list};

/// `starts` or `ends`: `wt` (wall time, `microtime(true)`), `mu` and
/// `pmu` (memory, 0 here).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Times {
    pub wt: f64,
    pub mu: i64,
    pub pmu: i64,
}

impl Times {
    /// `['wt' => microtime(true), 'mu' => memory_get_usage(), 'pmu' =>
    /// memory_get_peak_usage()]`.
    #[must_use]
    pub fn now() -> Self {
        let wt = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0.0, |d| d.as_secs_f64());
        Self { wt, mu: 0, pmu: 0 }
    }

    fn to_value(self) -> Value {
        let mut times = PhpArray::new();
        times.insert("wt", Value::Float(self.wt));
        times.insert("mu", Value::Int(self.mu));
        times.insert("pmu", Value::Int(self.pmu));
        Value::Array(times)
    }

    fn from_value(value: Option<&Value>) -> Option<Self> {
        let Some(Value::Array(times)) = value else {
            return None;
        };
        let number = |name: &str| match times.get(&Key::from(name)) {
            Some(Value::Float(f)) => Some(*f),
            #[expect(clippy::cast_precision_loss, reason = "PHP's int to float")]
            Some(Value::Int(i)) => Some(*i as f64),
            _ => None,
        };
        let int = |name: &str| match times.get(&Key::from(name)) {
            Some(Value::Int(i)) => *i,
            _ => 0,
        };
        Some(Self {
            wt: number("wt")?,
            mu: int("mu"),
            pmu: int("pmu"),
        })
    }
}

/// `Twig\Profiler\Profile`.
#[derive(Debug)]
pub struct Profile {
    template: Vec<u8>,
    kind: Vec<u8>,
    name: Vec<u8>,
    starts: Cell<Option<Times>>,
    ends: Cell<Option<Times>>,
    profiles: RefCell<Vec<Rc<Self>>>,
}

impl Profile {
    /// `Twig\Profiler\Profile`.
    pub const CLASS: &str = "Twig\\Profiler\\Profile";
    /// `Profile::ROOT`.
    pub const ROOT: &str = "ROOT";
    /// `Profile::BLOCK`.
    pub const BLOCK: &str = "block";
    /// `Profile::TEMPLATE`.
    pub const TEMPLATE: &str = "template";
    /// `Profile::MACRO`.
    pub const MACRO: &str = "macro";

    /// `new Profile($template, $type, $name)`: a name starting with
    /// `__internal_` is `INTERNAL`; the profile is entered.
    #[must_use]
    pub fn new(
        template: impl Into<Vec<u8>>,
        kind: impl Into<Vec<u8>>,
        name: impl Into<Vec<u8>>,
    ) -> Self {
        let name = name.into();
        let profile = Self {
            template: template.into(),
            kind: kind.into(),
            name: if name.starts_with(b"__internal_") {
                b"INTERNAL".to_vec()
            } else {
                name
            },
            starts: Cell::new(None),
            ends: Cell::new(None),
            profiles: RefCell::new(Vec::new()),
        };
        profile.enter();
        profile
    }

    /// `new Profile()`: the root profile, `main`.
    #[must_use]
    pub fn root() -> Self {
        Self::new("main", Self::ROOT, "main")
    }

    /// `getTemplate()`.
    #[must_use]
    pub fn template(&self) -> &[u8] {
        &self.template
    }

    /// `getType()`.
    #[must_use]
    pub fn kind(&self) -> &[u8] {
        &self.kind
    }

    /// `getName()`.
    #[must_use]
    pub fn name(&self) -> &[u8] {
        &self.name
    }

    /// `isRoot()`.
    #[must_use]
    pub fn is_root(&self) -> bool {
        self.kind == Self::ROOT.as_bytes()
    }

    /// `isTemplate()`.
    #[must_use]
    pub fn is_template(&self) -> bool {
        self.kind == Self::TEMPLATE.as_bytes()
    }

    /// `isBlock()`.
    #[must_use]
    pub fn is_block(&self) -> bool {
        self.kind == Self::BLOCK.as_bytes()
    }

    /// `isMacro()`.
    #[must_use]
    pub fn is_macro(&self) -> bool {
        self.kind == Self::MACRO.as_bytes()
    }

    /// `getProfiles()`, which `getIterator()` iterates.
    #[must_use]
    pub fn profiles(&self) -> Vec<Rc<Self>> {
        self.profiles.borrow().clone()
    }

    /// `addProfile($profile)`.
    pub fn add_profile(&self, profile: Rc<Self>) {
        self.profiles.borrow_mut().push(profile);
    }

    /// The `$profiles` property, as a test sets it by reflection.
    pub fn set_profiles(&self, profiles: Vec<Rc<Self>>) {
        *self.profiles.borrow_mut() = profiles;
    }

    /// The `$starts` and `$ends` properties, as a test sets them by
    /// reflection.
    pub fn set_times(&self, starts: Option<Times>, ends: Option<Times>) {
        self.starts.set(starts);
        self.ends.set(ends);
    }

    /// `getDuration()`: for the root with children, the sum of theirs.
    #[must_use]
    pub fn duration(&self) -> f64 {
        let profiles = self.profiles.borrow();
        if self.is_root() && !profiles.is_empty() {
            return profiles.iter().map(|p| p.duration()).sum();
        }
        match (self.ends.get(), self.starts.get()) {
            (Some(ends), Some(starts)) => ends.wt - starts.wt,
            _ => 0.0,
        }
    }

    /// `getStartTime()`.
    #[must_use]
    pub fn start_time(&self) -> f64 {
        self.starts.get().map_or(0.0, |t| t.wt)
    }

    /// `getEndTime()`.
    #[must_use]
    pub fn end_time(&self) -> f64 {
        self.ends.get().map_or(0.0, |t| t.wt)
    }

    /// `getMemoryUsage()`.
    #[must_use]
    pub const fn memory_usage(&self) -> i64 {
        match (self.ends.get(), self.starts.get()) {
            (Some(ends), Some(starts)) => ends.mu - starts.mu,
            _ => 0,
        }
    }

    /// `getPeakMemoryUsage()`.
    #[must_use]
    pub const fn peak_memory_usage(&self) -> i64 {
        match (self.ends.get(), self.starts.get()) {
            (Some(ends), Some(starts)) => ends.pmu - starts.pmu,
            _ => 0,
        }
    }

    /// `enter()`.
    pub fn enter(&self) {
        self.starts.set(Some(Times::now()));
    }

    /// `leave()`.
    pub fn leave(&self) {
        self.ends.set(Some(Times::now()));
    }

    /// `reset()`.
    pub fn reset(&self) {
        self.ends.set(None);
        self.profiles.borrow_mut().clear();
        self.enter();
    }

    /// `__serialize()`: template, name, type, starts, ends, profiles; the
    /// profiles as objects of their `__serialize()`.
    #[must_use]
    pub fn to_serialized(&self) -> PhpArray {
        let times =
            |t: Option<Times>| t.map_or_else(|| Value::Array(PhpArray::new()), Times::to_value);
        list([
            Value::String(PhpString::from(self.template.clone())),
            Value::String(PhpString::from(self.name.clone())),
            Value::String(PhpString::from(self.kind.clone())),
            times(self.starts.get()),
            times(self.ends.get()),
            Value::Array(list(self.profiles.borrow().iter().map(|p| {
                Value::new_object(GenericObject::new(Self::CLASS, p.to_serialized()))
            }))),
        ])
    }

    /// `serialize()` (`Serializable`): `serialize($this->__serialize())`.
    #[must_use]
    pub fn serialize(&self) -> PhpString {
        serialize(&Value::Array(self.to_serialized()))
    }

    /// `serialize($profile)`: the object, through `__serialize()`.
    #[must_use]
    pub fn serialize_object(&self) -> PhpString {
        serialize(&Value::new_object(GenericObject::new(
            Self::CLASS,
            self.to_serialized(),
        )))
    }

    /// `unserialize($data)` (`Serializable`): `__unserialize()` of the
    /// data unserialized with only `Profile` allowed; `None` where PHP
    /// throws (the data is not an array).
    #[must_use]
    pub fn unserialize(data: &[u8]) -> Option<Self> {
        match unserialize(data, &Self::allowed_classes(), &Registry::empty())? {
            Value::Array(data) => Some(Self::from_serialized(&data)),
            _ => None,
        }
    }

    /// `unserialize($data, ['allowed_classes' => [Profile::class]])` of
    /// [`Self::serialize_object`]'s output; `None` where it gives no
    /// profile.
    #[must_use]
    pub fn unserialize_object(data: &[u8]) -> Option<Self> {
        Self::from_object(&unserialize(
            data,
            &Self::allowed_classes(),
            &Registry::empty(),
        )?)
    }

    fn allowed_classes() -> Classes {
        let mut classes = Classes::new();
        classes.allow(Self::CLASS);
        classes
    }

    /// `__unserialize($data)`. A child that is not a profile (an object
    /// of a class that is not allowed) is left out.
    #[must_use]
    pub fn from_serialized(data: &PhpArray) -> Self {
        let text = |i: i64| match data.get(&Key::Int(i)) {
            Some(Value::String(s)) => s.as_bytes().to_vec(),
            _ => Vec::new(),
        };
        let profiles = match data.get(&Key::Int(5)) {
            Some(Value::Array(profiles)) => profiles
                .values()
                .filter_map(|p| Self::from_object(p).map(Rc::new))
                .collect(),
            _ => Vec::new(),
        };
        Self {
            template: text(0),
            name: text(1),
            kind: text(2),
            starts: Cell::new(Times::from_value(data.get(&Key::Int(3)))),
            ends: Cell::new(Times::from_value(data.get(&Key::Int(4)))),
            profiles: RefCell::new(profiles),
        }
    }

    /// A `Profile` object unserialized as its properties.
    fn from_object(value: &Value) -> Option<Self> {
        let object = value.as_object()?;
        if !object.class().eq_ignore_ascii_case(Self::CLASS) {
            return None;
        }
        Some(Self::from_serialized(&object.properties()))
    }
}

impl Default for Profile {
    fn default() -> Self {
        Self::root()
    }
}

impl Bound for Profile {
    fn call_method(
        self: Rc<Self>,
        name: &str,
        _arguments: &[Value],
    ) -> Option<Result<Value, Error>> {
        let bytes = |b: &[u8]| Value::String(PhpString::from(b));
        let value = match name.to_ascii_lowercase().as_str() {
            "gettemplate" => bytes(&self.template),
            "gettype" => bytes(&self.kind),
            "getname" => bytes(&self.name),
            "isroot" => Value::Bool(self.is_root()),
            "istemplate" => Value::Bool(self.is_template()),
            "isblock" => Value::Bool(self.is_block()),
            "ismacro" => Value::Bool(self.is_macro()),
            "getduration" => Value::Float(self.duration()),
            "getstarttime" => Value::Float(self.start_time()),
            "getendtime" => Value::Float(self.end_time()),
            "getmemoryusage" => Value::Int(self.memory_usage()),
            "getpeakmemoryusage" => Value::Int(self.peak_memory_usage()),
            "reset" => {
                self.reset();
                Value::Null
            }
            _ => return None,
        };
        Some(Ok(value))
    }

    fn methods(&self) -> Vec<String> {
        [
            "getTemplate",
            "getType",
            "getName",
            "isRoot",
            "isTemplate",
            "isBlock",
            "isMacro",
            "getDuration",
            "getStartTime",
            "getEndTime",
            "getMemoryUsage",
            "getPeakMemoryUsage",
            "reset",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect()
    }

    fn instance_of(&self, class: &str) -> bool {
        ["IteratorAggregate", "Traversable", "Serializable"]
            .iter()
            .any(|c| c.eq_ignore_ascii_case(class))
    }
}
