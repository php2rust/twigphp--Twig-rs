<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# php2rs-ext-iconv

PHP's `iconv($from, $to, $string)` as PHP 8.4.27 on glibc converts, for a
set of charsets. Written from answers recorded from PHP; no PHP or glibc
source code is used. MIT ([LICENSE](LICENSE)).

[Documentation](https://docs.rs/php2rs-ext-iconv) ·
[Source](https://github.com/php2rust/twigphp--Twig-rs/tree/main/ext/iconv)

```toml
[dependencies]
php2rs-ext-iconv = "0.1.0"
```

```rust
use php2rs_ext_iconv::iconv;

assert_eq!(iconv("UTF-8", "ISO-8859-1", "café".as_bytes()), Ok(b"caf\xe9".to_vec()));
```

| Contract | Evidence |
|---|---|
| `iconv()` between UTF-8, UTF-16 (`BE`, `LE`), UTF-32 (`BE`, `LE`), UCS-2, ASCII, ISO-8859-1, ISO-8859-15, Windows-1252 and ISO-2022-JP (names in any case, with the usual aliases): the result, or `Error::Illegal`/`Error::Incomplete` where PHP returns `false` (with `Error::notice()`, PHP's `E_NOTICE` text). Byte order marks: written by `UTF-16`/`UTF-32` (little-endian), read if present (else little-endian); `UCS-2` has none. ISO-2022-JP: ASCII, JIS-Roman and JIS X 0208 with glibc's table (no NEC/IBM rows, no half-width katakana), mode switches as glibc writes them | 4,800 recorded calls (`tests/data/iconv.json`, `oracle/recorders/iconv.php`, `scripts/record.sh iconv`) |
| Refused (`Error::Unsupported`): any other charset, `//TRANSLIT` and `//IGNORE`, and UTF-8 to UTF-8 of the old forms beyond U+10FFFF (glibc copies them) | Unit test; the recorded calls with other charsets are checked to be refused |

Dependency: `encoding_rs` for the JIS X 0208 index (checked against
glibc's answers pair by pair as it is used).
