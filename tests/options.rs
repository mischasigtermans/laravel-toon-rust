//! The token-saving options, with the output the PHP package gives for the same input.

// Test helpers take values so each case reads as one `json!` literal.
#![allow(clippy::needless_pass_by_value)]

use std::collections::HashMap;

use laravel_toon::{Omit, Toon, ToonConfig};
use serde_json::json;

fn encode(config: ToonConfig, value: serde_json::Value) -> String {
    Toon::new(config).encode(&value).unwrap()
}

#[test]
fn omitted_values_leave_objects_but_keep_their_table_cells() {
    let config = ToonConfig {
        omit: vec![Omit::All],
        ..ToonConfig::default()
    };

    assert_eq!(
        encode(
            config,
            json!({
                "name": "Alice", "email": null, "bio": "", "deleted": false,
                "rows": [{ "id": 1, "name": null }, { "id": 2, "name": "" }],
            })
        ),
        "name: Alice\nrows[2]{id,name}:\n  1,null\n  2,\"\"",
    );

    let value = json!({ "x": "", "y": false, "z": null });
    let only = |omit| {
        encode(
            ToonConfig {
                omit: vec![omit],
                ..ToonConfig::default()
            },
            value.clone(),
        )
    };
    assert_eq!(only(Omit::Empty), "y: false\nz: null");
    assert_eq!(only(Omit::False), "x: \"\"\nz: null");
}

#[test]
fn tables_start_at_the_configured_row_count() {
    let value = json!({ "r": [{ "a": 1 }, { "a": 2 }] });

    assert_eq!(
        encode(ToonConfig::default(), value.clone()),
        "r[2]{a}:\n  1\n  2"
    );
    assert_eq!(
        encode(
            ToonConfig {
                min_rows_for_table: 3,
                ..ToonConfig::default()
            },
            value
        ),
        "r[2]:\n  - a: 1\n  - a: 2",
    );
}

#[test]
fn keys_are_dropped_and_aliased_at_every_depth() {
    let config = ToonConfig {
        omit_keys: vec!["updated_at".into()],
        key_aliases: HashMap::from([("description".into(), "desc".into())]),
        ..ToonConfig::default()
    };

    assert_eq!(
        encode(
            config,
            json!({
                "user": { "description": "Dev", "updated_at": "x" },
                "rows": [{ "id": 1, "description": "a", "updated_at": "x" }],
            })
        ),
        "user:\n  desc: Dev\nrows[1]{id,desc}:\n  1,a",
    );
}

#[test]
fn an_alias_never_overwrites_a_key_the_object_has() {
    let config = ToonConfig {
        key_aliases: HashMap::from([("long".into(), "a".into()), ("longer".into(), "a".into())]),
        ..ToonConfig::default()
    };
    let toon = encode(
        config,
        json!({ "a": 1, "long": 2, "inner": { "long": 3, "longer": 4 } }),
    );

    assert_eq!(toon, "a: 1\nlong: 2\ninner:\n  a: 3\n  longer: 4");
    assert_eq!(
        laravel_toon::decode(&toon).unwrap(),
        json!({ "a": 1, "long": 2, "inner": { "a": 3, "longer": 4 } }),
    );
}

#[test]
fn values_are_formatted_truncated_and_rounded() {
    let config = ToonConfig {
        date_format: Some("%d/%m/%Y".into()),
        truncate_strings: Some(10),
        number_precision: Some(2),
        ..ToonConfig::default()
    };

    // Rounding works on the decimal form, half away from zero, as PHP's round() does:
    // 1.005 is stored as 1.00499..., which naive float rounding turns into 1.
    assert_eq!(
        encode(
            config,
            json!({ "at": "2024-01-15T14:30:00+00:00", "bio": "Héllo world!", "a": 1.005, "b": 99.999, "c": 1e20 })
        ),
        "at: 15/01/2024\nbio: Héllo worl...\na: 1.01\nb: 100\nc: 100000000000000000000",
    );
}
