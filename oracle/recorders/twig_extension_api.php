<?php
// Real Twig's behavior with a third-party extension that uses the
// extension API ux-twig-component needs
// (tests/integration/tests/data/extension_api.json,
// scripts/record.sh twig-extension-api): for each set of
// tests/integration/tests/data/extension_api_templates.json, the output
// of the "index" template, or its error as "Class: message". The same
// extension in Rust: tests/integration/src/extension_api_extension.rs.
//
// - `{% shout %}...{% endshout %}`: ShoutNode, a statement node that
//   implements NodeOutputInterface; it prints its captured body in upper
//   case.
// - `{% defaults a = expr, b %}`: DefaultsNode, a statement node (as
//   ux-twig-component's PropsNode) that sets each variable the context
//   does not have.
// - `{% leave 2 %}` and `{% skip %}`: LeaveNode, a statement node that is
//   PHP's `break 2` and `continue` in the loop that ForNode writes (as
//   squirrelphp/twig-php-syntax's BreakNode and ContinueNode).
// - `{% frame 'name' with vars %}...{% endframe %}`: FrameNode, an
//   embedded template that extends `__parent__` (as ux-twig-component's
//   ComponentTokenParser and ComponentNode): the parser injects tokens,
//   parses the embedded module, embeds it with an index of its own, and
//   the node renders it with the outer blocks renamed `outer__<name>`.
// - FrameLexer: a Lexer subclass (as ux-twig-component's ComponentLexer)
//   that rewrites `<frame:name>`, `<frame:name />` and `</frame>` before
//   Lexer::tokenize(); a set with "lexer" uses it (setLexer()).
// - `backtrace()`: the Template objects of debug_backtrace(), innermost
//   first, as "name#index" (index: the `N` of the class name
//   `__TwigTemplate_<hash>___N`, 0 without one, as ux-twig-component's
//   BlockStack reads it), each frame once where PHP lists the same
//   template two or more times in a row.
// - `template_line()`: "name-line" of the template that is rendering, as
//   ux-live-component's DeterministicTwigIdCalculator::guessTemplateInfo()
//   finds them (the first Template of debug_backtrace(), and the line of
//   the first frame of its file mapped through getDebugInfo()), or its
//   LogicException.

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

use Twig\Attribute\YieldReady;
use Twig\Compiler;
use Twig\Environment;
use Twig\Extension\AbstractExtension;
use Twig\Lexer;
use Twig\Loader\ArrayLoader;
use Twig\Node\Node;
use Twig\Node\NodeOutputInterface;
use Twig\Source;
use Twig\Template;
use Twig\Token;
use Twig\TokenParser\AbstractTokenParser;
use Twig\TokenStream;
use Twig\TwigFilter;
use Twig\TwigFunction;
use Twig\TwigTest;

function repeat(string $text, string $suffix = '!', int $times = 2, ?string $end = null): string
{
    return str_repeat($text.$suffix, $times).($end ?? '.');
}

#[YieldReady]
final class ShoutNode extends Node implements NodeOutputInterface
{
    public function __construct(Node $body, int $lineno)
    {
        parent::__construct(['body' => $body], [], $lineno);
    }

    public function compile(Compiler $compiler): void
    {
        $compiler
            ->addDebugInfo($this)
            ->write("\$tmp = implode('', iterator_to_array((function () use (&\$context, \$macros, \$blocks) {\n")
            ->indent()
            ->subcompile($this->getNode('body'))
            ->write("return; yield;\n")
            ->outdent()
            ->write("})(), false));\n")
            ->write("yield strtoupper('' === \$tmp ? '' : new \\Twig\\Markup(\$tmp, \$this->env->getCharset()));\n");
    }
}

#[YieldReady]
final class LeaveNode extends Node
{
    public function __construct(int $levels, bool $skip, int $lineno)
    {
        parent::__construct([], ['levels' => $levels, 'skip' => $skip], $lineno);
    }

    public function compile(Compiler $compiler): void
    {
        $compiler->addDebugInfo($this);
        $levels = $this->getAttribute('levels');
        if (!$this->getAttribute('skip')) {
            $compiler->write("break {$levels};\n");

            return;
        }
        // The end of an iteration, as ForLoopNode writes it.
        $compiler
            ->write("if (isset(\$context['loop'])) {\n")
            ->write("++\$context['loop']['index0'];\n")
            ->write("++\$context['loop']['index'];\n")
            ->write("\$context['loop']['first'] = false;\n")
            ->write("if (isset(\$context['loop']['revindex0'], \$context['loop']['revindex'])) {\n")
            ->write("--\$context['loop']['revindex0'];\n")
            ->write("--\$context['loop']['revindex'];\n")
            ->write("\$context['loop']['last'] = 0 === \$context['loop']['revindex0'];\n")
            ->write("}\n")
            ->write("}\n")
            ->write("continue {$levels};\n");
    }
}

final class LeaveTokenParser extends AbstractTokenParser
{
    public function __construct(private string $tag)
    {
    }

    public function parse(Token $token): Node
    {
        $stream = $this->parser->getStream();
        $levels = $stream->nextIf(Token::NUMBER_TYPE)?->getValue() ?? 1;
        $stream->expect(Token::BLOCK_END_TYPE);

        return new LeaveNode((int) $levels, 'skip' === $this->tag, $token->getLine());
    }

    public function getTag(): string
    {
        return $this->tag;
    }
}

final class ShoutTokenParser extends AbstractTokenParser
{
    public function parse(Token $token): Node
    {
        $stream = $this->parser->getStream();
        $stream->expect(Token::BLOCK_END_TYPE);
        $body = $this->parser->subparse(fn (Token $token) => $token->test('endshout'), true);
        $stream->expect(Token::BLOCK_END_TYPE);

        return new ShoutNode($body, $token->getLine());
    }

    public function getTag(): string
    {
        return 'shout';
    }
}

#[YieldReady]
final class DefaultsNode extends Node
{
    public function __construct(array $names, array $values, int $lineno)
    {
        parent::__construct($values, ['names' => $names], $lineno);
    }

    public function compile(Compiler $compiler): void
    {
        $compiler->addDebugInfo($this);
        foreach ($this->getAttribute('names') as $name) {
            $compiler
                ->write('if (!array_key_exists(')
                ->string($name)
                ->raw(", \$context)) {\n")
                ->indent();
            if ($this->hasNode($name)) {
                $compiler
                    ->write('$context[')
                    ->string($name)
                    ->raw('] = ')
                    ->subcompile($this->getNode($name))
                    ->raw(";\n");
            } else {
                $compiler
                    ->write('throw new \Twig\Error\RuntimeError(')
                    ->string(sprintf('Default "%s" has no value.', $name))
                    ->raw(', ')
                    ->repr($this->getTemplateLine())
                    ->raw(", \$this->getSourceContext());\n");
            }
            $compiler
                ->outdent()
                ->write("}\n");
        }
    }
}

final class DefaultsTokenParser extends AbstractTokenParser
{
    public function parse(Token $token): Node
    {
        $stream = $this->parser->getStream();
        $names = [];
        $values = [];
        while (!$stream->nextIf(Token::BLOCK_END_TYPE)) {
            $name = $stream->expect(Token::NAME_TYPE)->getValue();
            if ($stream->nextIf(Token::OPERATOR_TYPE, '=')) {
                $values[$name] = $this->parser->parseExpression();
            }
            $names[] = $name;
            if (!$stream->nextIf(Token::PUNCTUATION_TYPE, ',')) {
                $stream->expect(Token::BLOCK_END_TYPE);
                break;
            }
        }

        return new DefaultsNode($names, $values, $token->getLine());
    }

    public function getTag(): string
    {
        return 'defaults';
    }
}

#[YieldReady]
final class FrameNode extends Node implements NodeOutputInterface
{
    public function __construct(string $frame, string $embeddedTemplateName, int $embeddedTemplateIndex, ?Node $variables, int $lineno)
    {
        parent::__construct(null === $variables ? [] : ['variables' => $variables], [], $lineno);
        $this->setAttribute('frame', $frame);
        $this->setAttribute('embedded_template', $embeddedTemplateName);
        $this->setAttribute('embedded_index', $embeddedTemplateIndex);
    }

    public function compile(Compiler $compiler): void
    {
        $compiler->addDebugInfo($this);
        if ($this->hasNode('variables')) {
            $compiler
                ->write('$frameContext = \Twig\Extension\CoreExtension::merge($context, ')
                ->subcompile($this->getNode('variables'))
                ->raw(");\n");
        } else {
            $compiler->write("\$frameContext = \$context;\n");
        }
        $compiler
            ->write('$frameContext["__parent__"] = ')
            ->string($this->getAttribute('frame'))
            ->raw(";\n")
            ->write("\$frameBlocks = [];\n")
            ->write("foreach (\$blocks as \$frameName => \$frameBlock) {\n")
            ->indent()
            ->write("\$frameBlocks['outer__'.\$frameName] = \$frameBlock;\n")
            ->outdent()
            ->write("}\n")
            ->write('yield from $this->load(')
            ->string($this->getAttribute('embedded_template'))
            ->raw(', ')
            ->repr($this->getTemplateLine())
            ->raw(', ')
            ->repr($this->getAttribute('embedded_index'))
            ->raw(")->yield(\$frameContext, \$frameBlocks);\n");
    }
}

final class FrameTokenParser extends AbstractTokenParser
{
    /** @var array<string, int> frames parsed so far, by template and line */
    private array $counts = [];

    public function parse(Token $token): Node
    {
        $stream = $this->parser->getStream();
        $frame = $stream->expect(Token::STRING_TYPE)->getValue();
        $variables = null;
        if ($stream->nextIf(Token::NAME_TYPE, 'with')) {
            $variables = $this->parser->parseExpression();
        }
        $stream->expect(Token::BLOCK_END_TYPE);
        $stream->injectTokens([
            new Token(Token::BLOCK_START_TYPE, '', $token->getLine()),
            new Token(Token::NAME_TYPE, 'extends', $token->getLine()),
            new Token(Token::NAME_TYPE, '__parent__', $token->getLine()),
            new Token(Token::BLOCK_END_TYPE, '', $token->getLine()),
        ]);
        $module = $this->parser->parse($stream, fn (Token $token) => $token->test('endframe'), true);
        $this->parser->embedTemplate($module);
        // an index of its own (as ComponentTokenParser's): not the
        // parser's count, but the line and how many frames of that line
        // were parsed before, so that it does not depend on the order in
        // which the templates are compiled
        $key = $stream->getSourceContext()->getName().'-'.$token->getLine();
        $this->counts[$key] = ($this->counts[$key] ?? 0) + 1;
        $module->setAttribute('index', 1000 * $token->getLine() + $this->counts[$key]);
        $stream->expect(Token::BLOCK_END_TYPE);

        return new FrameNode($frame, $module->getTemplateName(), $module->getAttribute('index'), $variables, $token->getLine());
    }

    public function getTag(): string
    {
        return 'frame';
    }
}

final class FrameLexer extends Lexer
{
    public function tokenize(Source $source): TokenStream
    {
        $code = preg_replace_callback(
            '{<frame:(\w+)\s*(/)?>}',
            fn (array $m) => isset($m[2]) ? "{% frame '".$m[1]."' %}{% endframe %}" : "{% frame '".$m[1]."' %}",
            $source->getCode()
        );
        $code = str_replace('</frame>', '{% endframe %}', $code);

        return parent::tokenize(new Source($code, $source->getName(), $source->getPath()));
    }
}

/** An application's own error below one of Twig's. */
final class ShopError extends \Twig\Error\RuntimeError
{
}

final class ExtensionApiExtension extends AbstractExtension
{
    /** What the closures of the extension count. */
    private int $steps = 0;

    public function getFilters(): array
    {
        return [new TwigFilter('repeat', repeat(...)), new TwigFilter('step', function (string $text, int $by = 1): string {
            $this->steps += $by;

            return $text.$this->steps;
        })];
    }

    public function getTests(): array
    {
        return [new TwigTest('steps', fn (int $steps): bool => $steps === $this->steps)];
    }

    public function getTokenParsers(): array
    {
        return [new ShoutTokenParser(), new DefaultsTokenParser(), new FrameTokenParser(), new LeaveTokenParser('leave'), new LeaveTokenParser('skip')];
    }

    public function getFunctions(): array
    {
        return [new TwigFunction('repeat', repeat(...)), new TwigFunction('step', function (int $by = 1, string $prefix = 'n'): string {
            $this->steps += $by;

            return $prefix.$this->steps;
        }), new TwigFunction('step_all', function (string $prefix, array $by = []): string {
            $this->steps += array_sum($by);

            return $prefix.$this->steps.implode(',', array_keys($by));
        }, ['is_variadic' => true]), new TwigFunction('tag_*', function (array $context, string $tag, string $text = '-'): string {
            return "<$tag>$text".($context['x'] ?? '').$this->steps."</$tag>";
        }, ['needs_context' => true, 'is_safe' => ['html']]), new TwigFunction('fail', function (string $kind): never {
            throw match ($kind) {
                'own' => new ShopError('Broken.'),
                'own_line' => new ShopError('Broken.', 7),
                'previous' => new \RangeException('Outer', 3, new ShopError('Inner')),
            };
        }), new TwigFunction('caught', function (Environment $twig, string $template): string {
            try {
                return $twig->createTemplate($template, 'nested')->render();
            } catch (\Throwable $e) {
                // the name of a template made from a string has a hash
                $out = [];
                do {
                    $out[] = implode(' ', [$e::class, preg_replace('/ \(string template \w+\)/', '', $e->getMessage()), $e->getCode(), $e instanceof \Twig\Error\Error ? $e->getTemplateLine() : 'x', $e instanceof \Twig\Error\RuntimeError ? 'runtime' : 'other']);
                } while ($e = $e->getPrevious());

                return implode(' < ', $out);
            }
        }, ['needs_environment' => true]), new TwigFunction('nested', function (Environment $twig, string $template): string {
            return $twig->load($template)->render();
        }, ['needs_environment' => true]), new TwigFunction('backtrace', static function (): string {
            $frames = [];
            foreach (debug_backtrace(\DEBUG_BACKTRACE_IGNORE_ARGS | \DEBUG_BACKTRACE_PROVIDE_OBJECT) as $trace) {
                if (!isset($trace['object']) || !$trace['object'] instanceof Template) {
                    continue;
                }
                $class = $trace['object']::class;
                $index = str_contains($class, '___') ? (int) substr($class, strrpos($class, '___') + 3) : 0;
                $frame = $trace['object']->getTemplateName().'#'.$index;
                if ([] === $frames || $frames[array_key_last($frames)] !== $frame) {
                    $frames[] = $frame;
                }
            }

            return implode(' ', $frames);
        }), new TwigFunction('template_line', static function (): string {
            // symfony/ux-live-component src/Twig/DeterministicTwigIdCalculator.php
            // (MIT, Symfony): guessTemplateInfo(), adapted from
            // Twig\Error\Error::guessTemplateInfo()
            $template = null;
            foreach (debug_backtrace(\DEBUG_BACKTRACE_IGNORE_ARGS | \DEBUG_BACKTRACE_PROVIDE_OBJECT) as $trace) {
                if (isset($trace['object']) && $trace['object'] instanceof Template) {
                    $template = $trace['object'];
                    break;
                }
            }
            if (null === $template) {
                throw new \LogicException('Could not determine template while generating deterministic id.');
            }
            $name = $template->getTemplateName();
            $file = (new \ReflectionObject($template))->getFileName();
            $e = new \Twig\Error\Error('');
            $traces = $e->getTrace();
            array_unshift($traces, ['file' => $e->getFile(), 'line' => $e->getLine()]);
            while ($trace = array_shift($traces)) {
                if (!isset($trace['file']) || !isset($trace['line']) || $file != $trace['file']) {
                    continue;
                }
                foreach ($template->getDebugInfo() as $codeLine => $templateLine) {
                    if ($codeLine <= $trace['line']) {
                        return $name.'-'.$templateLine;
                    }
                }
            }

            throw new \LogicException(sprintf('Could not find line number in template "%s" while generating deterministic id.', $name));
        })];
    }
}

$sets = json_decode(file_get_contents('/work/tests/integration/tests/data/extension_api_templates.json'), true);

// One PHP process for each set: a template's class name comes from its
// name and the environment's options, so a second environment would
// reuse (or redeclare) the classes of the first one.
if (isset($argv[1])) {
    foreach ($sets as $set) {
        if ($set['name'] !== $argv[1]) {
            continue;
        }
        $twig = new Environment(new ArrayLoader($set['templates']), [
            'cache' => false,
            'autoescape' => $set['autoescape'] ?? false,
        ]);
        $twig->addExtension(new ExtensionApiExtension());
        if ($set['lexer'] ?? false) {
            $twig->setLexer(new FrameLexer($twig));
        }
        try {
            $outcome = $twig->render('index', $set['context'] ?? []);
        } catch (\Throwable $e) {
            $outcome = sprintf('%s: %s', $e::class, $e->getMessage());
        }
        echo json_encode($outcome, \JSON_THROW_ON_ERROR);
    }
    exit;
}

$out = [];
foreach ($sets as $set) {
    $json = shell_exec(escapeshellarg(\PHP_BINARY).' '.escapeshellarg(__FILE__).' '.escapeshellarg($set['name']));
    $out[$set['name']] = json_decode($json, true, 512, \JSON_THROW_ON_ERROR);
}
echo json_encode($out, \JSON_PRETTY_PRINT | \JSON_UNESCAPED_SLASHES | \JSON_UNESCAPED_UNICODE | \JSON_THROW_ON_ERROR), "\n";
