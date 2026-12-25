<?php
// twig/extra-bundle DI vectors (extra/twig-extra-bundle/tests/data/extra_bundle_di.json):
// what TwigExtraExtension loads into a ContainerBuilder.
//
// Each scenario runs in its own PHP process, since class_exists() answers
// for the rest of a process: "installed" names the extra packages whose
// classes the autoloader finds (the others' extension classes do not
// exist), "commonmark" whether league/commonmark's do. The scenario
// registers the extension, loads its configs with loadFromExtension(),
// and compiles as TwigExtraExtensionTest does (no optimization or removing
// passes). It records the processed config (Processor with Configuration),
// then every definition and alias the container has, or the exception.
//
// Values are JSON; a PHP array is {"array": [[key, value], ...]}, a
// Reference {"ref": id}, a TaggedIteratorArgument {"tagged_iterator": tag}.
// Errors are "Class: message".
// Output: extra/twig-extra-bundle/tests/data/extra_bundle_di.json
// (scripts/record.sh twig-extra-bundle-di).

use Symfony\Component\Config\Definition\Processor;
use Symfony\Component\DependencyInjection\Argument\TaggedIteratorArgument;
use Symfony\Component\DependencyInjection\ChildDefinition;
use Symfony\Component\DependencyInjection\ContainerBuilder;
use Symfony\Component\DependencyInjection\ParameterBag\ParameterBag;
use Symfony\Component\DependencyInjection\Reference;
use Twig\Extra\TwigExtraBundle\DependencyInjection\Configuration;
use Twig\Extra\TwigExtraBundle\DependencyInjection\TwigExtraExtension;

const ALL = ['cache', 'clock', 'html', 'markdown', 'intl', 'cssinliner', 'inky', 'string'];

const COMMONMARK = [
    'extra_key' => true,
    'renderer' => [
        'block_separator' => "\n",
        'inner_separator' => "\n",
        'soft_break' => "\n",
    ],
    'commonmark' => [
        'enable_em' => true,
        'enable_strong' => true,
        'use_asterisk' => true,
        'use_underscore' => true,
        'unordered_list_markers' => ['-', '*', '+'],
    ],
    'html_input' => 'escape',
    'allow_unsafe_links' => false,
    'max_nesting_level' => \PHP_INT_MAX,
    'slug_normalizer' => [
        'max_length' => 255,
    ],
];

// name => [installed packages, commonmark installed, parameters, configs]
function scenarios(): array
{
    return [
        // TwigExtraExtensionTest::testDefaultConfiguration
        'test_default_configuration' => [ALL, true, ['kernel.debug' => false], [['commonmark' => COMMONMARK]]],
        'no_config' => [ALL, true, ['kernel.debug' => false], []],
        'debug' => [ALL, true, ['kernel.debug' => true], [[]]],
        'without_commonmark' => [ALL, false, ['kernel.debug' => false], [['commonmark' => COMMONMARK]]],
        'some_installed' => [['html', 'markdown'], false, ['kernel.debug' => false], [[]]],
        'enable_not_installed' => [['html'], false, ['kernel.debug' => false], [['string' => true, 'intl' => ['enabled' => true]]]],
        'disable_installed' => [ALL, true, ['kernel.debug' => false], [['html' => false, 'cache' => ['enabled' => false], 'markdown' => null]]],
        'disable_markdown' => [ALL, true, ['kernel.debug' => false], [['markdown' => false, 'commonmark' => COMMONMARK]]],
        'merged_configs' => [ALL, true, ['kernel.debug' => false], [['html' => false, 'commonmark' => ['html_input' => 'strip']], ['html' => true, 'commonmark' => ['allow_unsafe_links' => false, 'renderer' => ['soft_break' => '<br>']]]]],
        'debug_from_string' => [ALL, true, ['kernel.debug' => '1'], [[]]],
        'commonmark_defaults' => [ALL, true, ['kernel.debug' => false], [['commonmark' => []]]],
        'commonmark_markers' => [ALL, true, ['kernel.debug' => false], [['commonmark' => ['commonmark' => ['unordered_list_markers' => ['*']]]]]],
        'bad_html_input' => [ALL, true, ['kernel.debug' => false], [['commonmark' => ['html_input' => 'bogus']]]],
        'bad_nesting_level' => [ALL, true, ['kernel.debug' => false], [['commonmark' => ['max_nesting_level' => 'deep']]]],
        'unknown_key' => [ALL, true, ['kernel.debug' => false], [['nope' => true]]],
        'unknown_renderer_key' => [ALL, true, ['kernel.debug' => false], [['commonmark' => ['renderer' => ['nope' => 1]]]]],
        'no_debug_parameter' => [ALL, true, [], [[]]],
    ];
}

function autoload(array $installed, bool $commonmark): void
{
    require_once '/work/upstream/symfony/deprecation-contracts/function.php';
    require_once '/work/upstream/symfony/polyfill-deepclone/bootstrap.php';
    $packages = [
        'cache' => ['Twig\\Extra\\Cache\\', '/work/upstream/twig/cache-extra/extra/cache-extra/'],
        'clock' => ['Twig\\Extra\\Clock\\', '/work/upstream/twig/clock-extra/'],
        'html' => ['Twig\\Extra\\Html\\', '/work/upstream/twig/html-extra/'],
        'markdown' => ['Twig\\Extra\\Markdown\\', '/work/upstream/twig/markdown-extra/'],
        'intl' => ['Twig\\Extra\\Intl\\', '/work/upstream/twig/intl-extra/'],
        'cssinliner' => ['Twig\\Extra\\CssInliner\\', '/work/upstream/twig/cssinliner-extra/extra/cssinliner-extra/'],
        'inky' => ['Twig\\Extra\\Inky\\', '/work/upstream/twig/inky-extra/extra/inky-extra/'],
        'string' => ['Twig\\Extra\\String\\', '/work/upstream/twig/string-extra/extra/string-extra/'],
    ];
    $roots = [
        'Twig\\Extra\\TwigExtraBundle\\' => '/work/upstream/twig/extra-bundle/',
        'Symfony\\Component\\DependencyInjection\\' => '/work/upstream/symfony/dependency-injection/',
        'Symfony\\Component\\Config\\' => '/work/upstream/symfony/config/',
        'Symfony\\Contracts\\Service\\' => '/work/upstream/symfony/service-contracts/',
        'Psr\\Container\\' => '/work/upstream/psr/container/src/',
        'Symfony\\Component\\VarExporter\\' => '/work/upstream/symfony/var-exporter/',
        'Symfony\\Polyfill\\DeepClone\\' => '/work/upstream/symfony/polyfill-deepclone/',
    ];
    foreach ($installed as $name) {
        $roots[$packages[$name][0]] = $packages[$name][1];
    }
    if ($commonmark) {
        $roots['League\\CommonMark\\'] = '/work/upstream/league/commonmark/src/';
        $roots['League\\Config\\'] = '/work/upstream/league/config/src/';
        $roots['Psr\\EventDispatcher\\'] = '/work/upstream/psr/event-dispatcher/src/';
    }
    $roots['Twig\\'] = '/work/upstream/twig/twig/src/';
    spl_autoload_register(function (string $class) use ($roots): void {
        foreach ($roots as $prefix => $dir) {
            if (str_starts_with($class, $prefix)) {
                $file = $dir.str_replace('\\', '/', substr($class, strlen($prefix))).'.php';
                if (is_file($file)) {
                    require $file;
                }

                return;
            }
        }
    });
}

function value(mixed $value): mixed
{
    if ($value instanceof Reference) {
        return ['ref' => (string) $value];
    }
    if ($value instanceof TaggedIteratorArgument) {
        return ['tagged_iterator' => $value->getTag()];
    }
    if (\is_array($value)) {
        $pairs = [];
        foreach ($value as $k => $v) {
            $pairs[] = [$k, value($v)];
        }

        return ['array' => $pairs];
    }
    if (\is_object($value)) {
        return ['object' => $value::class];
    }

    return $value;
}

function run(string $name): array
{
    [$installed, $commonmark, $parameters, $configs] = scenarios()[$name];
    autoload($installed, $commonmark);
    $record = ['name' => $name, 'installed' => $installed, 'commonmark' => $commonmark, 'parameters' => value($parameters), 'configs' => value($configs)];

    try {
        $record['config'] = value((new Processor())->processConfiguration(new Configuration(), $configs));
    } catch (\Throwable $e) {
        $record['config_error'] = sprintf('%s: %s', $e::class, $e->getMessage());
    }

    try {
        $container = new ContainerBuilder(new ParameterBag($parameters));
        $container->registerExtension(new TwigExtraExtension());
        foreach ($configs as $config) {
            $container->loadFromExtension('twig_extra', $config);
        }
        $container->getCompilerPassConfig()->setOptimizationPasses([]);
        $container->getCompilerPassConfig()->setRemovingPasses([]);
        $container->getCompilerPassConfig()->setAfterRemovingPasses([]);
        $container->compile();
    } catch (\Throwable $e) {
        $record['error'] = sprintf('%s: %s', $e::class, $e->getMessage());

        return $record;
    }

    $definitions = $container->getDefinitions();
    ksort($definitions);
    foreach ($definitions as $id => $definition) {
        $record['definitions'][] = [
            'id' => $id,
            'class' => $definition->getClass(),
            'parent' => $definition instanceof ChildDefinition ? $definition->getParent() : null,
            'public' => $definition->isPublic(),
            'tags' => value($definition->getTags()),
            'arguments' => value($definition->getArguments()),
            'factory' => value($definition->getFactory()),
        ];
    }
    $aliases = $container->getAliases();
    ksort($aliases);
    foreach ($aliases as $id => $alias) {
        $record['aliases'][] = ['id' => $id, 'target' => (string) $alias, 'public' => $alias->isPublic()];
    }

    return $record;
}

if (isset($argv[1])) {
    echo json_encode(run($argv[1]), JSON_UNESCAPED_SLASHES | JSON_THROW_ON_ERROR);

    return;
}

$out = [];
foreach (array_keys(scenarios()) as $name) {
    $json = shell_exec(escapeshellarg(\PHP_BINARY).' '.escapeshellarg(__FILE__).' '.escapeshellarg($name));
    $out[] = json_decode((string) $json, true, 512, JSON_THROW_ON_ERROR);
}

echo json_encode($out, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_THROW_ON_ERROR), "\n";
