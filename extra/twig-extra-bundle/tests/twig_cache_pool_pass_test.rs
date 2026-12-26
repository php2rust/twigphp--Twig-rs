//! Port of Twig\Extra\TwigExtraBundle\Tests\DependencyInjection\Compiler\TwigCachePoolPassTest.php,
//! with its kernel, Tests/Fixture/CacheKernel.php.
//!
//! The kernel boots on symfony-rs's `FrameworkBundle` and `TwigBundle`, over
//! the classes PHP declared for the same kernel on a project that
//! requires symfony/framework-bundle, symfony/twig-bundle and
//! twig/extra-bundle, with twig/cache-extra (`data/cache_kernel.json`,
//! `scripts/record.sh twig-extra-bundle-kernel`). The pools the fixture's
//! pass collects are also compared with PHP's, but for their namespaces:
//! those hash the project directory, which differs here.
//!
//! Upstream: twig/extra-bundle Tests/DependencyInjection/Compiler/TwigCachePoolPassTest.php
#![expect(
    clippy::disallowed_types,
    reason = "symfony-rs's kernels share bundles and class registries as Arc"
)]

use std::sync::{Arc, LazyLock, Mutex};
use std::{env, fs, process};

use php2rs_compatibility_tools::value::vectors::decode;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use serde_json::Value as Json;
use symfony_config::composer::set_installed_versions;
use symfony_config::loader::LoaderInterface;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::compiler::{CompilerPassInterface, Pass, PassType};
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::kernel::{AbstractKernel, BundleInterface, KernelInterface as _};
use symfony_dependency_injection::loader::SharedContainer;
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::recorded_classes;
use symfony_dependency_injection::service_locator::register_classes as service_locator_classes;
use symfony_dotenv::Globals;
use symfony_event_dispatcher::dependency_injection::register_classes as event_dispatcher_classes;
use symfony_finder::fs::realpath;
use symfony_framework_bundle::FrameworkBundle;
use symfony_framework_bundle::cache_warmer::register_classes as framework_warmer_classes;
use symfony_framework_bundle::kernel::{MicroAppKernel, MicroKernel, MicroKernelSubclass};
use symfony_framework_bundle::secrets::register_classes as secrets_classes;
use symfony_http_kernel::cache_warmer::register_classes as http_kernel_warmer_classes;
use symfony_http_kernel::kernel::Kernel;
use symfony_twig_bundle::{TwigBundle, register_classes as twig_bundle_classes};
use twig_extra_bundle::TwigExtraBundle;

static DATA: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/cache_kernel.json")).expect("data/cache_kernel.json")
});

const TAG_AWARE_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\TagAwareAdapter";
const FILESYSTEM_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\FilesystemAdapter";
const REDIS_TAG_AWARE_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\RedisTagAwareAdapter";

/// `sys_get_temp_dir().'/twig-extra-bundle/'.bin2hex(random_bytes(6))`,
/// here one directory per kernel of this process.
fn temp_dir(name: &str) -> String {
    env::temp_dir()
        .join("twig-extra-bundle")
        .join(format!("{name}-{}", process::id()))
        .to_string_lossy()
        .replace('\\', "/")
}

/// The classes PHP declared, with the run-time classes the ports have.
fn classes(root: &str) -> ClassRegistry {
    let mut registry = recorded_classes::registry(&DATA["classes"], root);
    event_dispatcher_classes(&mut registry);
    service_locator_classes(&mut registry);
    http_kernel_warmer_classes(&mut registry);
    framework_warmer_classes(&mut registry);
    secrets_classes(&mut registry);
    twig_bundle_classes(&mut registry);
    registry
}

/// The fixture's pass: how the Twig cache pool ended up being wired, in
/// the `twig_extra.test.cache_pools` parameter.
struct CachePoolsPass;

impl CompilerPassInterface for CachePoolsPass {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\DependencyInjection\\Compiler\\CompilerPassInterface@anonymous"
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        let mut pools = PhpArray::new();
        for id in ["twig.cache", ".twig.cache.inner", "cache.app"] {
            if container.has_alias(id) {
                pools.insert(
                    Key::from(id),
                    Value::from(format!("@{}", container.get_alias(id)?)),
                );

                continue;
            }

            let definition = container.get_definition(id)?;
            pools.insert(
                Key::from(id),
                definition.class().map_or(Value::Null, Value::from),
            );

            // cache adapters take their namespace as their first string argument
            for argument in definition.arguments().values() {
                if let Value::String(_) = argument {
                    pools.insert(Key::from(format!("{id}.namespace")), argument.clone());

                    break;
                }
            }
        }

        container.set_parameter("twig_extra.test.cache_pools", Value::Array(pools))
    }
}

/// `CacheKernel`.
struct CacheKernel {
    cache_adapter: Option<&'static str>,
    dir: String,
    classes: Arc<ClassRegistry>,
}

impl MicroKernelSubclass for CacheKernel {
    /// The recorder's copy of the fixture, in the global namespace.
    fn class(&self) -> &'static str {
        "CacheKernel"
    }

    fn get_cache_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<String> {
        Ok(format!("{}/cache", self.dir))
    }

    fn get_log_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<Option<String>> {
        Ok(Some(format!("{}/log", self.dir)))
    }

    /// `__DIR__`: the fixture's directory, here the kernel's.
    fn get_project_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<String> {
        Ok(self.dir.clone())
    }

    fn register_bundles(
        &self,
        _kernel: &MicroAppKernel<Self>,
    ) -> Result<Vec<Arc<dyn BundleInterface>>> {
        Ok(vec![
            Arc::new(FrameworkBundle::new(self.platform())),
            Arc::new(TwigBundle::new()),
            Arc::new(TwigExtraBundle::new()),
        ])
    }

    fn build(
        &self,
        _kernel: &MicroAppKernel<Self>,
        container: &mut ContainerBuilder,
    ) -> Result<()> {
        container.add_compiler_pass(Pass::new(CachePoolsPass), PassType::BeforeRemoving, -1000)?;
        Ok(())
    }

    /// `configureContainer(ContainerBuilder $c, LoaderInterface $loader)`.
    fn configure_container_type(&self) -> Option<&'static str> {
        Some("Symfony\\Component\\DependencyInjection\\ContainerBuilder")
    }

    fn configure_container(
        &self,
        _kernel: &MicroAppKernel<Self>,
        _container: &ContainerConfigurator,
        _loader: &Arc<dyn LoaderInterface>,
        builder: &SharedContainer,
    ) -> Result<()> {
        let mut config = php_array![
            "secret" => "S3CRET",
            "router" => php_array!["utf8" => true],
            "http_method_override" => false,
            "php_errors" => php_array![
                "log" => true,
            ],
        ];

        // the "handle_all_throwables" option was introduced in FrameworkBundle 6.2 (and so was the NotificationAssertionsTrait)
        config.insert(Key::from("handle_all_throwables"), Value::Bool(true));

        if let Some(cache_adapter) = self.cache_adapter {
            config.insert(
                Key::from("cache"),
                Value::Array(php_array!["app" => cache_adapter]),
            );
        }

        let mut c = builder.lock().expect("the container builder's lock");
        c.load_from_extension("framework", Some(config))?;
        c.load_from_extension(
            "twig",
            Some(php_array!["default_path" => format!("{}/views", self.dir)]),
        )?;
        drop(c);
        Ok(())
    }

    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        Some(self.classes.clone())
    }
}

/// `compileFor($cacheAdapter)`: the kernel booted, its pools, and the
/// kernel's directory (removed by `tearDown()`).
fn compile_for(cache_adapter: Option<&'static str>) -> PhpArray {
    let dir = temp_dir(cache_adapter.unwrap_or("default"));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let real = realpath(dir.as_bytes()).unwrap();
    let dir = String::from_utf8_lossy(&real).replace('\\', "/");

    let versions = recorded_classes::installed_versions(&DATA["versions"]);
    set_installed_versions(versions.iter().map(|(n, v)| (n.as_str(), v.as_deref())));
    let kernel = AbstractKernel::with_globals(
        "test",
        false,
        Kernel::wrap(MicroKernel::new(CacheKernel {
            cache_adapter,
            dir: dir.clone(),
            classes: Arc::new(classes(&dir)),
        })),
        Arc::new(Mutex::new(Globals::new())),
    )
    .unwrap();
    let booted = kernel.boot().and_then(|()| {
        kernel
            .get_container()?
            .get_parameter("twig_extra.test.cache_pools")
    });
    let _ = fs::remove_dir_all(&dir);

    match booted.unwrap() {
        Value::Array(pools) => pools,
        other => panic!("twig_extra.test.cache_pools is {}", other.debug_type()),
    }
}

/// PHP's pools for the same adapter ("" for none), without namespaces.
fn php_pools(adapter: &str) -> PhpArray {
    let Ok(Value::Array(pools)) = decode(&DATA["pools"][adapter]) else {
        panic!("no recorded pools for {adapter:?}");
    };
    without_namespaces(&pools)
}

fn without_namespaces(pools: &PhpArray) -> PhpArray {
    let mut kept = PhpArray::new();
    for (key, value) in pools.iter() {
        if !key.bytes().ends_with(b".namespace") {
            kept.insert(key.clone(), value.clone());
        }
    }
    kept
}

fn get(pools: &PhpArray, key: &str) -> Value {
    pools.get(&Key::from(key)).cloned().unwrap_or(Value::Null)
}

#[test]
fn testThePoolIsDecoratedWhenTheAppAdapterIsNotTagAware() {
    let pools = compile_for(None);

    assert_eq!(Value::from(TAG_AWARE_ADAPTER), get(&pools, "twig.cache"));
    assert_eq!(
        Value::from(FILESYSTEM_ADAPTER),
        get(&pools, ".twig.cache.inner")
    );
    assert_ne!(
        get(&pools, "cache.app.namespace"),
        get(&pools, ".twig.cache.inner.namespace")
    );
    assert_eq!(php_pools(""), without_namespaces(&pools));
}

#[test]
fn testThePoolIsNotDecoratedWhenTheAppAdapterIsTagAware() {
    let pools = compile_for(Some("cache.adapter.redis_tag_aware"));

    assert_eq!(Value::from("@.twig.cache.inner"), get(&pools, "twig.cache"));
    assert_eq!(
        Value::from(REDIS_TAG_AWARE_ADAPTER),
        get(&pools, ".twig.cache.inner")
    );
    assert_ne!(
        get(&pools, "cache.app.namespace"),
        get(&pools, ".twig.cache.inner.namespace")
    );
    assert_eq!(
        php_pools("cache.adapter.redis_tag_aware"),
        without_namespaces(&pools)
    );
}
