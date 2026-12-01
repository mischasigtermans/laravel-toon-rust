//! Runs every fixture of the official TOON spec test suite (toon-format/spec 4.1.1, MIT),
//! vendored in `tests/fixtures`.

// The outcome table lists every case, with one arm per case.
#![allow(clippy::match_same_arms, clippy::semicolon_if_nothing_returned)]

use std::fs;
use std::path::Path;

use laravel_toon::{Delimiter, Toon, ToonConfig};
use serde_json::Value;

fn config(options: Option<&Value>) -> ToonConfig {
    let mut config = ToonConfig::default();
    let Some(options) = options else {
        return config;
    };

    if let Some(delimiter) = options["delimiter"].as_str() {
        config.delimiter = match delimiter {
            "\t" => Delimiter::Tab,
            "|" => Delimiter::Pipe,
            _ => Delimiter::Comma,
        };
    }

    if let Some(indent) = options["indentSize"].as_u64() {
        config.indent = usize::try_from(indent).unwrap();
    }

    if let Some(strict) = options["strict"].as_bool() {
        config.strict = strict;
    }

    config
}

/// JSON equality where numbers compare by value, so `1500` equals `1.5e3`.
fn same(left: &Value, right: &Value) -> bool {
    match (left, right) {
        (Value::Number(l), Value::Number(r)) => l.as_f64() == r.as_f64(),
        (Value::Array(l), Value::Array(r)) => {
            l.len() == r.len() && l.iter().zip(r).all(|(l, r)| same(l, r))
        }
        (Value::Object(l), Value::Object(r)) => {
            l.len() == r.len()
                && l.iter()
                    .zip(r)
                    .all(|((lk, lv), (rk, rv))| lk == rk && same(lv, rv))
        }
        _ => left == right,
    }
}

#[test]
fn conforms_to_the_toon_spec() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let mut failures = Vec::new();
    let mut count = 0;

    for category in ["encode", "decode"] {
        let mut files: Vec<_> = fs::read_dir(root.join(category))
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect();
        files.sort();

        for file in files {
            let fixture: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
            let name = file.file_stem().unwrap().to_string_lossy().into_owned();

            for test in fixture["tests"].as_array().unwrap() {
                count += 1;
                let toon = Toon::new(config(test.get("options")));
                let label = format!("{category}/{name} › {}", test["name"].as_str().unwrap());
                let should_error = test["shouldError"].as_bool().unwrap_or(false);

                let outcome = if category == "encode" {
                    toon.encode(&test["input"]).map(Value::String)
                } else {
                    toon.decode(test["input"].as_str().unwrap())
                };

                match (outcome, should_error) {
                    (Ok(actual), true) => {
                        failures.push(format!("{label}\n  expected an error, got {actual}"))
                    }
                    (Err(_), true) => {}
                    (Err(error), false) => {
                        failures.push(format!("{label}\n  unexpected error: {error}"))
                    }
                    (Ok(actual), false) if !same(&actual, &test["expected"]) => {
                        failures.push(format!(
                            "{label}\n  expected {}\n  actual   {actual}",
                            test["expected"]
                        ));
                    }
                    (Ok(_), false) => {}
                }
            }
        }
    }

    assert!(
        failures.is_empty(),
        "{} of {count} fixtures failed:\n\n{}",
        failures.len(),
        failures.join("\n\n")
    );
    assert_eq!(count, 538, "the vendored suite has 538 fixtures");
}
