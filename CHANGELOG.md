# Changelog

## [0.5.0] - 2026-12-27

**Changed**
- Requires laravel-rust 0.7.

## [0.4.0] - 2026-12-26

**Changed**
- Requires laravel-rust 0.5.
- Passes the `v4.4.0` spec test suite: 564 fixtures.
- Non-strict decoding recovers only from what the spec names: wrong lengths, duplicate keys, uneven or tab indentation, blank lines, and a nested block that is indented too deep. It now errors on malformed headers, wrong row widths and lines nested under a plain value. It used to skip or guess those.
- A space between a field name and its nested group errors.
- Large floats encode with their shortest digits: `123456789012345680000`, not `123456789012345683968`.
- A string that starts with U+FEFF is quoted only as the root value, where a decoder would drop that character.
- The README and the crate description compare token use with compact JSON. They used to say "about half the tokens", which holds for flat records against pretty-printed JSON.

**Fixed**
- An unquoted field name that holds a delimiter inside quotes, such as `x"a,b"`, decodes. It used to error.

## [0.3.0] - 2026-12-04

**Changed**
- Requires laravel-rust 0.2.

## [0.2.0] - 2026-12-02

**Changed**
- Whole numbers written with a fraction or exponent, such as `1.5e3` or `9007199254740993.0`, decode exactly to an integer when they fit `i64` or `u64`.
- A number beyond `f64`'s range, such as `1e400`, decodes to its token as a string instead of `null`.
- Content after a root array, `[]` or a root object's last field errors in non-strict mode too.
- An `indent` of 0 errors with `Error::InvalidConfig`.
- Nested field groups count toward `MAX_DEPTH`.
- Passes the `v4.1.3` spec test suite: 590 fixtures.

**Fixed**
- A string that starts with U+FEFF is quoted, so `\u{FEFF}true` no longer decodes as `true`.
- Header field lists accept spaces around names, literal names such as `2key` and `x:y`, and quoted names.
- A float that `number_precision` rounds past `f64::MAX` encodes as `null`.

## [0.1.2] - 2026-12-02

**Fixed**
- A key alias no longer replaces a key the object already has, which gave output the decoder refused.

## [0.1.1] - 2026-12-01

**Changed**
- Every `Error` variant and `Diff` field is documented on docs.rs.
- The encoder's integer conversions are checked instead of cast.
- CI runs on Linux, macOS and Windows, on Rust 1.99, and runs a security audit.

## [0.1.0] - 2026-12-01

TOON v4.1 for Laravel for Rust, ported from [laravel-toon](https://github.com/mischasigtermans/laravel-toon) 2.0 for PHP.

**Added**
- `encode`, `decode`, `decode_as`, `diff` and `only`, which use the application's config inside the application and the defaults outside it.
- `Toon`, which encodes and decodes with a config of your own.
- `ToToon`, which adds `to_toon` to every serializable value, such as models and pages.
- `ToonResponse`, which answers a request with `text/toon; charset=utf-8`.
- `ToonServiceProvider` and `ToonConfig`, with every option of the PHP package. `date_format` takes a strftime format.
- Tabular arrays, nested field groups, keyed tables, list form, inline primitive arrays, comma, tab and pipe delimiters, and comment skipping, per the spec.
- Decoding stops at `MAX_DEPTH` (256) levels of nesting with `Error::TooDeep`, so a hostile request body can't exhaust the stack.
- The official spec test suite, all 538 fixtures, runs with `cargo test`.
