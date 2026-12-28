<?php
// What the kernel recorders share (twig_extra_bundle_kernel.php,
// twig_extra_bundle_integration.php):
//
// - kernel_project(): autoloads, from oracle/kernel/composer.json's vendor/
//   (the php-kernel service), only the packages a project requiring $required
//   has, recursively, as after `composer install --no-dev` of that
//   project, plus twig/cache-extra from this repository's upstream/; it
//   returns Composer's installed versions of those packages;
// - declared_classes(): every class, interface, trait and enum PHP has
//   declared (Composer's own left out), with what ReflectionClass says of
//   it, file paths written by $root.

require_once __DIR__.'/typed.php';

/** @param list<string> $required */
function kernel_project(array $required): array
{
    // The packages a project requiring only these has, recursively.
    $installed = json_decode(file_get_contents('/kernel/vendor/composer/installed.json'), true, 512, JSON_THROW_ON_ERROR);
    $packages = [];
    foreach ($installed['packages'] as $package) {
        $packages[$package['name']] = $package;
    }
    $kept = [];
    $pending = $required;
    while ($pending) {
        $name = array_shift($pending);
        if (isset($kept[$name]) || !isset($packages[$name])) {
            continue;
        }
        $kept[$name] = true;
        foreach (array_keys($packages[$name]['require'] ?? []) as $required) {
            $pending[] = $required;
        }
        // A package that provides or replaces another counts as it.
    }
    $vendorDir = '/kernel/vendor';
    $composerDir = $vendorDir.'/composer';
    require_once $composerDir.'/ClassLoader.php';
    require_once $composerDir.'/InstalledVersions.php';
    $keptDirs = [];
    foreach ($kept as $name => $_) {
        $keptDirs[] = realpath($composerDir.'/'.$packages[$name]['install-path']);
    }
    $isKept = static function (string $path) use ($keptDirs): bool {
        $real = realpath($path);
        if (false === $real) {
            return false;
        }
        foreach ($keptDirs as $dir) {
            if ($real === $dir || str_starts_with($real, $dir.DIRECTORY_SEPARATOR)) {
                return true;
            }
        }

        return false;
    };
    $keep = static fn (array $paths): array => array_values(array_filter($paths, $isKept));
    $loader = new Composer\Autoload\ClassLoader($vendorDir);
    foreach (require $composerDir.'/autoload_namespaces.php' as $prefix => $paths) {
        if ($paths = $keep($paths)) {
            $loader->set($prefix, $paths);
        }
    }
    foreach (require $composerDir.'/autoload_psr4.php' as $prefix => $paths) {
        if ($paths = $keep($paths)) {
            $loader->setPsr4($prefix, $paths);
        }
    }
    $loader->addClassMap(array_filter(require $composerDir.'/autoload_classmap.php', $isKept));
    // twig/cache-extra, whose CacheExtension makes TwigExtraExtension load
    // the "twig.cache" pool the tests look at (twig/extra-bundle's dev
    // dependency), is not in that install: it loads from this repository's
    // upstream/ (extra/cache-extra of the twig/twig v3.32.1 monorepo,
    // upstream.tsv).
    $loader->setPsr4('Twig\\Extra\\Cache\\', ['/work/upstream/twig/cache-extra/extra/cache-extra/']);
    $loader->register(true);
    $versions = require $composerDir.'/installed.php';
    $versions['versions'] = array_intersect_key($versions['versions'], $kept);
    $versions['versions']['twig/cache-extra'] = ['version' => '3.32.1.0'];
    Composer\InstalledVersions::reload($versions);
    foreach (require $composerDir.'/autoload_files.php' as $identifier => $file) {
        if ($isKept($file) && empty($GLOBALS['__composer_autoload_files'][$identifier])) {
            $GLOBALS['__composer_autoload_files'][$identifier] = true;
            require $file;
        }
    }

    return $versions;
}

function attributes_of(array $attributes): array
{
    $list = [];
    foreach ($attributes as $attribute) {
        try {
            $arguments = typed_value($attribute->getArguments());
        } catch (\Throwable $e) {
            $arguments = ['unsupported', $e->getMessage()];
        }
        $list[] = [$attribute->getName(), $arguments];
    }

    return $list;
}

function type_of(?ReflectionType $type): ?string
{
    return null === $type ? null : (string) $type;
}

function visibility(ReflectionMethod|ReflectionProperty $member): string
{
    return $member->isPublic() ? 'public' : ($member->isProtected() ? 'protected' : 'private');
}

function declared_classes(callable $root): array
{
    $names = array_merge(get_declared_classes(), get_declared_interfaces(), get_declared_traits());
    $seen = [];
    $classes = [];
    $queue = $names;
    while ($queue) {
        $name = array_shift($queue);
        if (isset($seen[strtolower($name)])) {
            continue;
        }
        $seen[strtolower($name)] = true;
        if (str_starts_with($name, 'Composer\\')) {
            continue;
        }
        $r = new ReflectionClass($name);
        $kind = $r->isEnum() ? 'enum' : ($r->isInterface() ? 'interface' : ($r->isTrait() ? 'trait' : 'class'));
        $parent = $r->getParentClass() ?: null;
        $interfaces = $r->isInterface() ? $r->getInterfaceNames() : array_values(array_diff($r->getInterfaceNames(), $parent?->getInterfaceNames() ?? []));
        foreach ([...$interfaces, ...$r->getTraitNames(), ...($parent ? [$parent->name] : [])] as $ancestor) {
            $queue[] = $ancestor;
        }
        if ($r->isInternal()) {
            $classes[] = ['name' => $r->name, 'kind' => $kind, 'internal' => true, 'parent' => $parent?->name, 'interfaces' => $interfaces];
            continue;
        }
        $methods = [];
        foreach ($r->getMethods() as $method) {
            if ($method->class !== $r->name) {
                continue;
            }
            $parameters = [];
            foreach ($method->getParameters() as $p) {
                $default = null;
                if ($p->isDefaultValueAvailable()) {
                    try {
                        $default = typed_value($p->getDefaultValue());
                    } catch (\Throwable $e) {
                        $default = ['unsupported', $e->getMessage()];
                    }
                }
                $parameters[] = [
                    'name' => $p->name,
                    'type' => type_of($p->getType()),
                    'default' => $default,
                    'optional' => $p->isOptional(),
                    'variadic' => $p->isVariadic(),
                    'reference' => $p->isPassedByReference(),
                    'attributes' => attributes_of($p->getAttributes()),
                ];
            }
            // The build-time port cannot run PHP, so the static hooks the
            // compiler passes call get their return value recorded here.
            $returns = null;
            if ($method->isStatic() && $method->isPublic() && !$method->isAbstract()
                && 0 === $method->getNumberOfRequiredParameters()
                && (in_array($method->name, ['getProvidedTypes', 'getSubscribedServices', 'getSubscribedEvents', 'getTemplate', 'getFormats'], true)
                    || str_starts_with($method->name, 'getDefault'))) {
                try {
                    $returns = typed_value($method->invoke(null));
                } catch (\Throwable $e) {
                    $returns = null;
                }
            }
            $methods[] = [
                'name' => $method->name,
                'returns' => $returns,
                'visibility' => visibility($method),
                'static' => $method->isStatic(),
                'abstract' => $method->isAbstract(),
                'parameters' => $parameters,
                'return' => type_of($method->getReturnType()),
                'doc' => $method->getDocComment() ?: null,
                'attributes' => attributes_of($method->getAttributes()),
            ];
        }
        $properties = [];
        foreach ($r->getProperties() as $property) {
            if ($property->class !== $r->name) {
                continue;
            }
            $properties[] = [
                'name' => $property->name,
                'visibility' => visibility($property),
                'static' => $property->isStatic(),
                'readonly' => $property->isReadOnly(),
                'type' => type_of($property->getType()),
                'attributes' => attributes_of($property->getAttributes()),
                'default' => $property->hasDefaultValue() ? typed_value($property->getDefaultValue()) : null,
            ];
        }
        $constants = [];
        foreach ($r->getReflectionConstants() as $constant) {
            if ($constant->class !== $r->name) {
                continue;
            }
            try {
                $constants[] = [$constant->name, typed_value($constant->getValue())];
            } catch (\Throwable $e) {
                $constants[] = [$constant->name, ['unsupported', $e->getMessage()]];
            }
        }
        $classes[] = [
            'name' => $r->name,
            'kind' => $kind,
            'internal' => false,
            'file' => $root($r->getFileName()),
            'abstract' => $r->isAbstract() && !$r->isInterface() && !$r->isTrait(),
            'final' => $r->isFinal(),
            'parent' => $parent?->name,
            'interfaces' => $interfaces,
            'traits' => $r->getTraitNames(),
            'doc' => $r->getDocComment() ?: null,
            'attributes' => attributes_of($r->getAttributes()),
            'methods' => $methods,
            'properties' => $properties,
            'constants' => $constants,
        ];
    }
    usort($classes, static fn ($a, $b) => strcmp($a['name'], $b['name']));

    return $classes;
}
