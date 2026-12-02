# Changelog

All notable changes to this project are documented in this file.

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
