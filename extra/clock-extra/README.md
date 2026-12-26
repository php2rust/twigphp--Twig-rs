# php2rs-twigphp-clock-extra

A port of `twig/clock-extra` v3.32.0 (`bb46d0ab`) for the
[php2rs-twigphp-twig](../..) compiler and runtime (library name
`twig_clock_extra`). twig/clock-extra is copyright (c) Fabien Potencier, MIT
([LICENSE](LICENSE)). Unofficial, not affiliated with or endorsed by Twig
or Symfony.

```rust
// new ClockExtension($clock); without a clock, the system time
let extension = ClockExtension::new(Some(Rc::new(clock)));
```

```twig
{{ now()|date("H:i") }} {{ event.date < today() ? "past" : "to come" }}
```

## Contract

| Contract | Source | Evidence |
|---|---|---|
| `ClockExtension`: `now()`, the time of the PSR-20 clock (or the system's) in Twig's time zone; `today()`, the start of that day in the same zone, also on a day whose midnight is skipped or comes twice | `ClockExtension.php` | ClockExtensionTest (9 of 9); `today_in_a_zone_with_negative_dst` |
| The functions through `AttributeExtension`, with the clock extension as a runtime (`callables::attribute_extension()`) | `ClockExtension.php` (`#[AsTwigFunction]`) | `testExtensionCanBeLoadedAsARuntime` |
