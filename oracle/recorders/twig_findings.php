<?php
// Real Twig's behavior in the scenarios of the PLAN.md findings that
// Phase 1 fixes (tests/integration/tests/data/findings.json,
// scripts/record.sh twig-findings): for each finding ID, the outcome of
// each step, as the output text or "Class: message" of the error; and
// under "renders", the outcome of each template of
// tests/data/findings_templates.json (rendered by tests/findings_test.rs,
// with the extension of src/findings_extension.rs).

require '/work/upstream/symfony/deprecation-contracts/function.php';
spl_autoload_register(function (string $class): void {
    if (str_starts_with($class, 'Twig\\')) {
        $file = '/work/upstream/twig/twig/src/'.str_replace('\\', '/', substr($class, 5)).'.php';
        if (is_file($file)) {
            require $file;
        }
    }
});
require_once '/work/upstream/twig/twig/src/Resources/core.php';
require_once '/work/upstream/twig/twig/src/Resources/escaper.php';

use Twig\Environment;
use Twig\Extension\AbstractExtension;
use Twig\Extension\SandboxExtension;
use Twig\Loader\ArrayLoader;
use Twig\Node\Expression\ConditionalExpression;
use Twig\Node\Expression\ConstantExpression;
use Twig\Node\Expression\Filter\EscapeFilter;
use Twig\Node\Expression\NullCoalesceExpression;
use Twig\Node\Node;
use Twig\Node\Nodes;
use Twig\Node\PrintNode;
use Twig\NodeVisitor\NodeVisitorInterface;
use Twig\Sandbox\SecurityPolicy;
use Twig\Extension\SandboxBridgeExtension;
use Twig\Runtime\SandboxBridgeRuntime;
use Twig\RuntimeLoader\FactoryRuntimeLoader;
use Twig\Sandbox\Sandbox;
use Twig\TwigFilter;
use Twig\TwigFunction;

/** The output of $step, or its error as "Class: message". */
function outcome(callable $step): string
{
    try {
        return (string) $step();
    } catch (\Throwable $e) {
        return sprintf('%s: %s', $e::class, $e->getMessage());
    }
}

$out = [];

// T001: BlockChainTest::testImportedMacroNamespacesObserveSandboxPolicyChanges
// without BlockChain: render twice, change the policy, render again.
$twig = new Environment(new ArrayLoader([
    'theme' => '{% extends "layout" %}{% import "macros" as macros %}{% block field %}{{ macros.label(value) }}{% endblock %}',
    'layout' => '{{ block("field") }}',
    'macros' => '{% macro label(value) %}{{ value|upper }}{% endmacro %}',
]), ['autoescape' => false]);
$sandbox = new SandboxExtension(new SecurityPolicy(['extends', 'import', 'block', 'macro'], ['upper'], allowedFunctions: ['block']), true);
$twig->addExtension($sandbox);
$render = fn () => $twig->render('theme', ['value' => 'value']);
$out['T001'] = [outcome($render), outcome($render)];
$sandbox->setSecurityPolicy(new SecurityPolicy(['extends', 'import', 'block', 'macro'], allowedFunctions: ['block']));
$out['T001'][] = outcome($render);

// T002: an EscapeFilter with its own callable. A visitor that runs after
// the escaper visitor (priority 10) wraps the print in it, so it stays
// unflagged and PHP calls the filter's callable; written in the template,
// the escaper visitor flags it and PHP calls the template's escaper.
$twig = new Environment(new ArrayLoader([
    'later_visitor' => '{{ "<br>" }}',
    'in_template' => '{% autoescape false %}{{ "<br>"|custom_escape }}{% endautoescape %}',
]), ['autoescape' => false]);
$twig->addExtension(new class extends AbstractExtension {
    public function getFilters(): array
    {
        return [new TwigFilter('custom_escape', static fn ($s, ...$rest) => 'custom('.$s.')', ['node_class' => EscapeFilter::class])];
    }

    public function getNodeVisitors(): array
    {
        return [new class implements NodeVisitorInterface {
            public function enterNode(Node $node, Environment $env): Node
            {
                return $node;
            }

            public function leaveNode(Node $node, Environment $env): ?Node
            {
                if (!$node instanceof PrintNode || 'later_visitor' !== $node->getTemplateName()) {
                    return $node;
                }
                $filter = $env->getFilter('custom_escape');

                return new PrintNode(new EscapeFilter($node->getNode('expr'), $filter, new Nodes([new ConstantExpression('html', 1)]), 1), 1);
            }

            public function getPriority(): int
            {
                return 10;
            }
        }];
    }
});
$out['T002'] = [outcome(fn () => $twig->render('later_visitor')), outcome(fn () => $twig->render('in_template'))];

// T040: resolveTemplate() with a wrapper made by another environment:
// load() checks the owner before returning it.
$a = new Environment(new ArrayLoader(['index' => 'a']));
$b = new Environment(new ArrayLoader(['index' => 'b']));
$out['T040'] = [
    outcome(fn () => $b->resolveTemplate([$a->load('index')])->getTemplateName()),
    outcome(fn () => $a->resolveTemplate([$a->load('index')])->getTemplateName()),
];

// T023: Extension/SandboxTest::testIfSandBoxIsDisabledAfterSyntaxError
// and its legacy variant (getEnvironment(false, [], ...)): the outcome
// of rendering each wrapper, then whether the sandbox is still enabled.
$templates = [
    '1_syntax_error_wrapper_legacy' => '{% sandbox %}{% include "1_syntax_error" %}{% endsandbox %}',
    '1_syntax_error_wrapper' => '{{ include("1_syntax_error", sandboxed: true) }}',
    '1_syntax_error' => '{% syntax error }}',
];
// EnvironmentTest_Runtime (tests/EnvironmentTest.php), in its namespace
// T049: an ArrayAccess that is not Traversable, with and without Countable
eval('namespace Twig\Tests; class FindingsReleasingItem { public static ?\WeakReference $reference = null; public function getValue(): object { $value = new \stdClass(); self::$reference = \WeakReference::create($value); return $value; } }');
eval('namespace Twig\Tests; class FindingsArrayAccess implements \ArrayAccess { public function offsetExists($o): bool { return isset(["a", "b", "c"][$o]); } public function offsetGet($o): mixed { return ["a", "b", "c"][$o] ?? null; } public function offsetSet($o, $v): void {} public function offsetUnset($o): void {} } class FindingsCountableArrayAccess extends FindingsArrayAccess implements \Countable { public function count(): int { return 3; } }');
// T043, T045, T050: an Iterator that logs its calls ("method position").
// Finite: a=>x, b=>y, c=>z, d=>w; infinite: n=>n from 0. log_body()
// adds "body TEXT" to the log of an iterator, iterator_log() gives it.
eval('namespace Twig\Tests; final class FindingsLogIterator implements \Iterator { public array $log = []; private int $position = 0; private const ITEMS = [["a", "x"], ["b", "y"], ["c", "z"], ["d", "w"]]; public function __construct(private bool $infinite = false) {} public function rewind(): void { $this->log[] = "rewind " . $this->position; $this->position = 0; } public function valid(): bool { $this->log[] = "valid " . $this->position; return $this->infinite || $this->position < 4; } public function current(): mixed { $this->log[] = "current " . $this->position; return $this->infinite ? $this->position : (self::ITEMS[$this->position][1] ?? null); } public function key(): mixed { $this->log[] = "key " . $this->position; return $this->infinite ? $this->position : (self::ITEMS[$this->position][0] ?? null); } public function next(): void { $this->log[] = "next " . $this->position; ++$this->position; } }');
// The callables of the node compile tests (FilterTest, FunctionTest,
// TestTest, GetAttrTest): each describes what it received with nc_fmt()
// (null, true/false, integers bare, strings quoted, arrays as
// [key:value,...], objects by class). Tests add their description to
// NodeCompileLog::$log, which nc_test_log() gives and clears.
eval(<<<'PHP'
namespace Twig\Tests;
use Twig\Environment;
function nc_fmt($v): string { return match (true) { null === $v => 'null', \is_bool($v) => $v ? 'true' : 'false', \is_int($v) => (string) $v, \is_array($v) => '['.implode(',', array_map(static fn ($k) => $k.':'.nc_fmt($v[$k]), array_keys($v))).']', \is_object($v) => $v::class, default => '"'.$v.'"' }; }
function nc_ctx(array $context): string { return 'ctx:'.implode(',', array_keys($context)); }
function nc_dummy(...$a): string { return 'dummy|'.nc_fmt($a); }
function nc_dummy_env(Environment $env, ...$a): string { return 'env|'.nc_fmt($a); }
function nc_dummy_ctx(array $context, ...$a): string { return nc_ctx($context).'|'.nc_fmt($a); }
function nc_dummy_env_ctx(Environment $env, array $context, ...$a): string { return 'env|'.nc_ctx($context).'|'.nc_fmt($a); }
function nc_function_barbar($arg1 = null, $arg2 = null, array $args = []): string { return 'barbar|'.nc_fmt([$arg1, $arg2, $args]); }
function nc_filter_env(Environment $env, $string, $arg = 'none'): string { return 'env|'.nc_fmt([$string, $arg]); }
function nc_filter_barbar(array $context, $string, $arg1 = null, $arg2 = null, array $args = []): string { return nc_ctx($context).'|'.nc_fmt([$string, $arg1, $arg2, $args]); }
function nc_filter_sandbox(bool $isSandboxed, $string): string { return 'sandboxed:'.($isSandboxed ? 'yes' : 'no').'|'.nc_fmt([$string]); }
function nc_filter_all(string $charset, Environment $env, array $context, bool $isSandboxed, $string): string { return $charset.'|env|'.nc_ctx($context).'|sandboxed:'.($isSandboxed ? 'yes' : 'no').'|'.nc_fmt([$string]); }
function nc_test_barbar($string, $arg1 = null, $arg2 = null, array $args = []): bool { NodeCompileLog::$log[] = 'barbar|'.nc_fmt([$string, $arg1, $arg2, $args]); return true; }
final class NodeCompileLog { public static array $log = []; }
class NodeCompileParentMagic { public static function __callStatic($method, $arguments) { return 'magic:'.$method.'|'.nc_fmt($arguments); } }
class NodeCompileMagic extends NodeCompileParentMagic {}
final class NodeCompileObject { public $prop = 'P'; public function bar(...$a): string { return 'bar|'.nc_fmt($a); } public function baz(): ?NodeCompileObject { return $this; } public function qux(): NodeCompileObject { return $this; } public function getCorge(): string { return 'corge'; } public function items(): \Generator { yield 'a'; yield 'b'; } }
final class NodeCompileExtension extends \Twig\Extension\AbstractExtension
{
    public static function staticMethod($string): string { return 'static|'.nc_fmt([$string]); }
    public function objectMethod($string): string { return 'object|'.nc_fmt([$string]); }
    public function getFilters(): array
    {
        return [
            new \Twig\TwigFilter('nc_anonymous', static fn ($s) => 'anonymous|'.nc_fmt([$s])),
            new \Twig\TwigFilter('nc_env', 'Twig\Tests\nc_filter_env', ['needs_environment' => true]),
            new \Twig\TwigFilter('nc_env_closure', \Closure::fromCallable('Twig\Tests\nc_filter_env'), ['needs_environment' => true]),
            new \Twig\TwigFilter('nc_barbar', 'Twig\Tests\nc_filter_barbar', ['needs_context' => true, 'is_variadic' => true]),
            new \Twig\TwigFilter('nc_sandbox', 'Twig\Tests\nc_filter_sandbox', ['needs_is_sandboxed' => true]),
            new \Twig\TwigFilter('nc_all', 'Twig\Tests\nc_filter_all', ['needs_charset' => true, 'needs_environment' => true, 'needs_context' => true, 'needs_is_sandboxed' => true]),
            new \Twig\TwigFilter('nc_static', self::staticMethod(...)),
            new \Twig\TwigFilter('nc_object', $this->objectMethod(...)),
            new \Twig\TwigFilter('nc_foobar', static fn ($s) => 'foobar|'.nc_fmt([$s])),
            new \Twig\TwigFilter('nc_magic', 'Twig\Tests\NodeCompileMagic::magicStaticCall'),
        ];
    }
    public function getFunctions(): array
    {
        return [
            new \Twig\TwigFunction('nc_anonymous', static fn ($s) => 'anonymous|'.nc_fmt([$s])),
            new \Twig\TwigFunction('nc_dummy', 'Twig\Tests\nc_dummy'),
            new \Twig\TwigFunction('nc_dummy_closure', \Closure::fromCallable('Twig\Tests\nc_dummy')),
            new \Twig\TwigFunction('nc_dummy_env', 'Twig\Tests\nc_dummy_env', ['needs_environment' => true]),
            new \Twig\TwigFunction('nc_dummy_ctx', 'Twig\Tests\nc_dummy_ctx', ['needs_context' => true]),
            new \Twig\TwigFunction('nc_dummy_env_ctx', 'Twig\Tests\nc_dummy_env_ctx', ['needs_environment' => true, 'needs_context' => true]),
            new \Twig\TwigFunction('nc_barbar', 'Twig\Tests\nc_function_barbar', ['is_variadic' => true]),
            new \Twig\TwigFunction('nc_object', static fn () => new NodeCompileObject()),
            new \Twig\TwigFunction('nc_test_log', static function (): string { $log = implode(';', NodeCompileLog::$log); NodeCompileLog::$log = []; return $log; }),
        ];
    }
    public function getTests(): array
    {
        return [
            new \Twig\TwigTest('nc_anonymous', static function ($s, $arg) { NodeCompileLog::$log[] = 'anonymous|'.nc_fmt([$s, $arg]); return $s === $arg; }),
            new \Twig\TwigTest('nc_barbar', 'Twig\Tests\nc_test_barbar', ['is_variadic' => true]),
        ];
    }
}
PHP);
eval('namespace Twig\Tests; class EnvironmentTest_Runtime { public function fromRuntime($name = "bar") { return $name; } }');

set_error_handler(static fn (int $type) => \E_USER_DEPRECATED === $type);
foreach (['1_syntax_error_wrapper_legacy', '1_syntax_error_wrapper'] as $name) {
    $twig = new Environment(new ArrayLoader($templates), ['debug' => true, 'cache' => false, 'autoescape' => false]);
    $sandbox = new SandboxExtension(new SecurityPolicy(), false);
    $twig->addExtension($sandbox);
    $out['T023'][$name] = [
        outcome(fn () => $twig->load($name)->render(['name' => 'Fabien'])),
        $sandbox->isSandboxed() ? 'sandboxed' : 'not sandboxed',
    ];
}
restore_error_handler();

// T023: ErrorTest::testTwigExceptionUpdateFileAndLineTogether: the
// outcome and the template line of the error.
$twig = new Environment(new ArrayLoader(['index' => "\n\n\n\n{{ foo() }}"]), ['debug' => true, 'cache' => false]);
try {
    $twig->load('index')->render([]);
    $out['T023']['error_update'] = ['no error'];
} catch (\Twig\Error\Error $e) {
    $out['T023']['error_update'] = [sprintf('%s: %s', $e::class, $e->getMessage()), $e->getTemplateLine()];
}

// The template sets of findings_templates.json, with the extension of
// src/findings_extension.rs: calls() counts its calls; a visitor (priority
// 10) wraps each print of a legacy_conditional* template in
// ConditionalExpression(X, X, 'no') and of a legacy_null_coalesce*
// template in NullCoalesceExpression(X, 'fallback'), and marks the
// printed expression of PrintTest/4 as a generator (is_generator). In a
// late_escape* template it escapes each print as
// NodeVisitor/EscaperTest::testEscapeFilterAddedByALaterVisitorStillEscapes.
final class FindingsExtension extends AbstractExtension
{
    public static int $calls = 0;
    public static int $evilCalls = 0;

    public function getFunctions(): array
    {
        return [
            new TwigFunction('calls', static fn () => ++self::$calls),
            // ExpressionParserTest::testObjectDestructuringEvaluatesRightHandExpressionOnce()
            new TwigFunction('next_value', static function (): object {
                ++self::$calls;

                return (object) ['first' => self::$calls, 'second' => self::$calls];
            }),
            new TwigFunction('boom', static function (): never { throw new \DomainException('kaboom'); }),
            new TwigFunction('fail', static function (): never { throw new \Twig\Error\RuntimeError('Runtime error.'); }),
            new TwigFunction('from_runtime_array', ['Twig\Tests\EnvironmentTest_Runtime', 'fromRuntime']),
            new TwigFunction('from_runtime_string', 'Twig\Tests\EnvironmentTest_Runtime::fromRuntime'),
            new TwigFunction('evil', static function ($v) { ++self::$evilCalls; return $v; }),
            new TwigFunction('array_access', static fn () => new \Twig\Tests\FindingsArrayAccess()),
            new TwigFunction('countable_array_access', static fn () => new \Twig\Tests\FindingsCountableArrayAccess()),
            new TwigFunction('releasing_item', static fn () => new \Twig\Tests\FindingsReleasingItem()),
            new TwigFunction('is_released', static fn () => null === \Twig\Tests\FindingsReleasingItem::$reference->get()),
            new TwigFunction('log_iterator', static fn (bool $infinite = false) => new \Twig\Tests\FindingsLogIterator($infinite)),
            new TwigFunction('log_body', static function ($it, $text) { $it->log[] = 'body '.$text; return ''; }),
            new TwigFunction('iterator_log', static fn ($it) => implode(',', $it->log)),
        ];
    }

    public function getFilters(): array
    {
        return [
            new TwigFilter('evil', static function ($v) { ++self::$evilCalls; return $v; }),
        ];
    }

    public function getNodeVisitors(): array
    {
        return [new class implements NodeVisitorInterface {
            public function enterNode(Node $node, Environment $env): Node
            {
                return $node;
            }

            public function leaveNode(Node $node, Environment $env): ?Node
            {
                if (!$node instanceof PrintNode) {
                    return $node;
                }
                $name = $node->getTemplateName();
                $expr = $node->getNode('expr');
                $line = $node->getTemplateLine();
                if ('PrintTest/4' === $name) {
                    // PrintTest's case 4: a method call that yields
                    $expr->setAttribute('is_generator', true);

                    return $node;
                }
                if (str_starts_with($name, 'late_escape')) {
                    $filter = $env->getFilter('escape');
                    $class = $filter->getNodeClass();

                    return new PrintNode(new $class($node->getNode('expr'), $filter, new Nodes([new ConstantExpression('html', 1)]), 1), 1);
                }
                if (str_starts_with($name, 'legacy_conditional')) {
                    $expr = new ConditionalExpression($expr, $expr, new ConstantExpression('no', $line), $line);
                } elseif (str_starts_with($name, 'legacy_null_coalesce')) {
                    $expr = new NullCoalesceExpression($expr, new ConstantExpression('fallback', $line), $line);
                } else {
                    return $node;
                }

                return new PrintNode($expr, $line);
            }

            public function getPriority(): int
            {
                return 10;
            }
        }];
    }
}

set_error_handler(static fn (int $type) => \E_USER_DEPRECATED === $type);
// T016: an optimizations mode is checked, and its deprecations
// triggered, when the extensions are initialized (the first parse), not
// by the constructor. For each mode: the outcome and deprecations of
// new Environment(), of a first parse, then of a second parse.
$out['T016'] = [];
foreach ([-1, 0, 2, 4, 8, 14, 15, 16] as $mode) {
    $steps = [];
    $twig = null;
    $source = new \Twig\Source('{% for i in [1] %}{{ i }}{% endfor %}', 'index');
    foreach (['construct', 'parse', 'parse again'] as $step) {
        $deprecations = [];
        set_error_handler(static function (int $type, string $message) use (&$deprecations) {
            $deprecations[] = $message;

            return true;
        }, \E_USER_DEPRECATED);
        $outcome = outcome(static function () use ($step, $mode, &$twig, $source) {
            if ('construct' === $step) {
                $twig = new Environment(new ArrayLoader([]), ['optimizations' => $mode]);

                return 'ok';
            }
            $module = $twig->parse($twig->tokenize($source));
            $for = $module->getNode('body')->getNode('0');

            return 'with_loop: '.var_export($for->getAttribute('with_loop'), true);
        });
        restore_error_handler();
        $steps[] = [$step, $outcome, $deprecations];
    }
    $out['T016'][] = [$mode, $steps];
}

// T017: a visitor whose leaveNode() removes the root (returns null for
// the ModuleNode). Before another visitor, that visitor's traversal gets
// null; as the last one, traverse() returns it. For each priority, the
// outcome of parse(), without PHP's ", called in FILE on line N".
$out['T017'] = [];
foreach ([-10, 0, 300] as $priority) {
    $twig = new Environment(new ArrayLoader([]));
    $twig->addExtension(new class($priority) extends AbstractExtension {
        public function __construct(private int $priority)
        {
        }

        public function getNodeVisitors(): array
        {
            return [new class($this->priority) implements NodeVisitorInterface {
                public function __construct(private int $priority)
                {
                }

                public function enterNode(Node $node, Environment $env): Node
                {
                    return $node;
                }

                public function leaveNode(Node $node, Environment $env): ?Node
                {
                    return $node instanceof \Twig\Node\ModuleNode ? null : $node;
                }

                public function getPriority(): int
                {
                    return $this->priority;
                }
            }];
        }
    });
    $outcome = outcome(static fn () => $twig->parse($twig->tokenize(new \Twig\Source('{{ 1 }}', 'index')))::class);
    $out['T017'][] = [$priority, preg_replace('/, called in .* on line \d+/', '', $outcome)];
}

// T041: the whitespace_line_chars option is the text of a PCRE character
// class, inserted into each closing-tag pattern. For each class and
// template: the tokens ("type:value", joined by " | ") or the
// SyntaxError, and the warnings preg_match() raised (an invalid class
// fails every pattern it is in).
$out['T041'] = [];
$t041Templates = [
    "{{ 1 ~}}  abc\tdef\nX",
    "{% if 1 ~%}abcz \nX{% endif %}",
    "{# c ~#}abc  X",
    "{## d ~##}cab  X",
    "{% verbatim ~%}bb{% endverbatim ~%}ca X",
];
foreach ([' \t\0\x0B', 'a-c', '\s', '[:alpha:]', '^ ', 'x', 'z-a', '[:nope:]'] as $chars) {
    $lexer = new \Twig\Lexer(new Environment(new ArrayLoader()), ['whitespace_line_chars' => $chars]);
    foreach ($t041Templates as $template) {
        $warnings = [];
        set_error_handler(static function (int $type, string $message) use (&$warnings) {
            $warnings[] = $message;

            return true;
        });
        $outcome = outcome(static function () use ($lexer, $template) {
            $stream = $lexer->tokenize(new \Twig\Source($template, 'index'));
            $tokens = [];
            foreach ((new ReflectionProperty($stream, 'tokens'))->getValue($stream) as $token) {
                $tokens[] = (new ReflectionProperty($token, 'type'))->getValue($token).':'.$token->getValue();
            }

            return implode(' | ', $tokens);
        });
        restore_error_handler();
        $out['T041'][] = [$chars, $template, $outcome, \count($warnings), $warnings[0] ?? null];
    }
}

// T054: a node array with a repeated key keeps the last node at the
// first key's place (a PHP array literal), and setNodeTag() refuses a
// second tag only after a truthy one.
$nodes = new Nodes(['a' => new \Twig\Node\TextNode('x', 1), 'b' => new \Twig\Node\TextNode('y', 1), 'a' => new \Twig\Node\TextNode('z', 1)]);
$out['T054'] = ['nodes' => (string) $nodes, 'tags' => []];
foreach (['', '0', 'a'] as $first) {
    $node = new Nodes();
    $node->setNodeTag($first);
    $outcome = outcome(static function () use ($node) {
        $node->setNodeTag('x');

        return 'ok';
    });
    $out['T054']['tags'][] = [$first, $outcome, $node->getNodeTag()];
}

// T048: the core extension keeps the default timezone of its first use
$twig = new Environment(new ArrayLoader(['t' => '{{ "2020-01-01 00:00"|date("e") }}']));
$first = $twig->render('t');
date_default_timezone_set('Asia/Tokyo');
$out['T048'] = [$first, $twig->render('t'), (new Environment(new ArrayLoader(['t' => '{{ "2020-01-01 00:00"|date("e") }}'])))->render('t')];
date_default_timezone_set('UTC');

// T038: two named arguments of a variadic call that normalize to the
// same name (CallableArgumentsExtractorTest's getArguments()): for each
// order, the deprecations and the keys and values of the arbitrary
// arguments.
$out['T038'] = [];
foreach ([['someTextVariadic', 'some_text_variadic'], ['some_text_variadic', 'someTextVariadic']] as [$first, $second]) {
    $function = new \Twig\TwigFunction('custom', static fn (...$args) => '', ['is_variadic' => true]);
    $node = new \Twig\Node\Expression\FunctionExpression($function, new \Twig\Node\EmptyNode(), 2);
    $node->setSourceContext(new \Twig\Source('', 'test.twig'));
    $deprecations = [];
    set_error_handler(static function (int $type, string $message) use (&$deprecations) {
        $deprecations[] = $message;

        return true;
    });
    $arguments = (new \Twig\Util\CallableArgumentsExtractor($node, $function))->extractArguments(new \Twig\Node\Nodes([
        $first => new ConstantExpression(1, 0),
        $second => new ConstantExpression(2, 0),
    ]));
    restore_error_handler();
    $pairs = [];
    foreach ($arguments[0]->getKeyValuePairs() as $pair) {
        $pairs[] = [$pair['key']->getAttribute('value'), $pair['value']->getAttribute('value')];
    }
    $out['T038'][] = [[$first, $second], $deprecations, $pairs];
}

// T055: getCharset() after the constructor's setCharset() and after a
// later setCharset()
$out['charsets'] = [];
foreach (['utf8', 'Utf8', 'utf-8', 'iso-8859-1', '', 'UTF8 '] as $charset) {
    $twig = new Environment(new ArrayLoader([]), ['charset' => $charset]);
    $set = new Environment(new ArrayLoader([]));
    $set->setCharset($charset);
    $out['charsets'][] = [$charset, $twig->getCharset(), $set->getCharset()];
}

// ExpressionParserTest::getBindingPowerTests(): each row's expected
// result, by row name (the binding_power_* sets hold the templates)
$out['binding_power'] = [];
foreach (['*', '/', '//', '%'] as $op1) {
    foreach (['+', '-'] as $op2) {
        $e = "12 $op1 6 $op2 3";
        if ('//' === $op1) {
            $php = eval("return (int) floor(12 / 6) $op2 3;");
        } else {
            $php = eval("return $e;");
        }
        $out['binding_power']["$op1 vs $op2"] = $php;

        $e = "12 $op2 6 $op1 3";
        if ('//' === $op1) {
            $php = eval("return 12 $op2 (int) floor(6 / 3);");
        } else {
            $php = eval("return $e;");
        }
        $out['binding_power']["$op2 vs $op1"] = $php;
    }
}
foreach (['+', '-', '*', '/', '//', '%'] as $op1) {
    foreach (['==', '!=', '<=>', '<', '>', '>=', '<='] as $op2) {
        $e = "12 $op1 6 $op2 3";
        if ('//' === $op1) {
            $php = eval("return (int) floor(12 / 6) $op2 3;");
        } else {
            $php = eval("return $e;");
        }
        $out['binding_power']["$op1 vs $op2"] = $php;
    }
}
$out['binding_power']['+ vs not in'] = !in_array(1 + 2, [3, 4]);
$out['binding_power']['+ vs in'] = in_array(1 + 2, [3, 4]);
$out['binding_power']['+ vs matches'] = preg_match('/^3$/', 1 + 2);
$out['binding_power']['~ vs starts with'] = str_starts_with('ab', 'a');
$out['binding_power']['~ vs ends with'] = str_ends_with('ab', 'b');
$out['binding_power']['[] vs unary -'] = -1 + 3;
$out['binding_power']['[] vs unary - (multiple levels)'] = -2;
$out['binding_power']['. vs unary -'] = -1;
$out['binding_power']['. vs unary - (multiple levels)'] = -2;
$out['binding_power']['. [] vs unary -'] = -2;
$out['binding_power']['[] . vs unary -'] = -2;
$out['binding_power']['() vs unary -'] = -rand(1, 1) + 3;
$out['binding_power']['+ vs |'] = 10 + strlen(2);
$out['binding_power']['= same as literal'] = 'a';
$out['binding_power']['= stronger than .'] = 1;
$out['binding_power']['= stronger than math'] = 1 + 3;
$out['binding_power']['= stronger than logical'] = false || true;
$out['binding_power']['= stronger than ternary'] = 4 ? 0 : -1;

// A set's "context" (else ['name' => 'x', 'nothing' => null]); a value
// {"(object)": {...}} is a stdClass.
function findings_value(mixed $v): mixed
{
    if (!is_array($v)) {
        return $v;
    }
    if (['(object)'] === array_keys($v)) {
        return (object) array_map(findings_value(...), $v['(object)']);
    }

    return array_map(findings_value(...), $v);
}

$sets = json_decode(file_get_contents('/work/tests/integration/tests/data/findings_templates.json'), true, 512, JSON_THROW_ON_ERROR);
foreach ($sets as $set) {
    $twig = new Environment(new ArrayLoader($set['templates']), [
        'autoescape' => 'template_name' === ($set['autoescape'] ?? false)
            ? static fn (string $name) => $name
            : $set['autoescape'] ?? false,
        'strict_variables' => $set['strict_variables'] ?? false,
        'debug' => $set['debug'] ?? false,
        'charset' => $set['charset'] ?? 'UTF-8',
        'use_yield' => $set['use_yield'] ?? true,
    ]);
    $twig->addExtension(new FindingsExtension());
    $twig->addExtension(new \Twig\Tests\NodeCompileExtension());
    if ($set['sandbox'] ?? false) {
        $twig->addExtension(new SandboxExtension(new SecurityPolicy(), false));
    }
    if ($set['string_loader'] ?? false) {
        // StringLoaderExtensionTest
        $twig->addExtension(new \Twig\Extension\StringLoaderExtension());
    }
    if ($set['debug_extension'] ?? false) {
        $twig->addExtension(new \Twig\Extension\DebugExtension());
    }
    if ($set['runtime_loader'] ?? false) {
        // EnvironmentTest::testAddRuntimeLoader()
        $twig->addRuntimeLoader(new FactoryRuntimeLoader([
            \Twig\Tests\EnvironmentTest_Runtime::class => static fn () => new \Twig\Tests\EnvironmentTest_Runtime(),
        ]));
    }
    if (isset($set['sandbox_bridge'])) {
        // SandboxBridgeExtensionTest::createEnvironment(): the sandbox
        // renders the templates of the set named by "sandbox_bridge"
        $content = array_values(array_filter($sets, static fn ($s) => $s['name'] === $set['sandbox_bridge']))[0];
        $sandboxEnvironment = new Environment(new ArrayLoader($content['templates']), ['autoescape' => false]);
        $policy = new SecurityPolicy();
        $policy->setStrict(true);
        $twig->addExtension(new SandboxBridgeExtension());
        $twig->addRuntimeLoader(new FactoryRuntimeLoader([
            SandboxBridgeRuntime::class => static fn () => new SandboxBridgeRuntime(new Sandbox($sandboxEnvironment, $policy)),
        ]));
    }
    $context = isset($set['context']) ? findings_value($set['context']) : ['name' => 'x', 'nothing' => null];
    foreach (array_keys($set['templates']) as $name) {
        FindingsExtension::$calls = 0;
        if ($set['deprecations'] ?? false) {
            // the outcome, then each deprecation the render triggered
            $deprecations = [];
            set_error_handler(static function (int $type, string $message) use (&$deprecations) {
                $deprecations[] = $message;

                return true;
            }, \E_USER_DEPRECATED);
            $outcome = outcome(fn () => $twig->render($name, $context));
            restore_error_handler();
            $out['renders'][$set['name']][$name] = $outcome.implode('', array_map(static fn ($d) => "\n[deprecated] ".$d, $deprecations));
            continue;
        }
        $out['renders'][$set['name']][$name] = outcome(fn () => $twig->render($name, $context));
    }
}
restore_error_handler();

echo json_encode($out, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_THROW_ON_ERROR), "\n";
