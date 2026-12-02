//! Input a server may decode from a request body: it errors, it never panics or aborts.

// Building hostile input with `format!` and `collect` reads clearest here.
#![allow(clippy::format_collect)]

use laravel_toon::{Error, Toon, ToonConfig};

fn lenient() -> Toon {
    Toon::new(ToonConfig {
        strict: false,
        ..ToonConfig::default()
    })
}

#[test]
fn a_line_of_only_tabs_is_blank() {
    assert_eq!(
        lenient().decode("a:\n\t").unwrap(),
        serde_json::json!({ "a": {} })
    );
    assert_eq!(
        lenient().decode("a: 1\n\t\t\nb: 2").unwrap(),
        serde_json::json!({ "a": 1, "b": 2 })
    );
}

/// Runs on a 2 MB stack, the size of a tokio worker thread.
fn decode_on_small_stack(toon: String, config: ToonConfig) -> Result<serde_json::Value, Error> {
    std::thread::Builder::new()
        .stack_size(2 * 1024 * 1024)
        .spawn(move || Toon::new(config).decode(&toon))
        .unwrap()
        .join()
        .unwrap()
}

#[test]
fn deep_field_groups_error_instead_of_overflowing_the_stack() {
    let toon = format!(
        "x[1]{{{}b{}}}:\n  1",
        "a{".repeat(10_000),
        "}".repeat(10_000)
    );

    assert!(matches!(
        decode_on_small_stack(toon, ToonConfig::default()),
        Err(Error::TooDeep(_))
    ));
}

#[test]
fn deep_indentation_errors_instead_of_overflowing_the_stack() {
    let toon: String = (0..10_000)
        .map(|depth| format!("{}k:\n", "  ".repeat(depth)))
        .collect();
    let tabs: String = (0..10_000)
        .map(|depth| format!("{}k:\n", "\t".repeat(depth)))
        .collect();

    assert!(matches!(
        decode_on_small_stack(toon, ToonConfig::default()),
        Err(Error::TooDeep(_))
    ));
    assert!(matches!(
        decode_on_small_stack(
            tabs,
            ToonConfig {
                strict: false,
                ..ToonConfig::default()
            }
        ),
        Err(Error::TooDeep(_))
    ));
}

#[test]
fn field_groups_share_the_depth_budget_with_indentation() {
    let half = laravel_toon::MAX_DEPTH / 2 + 1;
    let objects: String = (0..half)
        .map(|level| format!("{}k:\n", "  ".repeat(level)))
        .collect();
    let toon = format!(
        "{objects}{}x[1]{{{}b{}}}:\n{}1",
        "  ".repeat(half),
        "a{".repeat(half),
        "}".repeat(half),
        "  ".repeat(half + 1),
    );

    assert!(matches!(
        decode_on_small_stack(toon, ToonConfig::default()),
        Err(Error::TooDeep(_))
    ));
}

#[test]
fn nesting_up_to_the_limit_decodes() {
    let depth = laravel_toon::MAX_DEPTH;
    let groups = format!(
        "x[1]{{{}b{}}}:\n  1",
        "a{".repeat(depth - 1),
        "}".repeat(depth - 1)
    );
    let objects: String = (0..depth)
        .map(|level| format!("{}k:\n", "  ".repeat(level)))
        .collect();

    assert!(decode_on_small_stack(groups, ToonConfig::default()).is_ok());
    assert!(decode_on_small_stack(objects, ToonConfig::default()).is_ok());
}

#[test]
fn floats_use_the_closest_shortest_digits_as_php_does() {
    let toon = Toon::default();

    assert_eq!(
        toon.encode(&-1_395_960_639_997_221.2_f64).unwrap(),
        "-1395960639997221.2"
    );
    assert_eq!(
        toon.encode(&811_212_085_039_910.2_f64).unwrap(),
        "811212085039910.2"
    );
    assert_eq!(
        toon.encode(&251_268_343_567_354.12_f64).unwrap(),
        "251268343567354.12"
    );
}
