<?php
// Real Twig's profiles of renderings with ProfilerExtension
// (tests/integration/tests/data/profiler.json, scripts/record.sh
// twig-profiler), for tests/integration/tests/profiler_test.rs.
//
// Each scenario: its templates (Environment's default options, so
// autoescape "html"), the templates rendered in turn under one
// Profile, and the output of each render and the profile tree (template,
// type, name and children of each profile under the root).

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
use Twig\Extension\ProfilerExtension;
use Twig\Loader\ArrayLoader;
use Twig\Profiler\Profile;

$scenarios = [
    'inheritance' => [
        'templates' => [
            'index' => '{% extends "layout" %}{% import _self as m %}{% block body %}{{ m.foo() }}{% include "included" %}{% embed "embedded" %}{% block inner %}x{% endblock %}{% endembed %}{% endblock %}{% macro foo() %}foo{% endmacro %}',
            'layout' => '<{% block body %}{% endblock %}>',
            'embedded' => '[{% block inner %}{% endblock %}]',
            'included' => '{{ "inc" }}',
        ],
        'render' => ['index'],
    ],
    'nested_blocks' => [
        'templates' => [
            'page' => '{% block a %}a{% block b %}b{% endblock %}{{ block("b") }}{% endblock %}',
        ],
        'render' => ['page'],
    ],
    'traits' => [
        'templates' => [
            'page' => '{% use "traits" %}{% block t %}{{ parent() }}!{% endblock %}',
            'traits' => '{% block t %}trait{% endblock %}',
        ],
        'render' => ['page'],
    ],
    'internal_name' => [
        'templates' => [
            'page' => '{% block __internal_x %}i{% endblock %}{% macro __internal_m() %}m{% endmacro %}{{ _self.__internal_m() }}',
        ],
        'render' => ['page'],
    ],
    'two_renders' => [
        'templates' => [
            'one' => '{% block a %}1{% endblock %}',
            'two' => '{% include "one" %}2',
        ],
        'render' => ['one', 'two'],
    ],
];

function tree(Profile $profile): array
{
    $children = [];
    foreach ($profile as $child) {
        $children[] = [
            'template' => $child->getTemplate(),
            'type' => $child->getType(),
            'name' => $child->getName(),
            'profiles' => tree($child),
        ];
    }

    return $children;
}

$out = [];
foreach ($scenarios as $name => $scenario) {
    $twig = new Environment(new ArrayLoader($scenario['templates']));
    $profile = new Profile();
    $twig->addExtension(new ProfilerExtension($profile));
    $outputs = [];
    foreach ($scenario['render'] as $template) {
        $outputs[] = $twig->render($template);
    }
    $out[] = [
        'name' => $name,
        'templates' => $scenario['templates'],
        'autoescape' => 'html',
        'render' => $scenario['render'],
        'outputs' => $outputs,
        'profiles' => tree($profile),
        'root_left' => $profile->getEndTime() > 0,
    ];
}

echo json_encode($out, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES), "\n";
