<?php
// The PHP constants that the port's `constant` function and test know by
// themselves (builtin_constant() in src/runtime/core.rs), name => value
// as PHP gives them (tests/data/constants.json, scripts/record.sh
// twig-constants).
//
// Every E_* constant of PHP is recorded except E_STRICT, which is
// deprecated since PHP 8.4: reading it triggers a deprecation.

$names = array_filter(
    array_keys(get_defined_constants()),
    fn (string $name): bool => str_starts_with($name, 'E_') && 'E_STRICT' !== $name,
);
array_push(
    $names,
    'PHP_EOL',
    'PHP_INT_MAX',
    'PHP_INT_MIN',
    'PHP_INT_SIZE',
    'PHP_VERSION_ID',
    'M_PI',
    'DATE_W3C',
    'DATE_ATOM',
    'DATE_RFC3339',
    'ENT_QUOTES',
    'JSON_PRETTY_PRINT',
    'JSON_UNESCAPED_SLASHES',
    'JSON_UNESCAPED_UNICODE',
    'JSON_THROW_ON_ERROR',
    'JSON_HEX_TAG',
    'ArrayObject::STD_PROP_LIST',
    'ArrayObject::ARRAY_AS_PROPS',
);

$values = [];
foreach ($names as $name) {
    $values[$name] = constant($name);
}

echo json_encode($values, JSON_PRETTY_PRINT | JSON_PRESERVE_ZERO_FRACTION | JSON_UNESCAPED_SLASHES | JSON_THROW_ON_ERROR), "\n";
