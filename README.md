# Laravel TOON for Rust

[![crates.io](https://img.shields.io/crates/v/laravel-toon-rust.svg?style=flat-square)](https://crates.io/crates/laravel-toon-rust)
[![docs.rs](https://img.shields.io/docsrs/laravel-toon-rust?style=flat-square)](https://docs.rs/laravel-toon-rust)

[TOON](https://toonformat.dev/) for [Laravel for Rust](https://laravel.com/rust). TOON writes lists of records as tables, which take about a third fewer tokens than compact JSON when you send them to an LLM. [Nested data that doesn't fit a table](https://github.com/toon-format/toon/blob/main/benchmarks/results/token-efficiency.md) can take more. The crate passes all 564 fixtures of the [TOON v4.4 spec](https://github.com/toon-format/spec/blob/v4.4.0/SPEC.md) test suite, and writes the same TOON as [laravel-toon](https://github.com/mischasigtermans/laravel-toon) for PHP, apart from the differences under [Notes](#notes).

Try it live on [mischa.sigtermans.me](https://mischa.sigtermans.me/project/laravel-toon-rust#demo).

## Installation

Requires Rust 1.99.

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

## Usage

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

Anything that implements `Serialize` encodes, and `decode_as::<T>()` decodes into a type of your own. Every serializable value also has `to_toon`:

```rust
use laravel_toon::ToToon;

#[derive(serde::Serialize)]
struct User {
    id: u64,
    name: String,
}

assert_eq!(User { id: 1, name: "Alice".into() }.to_toon()?, "id: 1\nname: Alice");
# Ok::<(), laravel_toon::Error>(())
```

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
```

`diff` measures the saving, and `only` encodes the keys you name:

```rust
use serde_json::json;

let users = json!([
    { "id": 1, "name": "Alice", "password": "secret" },
    { "id": 2, "name": "Bob", "password": "hunter2" },
]);

assert_eq!(laravel_toon::diff(&users)?.savings_percent, 37.5);
assert_eq!(laravel_toon::only(&users, &["id", "name"])?, "[2]{id,name}:\n  1,Alice\n  2,Bob");
# Ok::<(), laravel_toon::Error>(())
```

These helpers use the application's config, or the defaults outside the application. `Toon::new(config)` uses a config of your own.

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
| `omit` | `[]` | Leave `Null` values, `Empty` strings, `False`, or `All` three out of objects. Table cells keep them. |
| `omit_keys` | `[]` | Keys to leave out at every depth. |
| `key_aliases` | `{}` | Shorter names for keys. An alias the object already has as a key is skipped. |
| `date_format` | `None` | A [strftime](https://docs.rs/jiff/latest/jiff/fmt/strtime/index.html) format for strings that start with an ISO 8601 date: PHP's `Y-m-d` is `%Y-%m-%d`. |
| `truncate_strings` | `None` | The most characters a string keeps, followed by `...`. |
| `number_precision` | `None` | The most decimal places a float keeps, rounded half away from zero. |

## Notes

- Whole numbers decode to `i64` or `u64` when they fit, other numbers to `f64`. A number beyond `f64`'s range, such as `1e400`, decodes to its token as a string.
- Decoding errors past 256 levels of nesting (`MAX_DEPTH`), so a hostile request body can't exhaust the stack.
- Two values encode differently in laravel-toon for PHP. An object whose keys count up from `0` stays an object here and becomes a list in PHP. An integer beyond `i64::MAX` keeps every digit here and is rounded to a float in PHP.
- Non-strict mode accepts wrong lengths, duplicate keys (the last one wins), uneven or tab indentation, blank lines inside arrays, and a nested block that is indented too deep. Everything else still errors, such as a malformed header or a row with too few cells.

## License

MIT
