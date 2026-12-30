<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# php2rs-twigphp-cache-extra

A port of twig/cache-extra (`extra/cache-extra` of the twig/twig v3.32.1
monorepo, `8e37d923`): the `{% cache %}` tag. MIT; Twig source copyright
Fabien Potencier. Unofficial, not affiliated with or endorsed by Twig or
Symfony.

```twig
{% cache "city;v1" ttl(3600) tags(["cities"]) %}{{ city }}{% endcache %}
```

| Contract | Source | Evidence |
|---|---|---|
| `CacheTokenParser`: the key, `ttl()` and `tags()` with exactly one argument each (a later one replaces an earlier one), their syntax errors, `endcache`; the output is printed raw | `TokenParser/CacheTokenParser.php` | `tests/functional_test.rs`; the edge-case templates |
| `CacheNode`: the body captured raw, compiled through twig's `Extension::compile_node()`; on a miss the callback tags the item, sets its lifetime, then renders the body on copies of the context and the macros | `Node/CacheNode.php` | the fixtures and the edge-case templates |
| `CacheRuntime` over a symfony-cache pool (`Rc<dyn CacheInterface<Item = CacheItem>>`), `getCache()`; the key coerced to a string as `get(string $key)` does in PHP's coercive mode | `CacheRuntime.php` | the edge-case templates (`null`, arrays, bools, floats, invalid keys, `ttl` and `tags` errors) |
| `CacheExtension` | `CacheExtension.php` | all of the above |

`tests/data/cache_extra.json` holds what PHP 8.4.27 with symfony/cache's
`ArrayAdapter` gave for FunctionalTest's templates, 49 edge-case templates
and the four fixtures (`scripts/record.sh twig-cache-extra`).

`CacheRuntime::new()` also takes the pool's PHP class, which PHP's
`TypeError` for a key that is not a string names
(`Symfony\Component\Cache\Adapter\ArrayAdapter::get(): Argument #1 ($key)
must be of type string, null given`).
