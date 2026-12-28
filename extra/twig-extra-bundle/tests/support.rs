//! What the tests' kernels share: the run-time classes that the ports have.
//!
//! Upstream: none

use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::{env_var_classes, service_locator};
use symfony_http_kernel::cache_warmer;

/// The constructors of the run-time classes that `registry` declares.
pub fn register_run_time_classes(registry: &mut ClassRegistry) {
    env_var_classes::register_classes(registry);
    cache_warmer::register_classes(registry);
    service_locator::register_classes(registry);
    symfony_twig_bundle::register_classes(registry);
    registry.adopt_implementations(&symfony_framework_bundle::run_time_classes());
}
