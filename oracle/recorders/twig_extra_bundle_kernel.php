<?php
// twig/extra-bundle's Tests/Fixture/CacheKernel.php (FrameworkBundle,
// TwigBundle and TwigExtraBundle), compiled for TwigCachePoolPassTest's
// two "framework.cache.app" adapters, on a project that requires only
// symfony/framework-bundle, symfony/twig-bundle and twig/extra-bundle
// (scripts/record.sh twig-extra-bundle-kernel): the classes load from
// symfony/demo's vendor/ (oracle/compose.yaml, service php-demo) as after
// `composer install --no-dev` of that project, so only those packages and
// what they require, recursively, are found.
//
// Copied from symfony-rs's oracle/recorders/framework_bundle_kernel.php.
//
// Records:
// - "versions": the installed packages and their normalized versions;
// - "classes": every class, interface, trait and enum PHP has declared
//   once both containers are compiled (Composer's own left out), with what
//   ReflectionClass says of it: kind, file, abstract, final, internal,
//   parent, interfaces, traits, the methods it declares (with those its
//   traits import), properties, attributes and constants; a declared
//   ancestor that PHP defines (Stringable, Countable...) is listed too,
//   as internal;
// - "pools": for each adapter ("" for none), the kernel's
//   "twig_extra.test.cache_pools" parameter.
//
// Paths are written from ROOT: the demo's vendor directory is ROOT/vendor,
// the kernel's project directory ROOT/project.
//
// Output: extra/twig-extra-bundle/tests/data/cache_kernel.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL);
require __DIR__.'/lib/kernel.php';

use Symfony\Bundle\FrameworkBundle\FrameworkBundle;
use Symfony\Bundle\FrameworkBundle\Kernel\MicroKernelTrait;
use Symfony\Bundle\FrameworkBundle\Test\NotificationAssertionsTrait;
use Symfony\Bundle\TwigBundle\TwigBundle;
use Symfony\Component\Config\Loader\LoaderInterface;
use Symfony\Component\DependencyInjection\Compiler\CompilerPassInterface;
use Symfony\Component\DependencyInjection\Compiler\PassConfig;
use Symfony\Component\DependencyInjection\ContainerBuilder;
use Symfony\Component\HttpKernel\Kernel;
use Twig\Extra\TwigExtraBundle\TwigExtraBundle;

$versions = kernel_project(['symfony/framework-bundle', 'symfony/twig-bundle', 'twig/extra-bundle']);
$vendorDir = '/demo/vendor';

$projectDir = sys_get_temp_dir().'/twig-extra-bundle-kernel/project';
@mkdir($projectDir.'/views', 0o777, true);

/** Tests/Fixture/CacheKernel.php, its directories under $projectDir. */
class CacheKernel extends Kernel
{
    use MicroKernelTrait;

    private string $dir;

    public function __construct(private ?string $cacheAdapter = null)
    {
        $this->dir = $GLOBALS['projectDir'].'/var/'.bin2hex(random_bytes(6));

        parent::__construct('test', false);
    }

    public function getCacheDir(): string
    {
        return $this->dir.'/cache';
    }

    public function getLogDir(): string
    {
        return $this->dir.'/log';
    }

    public function getProjectDir(): string
    {
        return $GLOBALS['projectDir'];
    }

    public function registerBundles(): iterable
    {
        yield new FrameworkBundle();
        yield new TwigBundle();
        yield new TwigExtraBundle();
    }

    protected function build(ContainerBuilder $container): void
    {
        $container->addCompilerPass(new class implements CompilerPassInterface {
            public function process(ContainerBuilder $container): void
            {
                $pools = [];
                foreach (['twig.cache', '.twig.cache.inner', 'cache.app'] as $id) {
                    if ($container->hasAlias($id)) {
                        $pools[$id] = '@'.$container->getAlias($id);

                        continue;
                    }

                    $definition = $container->getDefinition($id);
                    $pools[$id] = $definition->getClass();

                    // cache adapters take their namespace as their first string argument
                    foreach ($definition->getArguments() as $argument) {
                        if (\is_string($argument)) {
                            $pools[$id.'.namespace'] = $argument;

                            break;
                        }
                    }
                }

                $container->setParameter('twig_extra.test.cache_pools', $pools);
            }
        }, PassConfig::TYPE_BEFORE_REMOVING, -1000);
    }

    protected function configureContainer(ContainerBuilder $c, LoaderInterface $loader): void
    {
        $config = [
            'secret' => 'S3CRET',
            'router' => ['utf8' => true],
            'http_method_override' => false,
            'php_errors' => [
                'log' => true,
            ],
        ];

        // the "handle_all_throwables" option was introduced in FrameworkBundle 6.2 (and so was the NotificationAssertionsTrait)
        if (trait_exists(NotificationAssertionsTrait::class)) {
            $config['handle_all_throwables'] = true;
        }

        if (null !== $this->cacheAdapter) {
            $config['cache'] = ['app' => $this->cacheAdapter];
        }

        $c->loadFromExtension('framework', $config);
        $c->loadFromExtension('twig', [
            'default_path' => $this->getProjectDir().'/views',
        ]);
    }

    protected function configureRoutes($routes): void
    {
    }

    /** The container this kernel builds, compiled, as boot() compiles it. */
    public function compiledBuilder(): ContainerBuilder
    {
        $this->initializeBundles();
        $container = $this->buildContainer();
        $container->compile();

        return $container;
    }
}

// TwigCachePoolPassTest::compileFor() for each of its adapters.
$pools = [];
foreach ([null, 'cache.adapter.redis_tag_aware'] as $adapter) {
    $pools[$adapter ?? ''] = typed_value((new CacheKernel($adapter))->compiledBuilder()->getParameter('twig_extra.test.cache_pools'));
}

$root = static fn (string $s): string => str_replace([$vendorDir, $projectDir], ['ROOT/vendor', 'ROOT/project'], $s);

$classes = declared_classes($root);


echo json_encode([
    'versions' => array_map(static fn ($v) => $v['version'] ?? null, $versions['versions']),
    'classes' => $classes,
    'pools' => $pools,
], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR), "\n";
