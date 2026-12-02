# Laravel TOON for Rust

[![crates.io](https://img.shields.io/crates/v/laravel-toon-rust.svg?style=flat-square)](https://crates.io/crates/laravel-toon-rust)
[![docs.rs](https://img.shields.io/docsrs/laravel-toon-rust?style=flat-square)](https://docs.rs/laravel-toon-rust)

[TOON](https://toonformat.dev/) for [Laravel for Rust](https://laravel.com/rust), with full [TOON v4.1 specification](https://github.com/toon-format/spec/blob/v4.1.3/SPEC.md) compliance. It passes all 590 fixtures of the official spec test suite.

TOON (Token-Oriented Object Notation) is a compact, YAML-like format for sending data to LLMs. It encodes the JSON data model in about half the tokens.

This is the Rust edition of [laravel-toon](https://github.com/mischasigtermans/laravel-toon) for PHP. For the same data and config, both write the same TOON.

## Installation

Requires Rust 1.99 and `laravel-rust` 0.1.

```sh
cargo add laravel-toon-rust
```

The crate is imported as `laravel_toon`. Register its service provider:

```rust,no_run
use laravel::Application;
use laravel_toon::ToonServiceProvider;

fn main() -> std::process::ExitCode {
    Application::configure()
        .with_providers(|providers| {
            providers.add(ToonServiceProvider);
        })
        .run()
}
```

## Quick start

```rust
use serde_json::json;

let data = json!({
    "users": [
        { "id": 1, "name": "Alice", "active": true },
        { "id": 2, "name": "Bob", "active": false },
    ],
});

let toon = laravel_toon::encode(&data)?;

assert_eq!(toon, "users[2]{id,name,active}:\n  1,Alice,true\n  2,Bob,false");
assert_eq!(laravel_toon::decode(&toon)?, data);
# Ok::<(), laravel_toon::Error>(())
```

```text
users[2]{id,name,active}:
  1,Alice,true
  2,Bob,false
```

Anything that implements `Serialize` encodes: models, pages, your own structs. `decode_as::<T>()` decodes into a type of your own.

### `to_toon`

Every serializable value has `to_toon`, like `toToon()` on an Eloquent model in PHP:

```rust
use laravel_toon::ToToon;

#[derive(serde::Serialize)]
struct User {
    id: u64,
    name: String,
}

let user = User { id: 1, name: "Alice".into() };

assert_eq!(user.to_toon()?, "id: 1\nname: Alice");
# Ok::<(), laravel_toon::Error>(())
```

### TOON responses

Return a `ToonResponse` from a handler to answer with `text/toon; charset=utf-8`:

```rust
use laravel::model::model;
use laravel::prelude::*;
use laravel_toon::ToonResponse;

#[model]
pub struct Product {
    pub id: i64,
    pub name: String,
}

async fn index() -> laravel::Result<ToonResponse<Vec<Product>>> {
    Ok(ToonResponse(Product::query().get().await?))
}

fn web(route: &mut Router) {
    route.get("/products", index);
}
```

Inside the application, `encode`, `decode`, `to_toon` and `ToonResponse` use the application's config, and outside it the defaults. `Toon::new(config)` encodes and decodes with a config of your own.

## Features

### Tabular format

Arrays of uniform objects become tables:

```text
[2]{id,name,role}:
  1,Alice,admin
  2,Bob,user
```

### Nested field groups

Nested objects that share one shape stay in the table. The header describes the nesting, and rows stay flat:

```text
[2]{id,author{name,email}}:
  1,Jane,jane@example.com
  2,John,john@example.com
```

Groups nest to any depth. Keys containing dots stay literal keys.

### Keyed tables

Objects whose values are uniform objects become a table whose rows carry their own keys:

```text
servers[2:]{host,port}:
  alpha: a.example.com,8080
  beta: b.example.com,9090
```

### List format

Arrays whose objects differ in shape use list form:

```text
[2]:
  - id: 1
    author:
      name: Jane
  - id: 2
    author:
      name: John
      email: john@example.com
```

### More

- Primitive arrays go on one line: `tags[3]: a,b,c`.
- Strings are quoted only when they must be, with `\n`, `\r`, `\t`, `\"`, `\\` and `\uXXXX` escapes.
- The decoder skips full-line `#` comments. The encoder never writes them.
- Integers, floats, booleans and `null` survive the round trip.
- Decoding errors past 256 levels of nesting (`MAX_DEPTH`), so a hostile request body can't exhaust the stack.

## Configuration

Change the config in `with_config`:

```rust
use laravel::Application;
use laravel_toon::{Delimiter, Omit, ToonConfig, ToonServiceProvider};

Application::configure()
    .with_providers(|providers| {
        providers.add(ToonServiceProvider);
    })
    .with_config(|config, _| {
        let toon = config.section_mut::<ToonConfig>();
        toon.delimiter = Delimiter::Tab;
        toon.omit = vec![Omit::Null, Omit::Empty];
        toon.omit_keys = vec!["created_at".into(), "updated_at".into()];
        toon.key_aliases.insert("description".into(), "desc".into());
    });
```

| Option | Default | What it does |
|---|---|---|
| `min_rows_for_table` | `1` | Arrays with fewer rows use list form. Above 1 the output no longer conforms to the spec. |
| `indent` | `2` | Spaces per indentation level. Must be at least 1. |
| `delimiter` | `Comma` | `Comma`, `Tab` or `Pipe` between values. Tab and pipe save quoting when values hold commas. |
| `strict` | `true` | Decoding errors on length and width mismatches, malformed headers, duplicate keys and indentation errors. |
| `omit` | `[]` | Leave `Null` values, `Empty` strings, `False`, or `All` three out of objects. Table cells keep them, so columns stay aligned. |
| `omit_keys` | `[]` | Keys to leave out at every depth. |
| `key_aliases` | `{}` | Shorter names for keys, in objects and table headers. An alias the object already has as a key is skipped. |
| `date_format` | `None` | A [strftime](https://docs.rs/jiff/latest/jiff/fmt/strtime/index.html) format, such as `"%Y-%m-%d"`, for strings that start with an ISO 8601 date. |
| `truncate_strings` | `None` | The most characters a string keeps, followed by `...`. |
| `number_precision` | `None` | The most decimal places a float keeps, rounded half away from zero. |

`date_format` takes a strftime format, so PHP's `Y-m-d` is `%Y-%m-%d` here.

## Utilities

Measure the saving:

```rust
use serde_json::json;

let users = json!([
    { "id": 1, "name": "Alice", "email": "alice@example.com" },
    { "id": 2, "name": "Bob", "email": "bob@example.com" },
]);

let diff = laravel_toon::diff(&users)?;

assert_eq!(diff.json_chars, 101);
assert_eq!(diff.toon_chars, 71);
assert_eq!(diff.savings_percent, 29.7);
# Ok::<(), laravel_toon::Error>(())
```

Encode only some keys, in the order you give them:

```rust
use serde_json::json;

let users = json!([
    { "id": 1, "name": "Alice", "password": "secret" },
    { "id": 2, "name": "Bob", "password": "hunter2" },
]);

assert_eq!(laravel_toon::only(&users, &["id", "name"])?, "[2]{id,name}:\n  1,Alice\n  2,Bob");
# Ok::<(), laravel_toon::Error>(())
```

## Coming from PHP

| PHP | Rust |
|---|---|
| `Toon::encode($data)`, `toon_encode($data)` | `laravel_toon::encode(&data)?` |
| `Toon::decode($toon)`, `toon_decode($toon)` | `laravel_toon::decode(&toon)?` or `decode_as::<T>(&toon)?` |
| `$model->toToon()`, `$collection->toToon()` | `value.to_toon()?` |
| `Toon::diff($data)`, `Toon::only($data, $keys)` | `laravel_toon::diff(&data)?`, `laravel_toon::only(&data, &keys)?` |
| `config/toon.php` | `ToonConfig` in `with_config` |

## Spec compliance

Targets `toon-spec: 4.1`.

CI runs all 590 fixtures of the official [TOON spec test suite](https://github.com/toon-format/spec/tree/v4.1.3/tests) from the `v4.1.3` release tag: 185 encode and 405 decode. They're vendored in `tests/fixtures` (MIT), and CI checks them against the tag on every run.

Host-type mapping:

- Anything that implements `Serialize` encodes through its `serde_json` form, so dates encode as whatever string their `Serialize` writes.
- Objects decode to `serde_json::Map` with key order preserved, integers to `i64`, `u64` above `i64::MAX`, and `f64` beyond that. A whole number written with a fraction or exponent, such as `9007199254740993.0` or `1.5e3`, decodes exactly to `i64` or `u64` when it fits.
- A number beyond `f64`'s range, such as `1e400`, decodes to its token as a string, `"1e400"`, in strict and non-strict mode.
- In non-strict mode, each leading tab counts as one indentation level.

## Testing

```sh
cargo test
```

The suite runs the spec fixtures, the package's own tests and every example in this README.

## Credits

- [Mischa Sigtermans](https://github.com/mischasigtermans)

## License

MIT
