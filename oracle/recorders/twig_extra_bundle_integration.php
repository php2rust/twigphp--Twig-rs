<?php
// twig/extra-bundle's Tests/IntegrationTest.php with its kernel,
// Tests/Fixture/Kernel.php (FrameworkBundle, TwigBundle and
// TwigExtraBundle; league's StrikethroughExtension tagged
// "twig.markdown.league_extension"), on a project that requires
// symfony/framework-bundle, symfony/twig-bundle, twig/extra-bundle,
// twig/markdown-extra and league/commonmark, with twig/cache-extra
// (scripts/record.sh twig-extra-bundle-integration; the php-demo service):
// the dependencies of extra-bundle's IntegrationTest that symfony/demo
// has (lib/kernel.php).
//
// The kernel is booted as KernelTestCase::bootKernel() boots it: the
// "test" environment, debug on (no APP_DEBUG).
//
// Records:
// - "versions" and "classes": as twig_extra_bundle_kernel.php;
// - "rendered": what testCommonMarkRendering() renders (base64);
// - "initialized": the shared services of the kernel's container, public
//   and private, that are instantiated once get('twig') has rendered the
//   template, sorted, with their classes.
//
// Paths are written from ROOT: the demo's vendor directory is ROOT/vendor,
// the kernel's project directory ROOT/project.
//
// Output: extra/twig-extra-bundle/tests/data/integration_kernel.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL);
require __DIR__.'/lib/kernel.php';

use League\CommonMark\Extension\Strikethrough\StrikethroughExtension;
use Symfony\Bundle\FrameworkBundle\FrameworkBundle;
use Symfony\Bundle\FrameworkBundle\Kernel\MicroKernelTrait;
use Symfony\Bundle\FrameworkBundle\Test\NotificationAssertionsTrait;
use Symfony\Bundle\TwigBundle\TwigBundle;
use Symfony\Component\Config\Loader\LoaderInterface;
use Symfony\Component\DependencyInjection\ContainerBuilder;
use Symfony\Component\HttpKernel\Kernel;
use Twig\Extra\TwigExtraBundle\TwigExtraBundle;

$versions = kernel_project(['symfony/framework-bundle', 'symfony/twig-bundle', 'twig/extra-bundle', 'twig/markdown-extra', 'league/commonmark']);
$vendorDir = '/demo/vendor';

$projectDir = sys_get_temp_dir().'/twig-extra-bundle-integration/project';
@mkdir($projectDir.'/views', 0o777, true);
copy('/work/upstream/twig/extra-bundle/Tests/Fixture/views/markdown_to_html.html.twig', $projectDir.'/views/markdown_to_html.html.twig');

/** Tests/Fixture/Kernel.php, its directories under $projectDir. */
class IntegrationKernel extends Kernel
{
    use MicroKernelTrait;

    public function getCacheDir(): string
    {
        return $this->getProjectDir().'/var/cache/'.$this->environment;
    }

    public function getLogDir(): string
    {
        return $this->getProjectDir().'/var/log';
    }

    /** `__DIR__`: the fixture's directory, here the project's. */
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

    protected function configureContainer(ContainerBuilder $c, LoaderInterface $loader): void
    {
        $config = [
            'secret' => 'S3CRET',
            'test' => true,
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

        $c->loadFromExtension('framework', $config);
        $c->loadFromExtension('twig', [
            'default_path' => $this->getProjectDir().'/views',
        ]);

        $c->register(StrikethroughExtension::class)->addTag('twig.markdown.league_extension');
    }

    protected function configureRoutes($routes): void
    {
    }
}

// testCommonMarkRendering(): bootKernel(), then getContainer(), the
// "test.service_container".
$kernel = new IntegrationKernel('test', true);
$kernel->boot();
$container = $kernel->getContainer()->get('test.service_container');
$rendered = $container->get('twig')->render('markdown_to_html.html.twig');

// Container::$services and $privates: the shared services instantiated,
// public and private.
$instances = (fn (): array => $this->services + $this->privates)->call($kernel->getContainer());
$initialized = array_map(get_debug_type(...), $instances);
ksort($initialized);

$root = static fn (string $s): string => str_replace([$vendorDir, $projectDir], ['ROOT/vendor', 'ROOT/project'], $s);

$classes = declared_classes($root);

echo json_encode([
    'versions' => array_map(static fn ($v) => $v['version'] ?? null, $versions['versions']),
    'classes' => $classes,
    'rendered' => base64_encode($rendered),
    'initialized' => $initialized,
], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR), "\n";
