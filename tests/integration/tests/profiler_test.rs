//! Renderings with `ProfilerExtension`, against real Twig: each scenario
//! of `tests/data/profiler.json` (`oracle/recorders/twig_profiler.php`)
//! renders its templates under one `Profile`; the outputs and the tree
//! of profiles (template, type, name) are PHP's.
//!
//! Upstream: twig/twig src/Extension/ProfilerExtension.php src/Profiler/NodeVisitor/ProfilerNodeVisitor.php

use std::rc::Rc;

use php2rs_compatibility_tools::value::PhpArray;
use serde_json::Value as Json;
use twig::extension::profiler::ProfilerExtension;
use twig::loader::{CompiledArrayLoader, CompiledEntry};
use twig::profiler::Profile;
use twig::{Environment, EnvironmentOptions};
use twig_integration::engine;

#[allow(
    clippy::all,
    clippy::pedantic,
    clippy::absolute_paths,
    reason = "build.rs output (compiled Twig templates)"
)]
mod compiled {
    include!(concat!(env!("OUT_DIR"), "/profiler_sets.rs"));
}

fn templates(name: &str) -> &'static [CompiledEntry] {
    let (_, set) = compiled::PROFILER_SETS
        .iter()
        .find(|(n, _)| *n == name)
        .unwrap_or_else(|| panic!("no template set \"{name}\""));
    set.unwrap_or_else(|e| {
        panic!(
            "set \"{name}\" did not compile: {}",
            String::from_utf8_lossy(e)
        )
    })
}

/// The profiles under a profile, as the recorder writes them.
fn tree(profile: &Profile) -> Json {
    Json::Array(
        profile
            .profiles()
            .iter()
            .map(|p| {
                serde_json::json!({
                    "template": String::from_utf8_lossy(p.template()),
                    "type": String::from_utf8_lossy(p.kind()),
                    "name": String::from_utf8_lossy(p.name()),
                    "profiles": tree(p),
                })
            })
            .collect(),
    )
}

#[test]
fn profiles_match_php() {
    let scenarios: Vec<Json> =
        serde_json::from_str(include_str!("data/profiler.json")).expect("profiler.json");
    for scenario in &scenarios {
        let name = scenario["name"].as_str().expect("a name");
        let profile = Rc::new(Profile::root());
        let env = Environment::with_options(
            vec![Rc::new(ProfilerExtension::new(Rc::clone(&profile)))],
            EnvironmentOptions::default(),
        )
        .expect("an environment");
        engine::set_loader(
            &env,
            Rc::new(CompiledArrayLoader {
                templates: templates(name),
            }),
        );

        let render = scenario["render"].as_array().expect("render");
        for (template, expected) in render
            .iter()
            .zip(scenario["outputs"].as_array().expect("outputs"))
        {
            let template = template.as_str().expect("a template name");
            let output = env
                .load(template.as_bytes())
                .and_then(|t| t.render(&env, PhpArray::new()))
                .unwrap_or_else(|e| panic!("{name}: {template}: {e}"));
            assert_eq!(
                String::from_utf8_lossy(&output),
                expected.as_str().expect("an output"),
                "{name}: {template}"
            );
        }

        assert_eq!(tree(&profile), scenario["profiles"], "{name}");
        assert_eq!(
            profile.end_time() > 0.0,
            scenario["root_left"].as_bool().expect("root_left"),
            "{name}"
        );
    }
}
