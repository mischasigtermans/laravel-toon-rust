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
