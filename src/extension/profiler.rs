//! Port of Twig\Extension\ProfilerExtension.php: the profiles a
//! rendering enters and leaves, added under the profile given to the
//! extension.
//!
//! A subclass (symfony/twig-bridge's `ProfilerExtension`, which also times
//! the profiles with a stopwatch) is an extension of its own name that
//! keeps a [`ProfilerExtension`] and gives its hooks
//! ([`Extension::profiler`]); its node visitor is
//! [`ProfilerNodeVisitor::new`] of its name (`static::class`).
//!
//! Upstream: twig/twig src/Extension/ProfilerExtension.php

use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;

use super::Extension;
use crate::node_visitor::NodeVisitor;
use crate::profiler::Profile;
use crate::profiler::node_visitor::ProfilerNodeVisitor;

/// What a template's profile nodes call on the extension:
/// `$extension->enter($profile)` and `$extension->leave($profile)`.
pub trait ProfilerHooks {
    /// `enter($profile)`.
    fn enter(&self, profile: &Rc<Profile>);

    /// `leave($profile)`.
    fn leave(&self, profile: &Rc<Profile>);
}

/// `Twig\Extension\ProfilerExtension`.
pub struct ProfilerExtension {
    /// `$actives`: the profile given, then the profiles entered, the
    /// innermost first.
    actives: RefCell<Vec<Rc<Profile>>>,
}

impl ProfilerExtension {
    /// `Twig\Extension\ProfilerExtension`.
    pub const CLASS: &str = "Twig\\Extension\\ProfilerExtension";

    /// `new ProfilerExtension($profile)`.
    #[must_use]
    pub fn new(profile: Rc<Profile>) -> Self {
        Self {
            actives: RefCell::new(vec![profile]),
        }
    }
}

impl ProfilerHooks for ProfilerExtension {
    /// `$this->actives[0]->addProfile($profile)`, then `$profile` is the
    /// innermost active one.
    fn enter(&self, profile: &Rc<Profile>) {
        let mut actives = self.actives.borrow_mut();
        if let Some(active) = actives.first() {
            active.add_profile(Rc::clone(profile));
        }
        actives.insert(0, Rc::clone(profile));
    }

    /// `$profile->leave()`; the innermost active profile is left; when
    /// only the first one remains, it is left too.
    fn leave(&self, profile: &Rc<Profile>) {
        profile.leave();
        let mut actives = self.actives.borrow_mut();
        if !actives.is_empty() {
            actives.remove(0);
        }
        if actives.len() == 1 {
            actives[0].leave();
        }
    }
}

impl Extension for ProfilerExtension {
    fn name(&self) -> &'static str {
        Self::CLASS
    }

    fn node_visitors(&self) -> Vec<Box<dyn NodeVisitor>> {
        vec![Box::new(ProfilerNodeVisitor::new(Self::CLASS))]
    }

    fn profiler(&self) -> Option<&dyn ProfilerHooks> {
        Some(self)
    }

    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }
}
