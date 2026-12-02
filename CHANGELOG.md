# Changelog

All notable changes to this project are documented in this file.

## Unreleased

**Changed**
- A number that overflows `f64`, such as `1e400`, decodes to its token as a string instead of `null`.
- Content after a root array, `[]` or a root object's last field errors in non-strict mode too, as it already did in strict mode.
- An `indent` of 0 errors with `Error::InvalidConfig` when encoding or decoding, instead of flattening nested objects.
- Nested field groups count toward `MAX_DEPTH` together with the indentation of their header line.
- A whole number written with a fraction or exponent, such as `1.5e3`, decodes to an integer, `1500`, instead of a float, `1500.0`, when the value fits `i64` or `u64`.
- The spec test suite is the `v4.1.3` release: 590 fixtures.

**Fixed**
- A string that starts with U+FEFF is quoted, so a root string like `\u{FEFF}true` no longer decodes as `true`.
- A whole number written with a fraction or exponent, such as `9007199254740993.0` or `90071992547409930e-1`, decodes exactly instead of through `f64`, when it fits `i64` or `u64`.
- Header field lists accept spaces around each name, literal names such as `2key` and `x:y`, and a quoted name after a space, which kept its quotes.
- With `number_precision` low enough to round a float past `f64::MAX`, the float encodes as `null`, like other non-finite numbers, instead of an unspecified number.
- Strict decoding finds a repeated field name in linear time.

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
