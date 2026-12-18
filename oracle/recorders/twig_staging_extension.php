<?php
// Real Twig's StagingExtension: the filters, functions, tests, tags and
// node visitors added to the Environment itself (addFilter() and the
// other add* methods) (tests/data/staging_extension.json,
// scripts/record.sh twig-staging-extension). Each case runs its steps on
// a new Environment and records what each step gives:
//
// - "ok", or the error as "Class: message";
// - lookups as their result ("filter upper: strtolower", "missing");
// - "names filters": the last 3 names of getFilters() and where "upper"
//   is (a staged filter keeps the place of the one it replaces);
// - "visit": how many nodes a counting node visitor entered;
// - "compile": compileSource() of the step's template: "ok" or its error.
//
// tests/staging_extension_test.rs runs the same steps in Rust.

$upstream = dirname(__DIR__, 2).'/upstream';
require $upstream.'/symfony/deprecation-contracts/function.php';
spl_autoload_register(function (string $class) use ($upstream): void {
    if (str_starts_with($class, 'Twig\\')) {
        $file = $upstream.'/twig/twig/src/'.str_replace('\\', '/', substr($class, 5)).'.php';
        if (is_file($file)) {
            require $file;
        }
    }
});
require_once $upstream.'/twig/twig/src/Resources/core.php';
require_once $upstream.'/twig/twig/src/Resources/escaper.php';

use Twig\Environment;
use Twig\Loader\ArrayLoader;
use Twig\Node\Node;
use Twig\NodeVisitor\NodeVisitorInterface;
use Twig\Source;
use Twig\TokenParser\DoTokenParser;
use Twig\TwigFilter;
use Twig\TwigFunction;
use Twig\TwigTest;

final class CountingVisitor implements NodeVisitorInterface
{
    public static int $entered = 0;

    public function enterNode(Node $node, Environment $env): Node
    {
        ++self::$entered;

        return $node;
    }

    public function leaveNode(Node $node, Environment $env): ?Node
    {
        return $node;
    }

    public function getPriority(): int
    {
        return 0;
    }
}

$cases = [
    'filter' => [['add_filter', 'staged', 'strtoupper'], ['filter', 'staged'], ['compile', "{{ 'a'|staged }}"]],
    'function' => [['add_function', 'staged', 'time'], ['function', 'staged'], ['compile', '{{ staged() }}']],
    'test' => [['add_test', 'staged', 'is_int'], ['test', 'staged'], ['compile', '{{ 1 is staged }}']],
    'missing_filter' => [['compile', "{{ 'a'|staged }}"]],
    'duplicate_filter' => [['add_filter', 'x', null], ['add_filter', 'x', null]],
    'duplicate_function' => [['add_function', 'x', null], ['add_function', 'x', null]],
    'duplicate_test' => [['add_test', 'x', null], ['add_test', 'x', null]],
    'duplicate_tag' => [['add_token_parser'], ['add_token_parser']],
    'tag' => [['add_token_parser'], ['tags'], ['compile', '{% do 1 %}']],
    'override' => [['add_filter', 'upper', 'strtolower'], ['filter', 'upper'], ['names'], ['has_staging']],
    'dynamic' => [['add_filter', 'pre_*', null], ['filter', 'pre_x'], ['names']],
    'after_init_filter' => [['names'], ['add_filter', 'late', null]],
    'after_init_function' => [['compile', '{{ 1 }}'], ['add_function', 'late', null]],
    'after_init_test' => [['filter', 'staged'], ['add_test', 'late', null]],
    'after_init_tag' => [['tags'], ['add_token_parser']],
    'after_init_visitor' => [['compile', '{{ 1 }}'], ['add_node_visitor']],
    'error_keeps_staging' => [['add_filter', 'x', null], ['add_filter', 'x', null], ['add_filter', 'y', null], ['filter', 'y']],
    'visitor' => [['add_node_visitor'], ['visit', '{% if a %}{{ b|upper }}{% endif %}']],
    'two_visitors' => [['add_node_visitor'], ['add_node_visitor'], ['visit', '{{ b }}']],
];

$out = [];
foreach ($cases as $name => $steps) {
    $env = new Environment(new ArrayLoader([]));
    $results = [];
    foreach ($steps as $step) {
        try {
            $results[] = match ($step[0]) {
                'add_filter' => [$env->addFilter(new TwigFilter($step[1], $step[2])), 'ok'][1],
                'add_function' => [$env->addFunction(new TwigFunction($step[1], $step[2])), 'ok'][1],
                'add_test' => [$env->addTest(new TwigTest($step[1], $step[2])), 'ok'][1],
                'add_token_parser' => [$env->addTokenParser(new DoTokenParser()), 'ok'][1],
                'add_node_visitor' => [$env->addNodeVisitor(new CountingVisitor()), 'ok'][1],
                'filter' => ($f = $env->getFilter($step[1])) ? 'filter '.$step[1].': '.var_export($f->getCallable(), true) : 'missing',
                'function' => ($f = $env->getFunction($step[1])) ? 'function '.$step[1].': '.var_export($f->getCallable(), true) : 'missing',
                'test' => ($f = $env->getTest($step[1])) ? 'test '.$step[1].': '.var_export($f->getCallable(), true) : 'missing',
                'tags' => 'tags: '.implode(',', array_slice(array_keys($env->getTokenParsers()), -3)),
                'names' => 'filters: '.implode(',', array_slice(array_keys($env->getFilters()), -3)).' upper at '.array_search('upper', array_keys($env->getFilters()), true),
                'has_staging' => 'staging listed: '.var_export($env->hasExtension(Twig\Extension\StagingExtension::class), true),
                'compile' => [$env->setLoader(new ArrayLoader(['index' => $step[1]])), $env->compileSource(new Source($step[1], 'index')), 'ok'][2],
                'visit' => (function () use ($env, $step) {
                    CountingVisitor::$entered = 0;
                    $env->parse($env->tokenize(new Source($step[1], 'index')));

                    return 'visited: '.CountingVisitor::$entered;
                })(),
            };
        } catch (\Throwable $e) {
            $results[] = $e::class.': '.$e->getMessage();
        }
    }
    $out[] = ['name' => $name, 'steps' => $steps, 'results' => $results];
}

echo json_encode(['cases' => $out], \JSON_UNESCAPED_SLASHES | \JSON_PRETTY_PRINT | \JSON_THROW_ON_ERROR), "\n";
