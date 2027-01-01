<?php
// Real Twig's behavior for templates that are strings known at run time
// (tests/integration/tests/data/string_templates_results.json,
// scripts/record.sh twig-string-templates): for each case of
// tests/data/string_templates.json, createTemplate($template, $name) or
// the named template of the loader, rendered with the set's context and
// the case's; then the name, blocks and escaping strategy of the wrapper,
// and the deprecations.

require '/work/upstream/symfony/deprecation-contracts/function.php';
spl_autoload_register(function (string $class): void {
    if (str_starts_with($class, 'Twig\\')) {
        $file = '/work/upstream/twig/twig/src/'.str_replace('\\', '/', substr($class, 5)).'.php';
        if (is_file($file)) {
            require $file;
        }
    }
});
foreach (['core', 'debug', 'escaper', 'string_loader'] as $file) {
    if (is_file($path = '/work/upstream/twig/twig/src/Resources/'.$file.'.php')) {
        require_once $path;
    }
}

use Twig\Environment;
use Twig\Error\Error;
use Twig\Extension\SandboxExtension;
use Twig\Extension\StringLoaderExtension;
use Twig\Loader\ArrayLoader;
use Twig\Sandbox\SecurityPolicy;

date_default_timezone_set('UTC');
$deprecations = [];
set_error_handler(static function (int $type, string $message) use (&$deprecations): bool {
    if (\E_USER_DEPRECATED === $type) {
        $deprecations[] = $message;
    }

    return true;
});

/**
 * The error's class, message, template line and source name. A TypeError
 * of PHP also names the PHP file of the call, which the port does not
 * have.
 */
function error(\Throwable $e): array
{
    $error = ['class' => $e::class, 'message' => preg_replace('/, called in .+ on line \d+/', '', $e->getMessage())];
    if ($e instanceof Error) {
        $error['line'] = $e->getTemplateLine();
        $error['source'] = $e->getSourceContext()?->getName();
    }

    return $error;
}

$results = [];
foreach (json_decode(file_get_contents('/work/tests/integration/tests/data/string_templates.json'), true, flags: \JSON_THROW_ON_ERROR) as $set) {
    foreach ($set['cases'] as $case) {
        $twig = new Environment(new ArrayLoader($set['templates']), [
            'autoescape' => $set['autoescape'],
            'strict_variables' => $set['strict_variables'] ?? false,
            'debug' => $set['debug'] ?? false,
        ]);
        $twig->addExtension(new StringLoaderExtension());
        if ($set['sandbox'] ?? false) {
            $policy = $set['policy'];
            $twig->addExtension(new SandboxExtension(new SecurityPolicy($policy['tags'], $policy['filters'], allowedFunctions: $policy['functions']), true));
        }
        $deprecations = [];
        $result = [];
        $context = ($case['context'] ?? []) + $set['context'];
        try {
            $template = isset($case['load']) ? $twig->load($case['load']) : $twig->createTemplate($case['template'], $case['name'] ?? null);
            $result['name'] = $template->getTemplateName();
            $result['strategy'] = $template->getDefaultEscapeStrategy();
            $result['same'] = isset($case['load']) || $template->unwrap($twig) === $twig->createTemplate($case['template'], $case['name'] ?? null)->unwrap($twig);
            $result['output'] = $template->render($context);
            $result['blocks'] = array_values($template->getBlockNames($context));
        } catch (\Throwable $e) {
            $result['error'] = error($e);
        }
        $result['deprecations'] = $deprecations;
        $results[$set['name']][] = $result;
    }
}

echo json_encode($results, \JSON_PRETTY_PRINT | \JSON_UNESCAPED_SLASHES | \JSON_UNESCAPED_UNICODE | \JSON_THROW_ON_ERROR), "\n";
