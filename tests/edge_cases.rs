//! Edge cases where an earlier release lost data or misread a document.

use laravel_toon::{Error, Toon, ToonConfig};
use serde_json::json;

fn lenient() -> Toon {
    Toon::new(ToonConfig {
        strict: false,
        ..ToonConfig::default()
    })
}

#[test]
fn a_root_string_starting_with_a_byte_order_mark_is_quoted() {
    let toon = Toon::default();
    let encoded = toon.encode("\u{FEFF}true").unwrap();

    assert_eq!(encoded, "\"\u{FEFF}true\"");
    assert_eq!(toon.decode(&encoded).unwrap(), json!("\u{FEFF}true"));

    let nested = json!({ "a": "\u{FEFF}x" });
    let encoded = toon.encode(&nested).unwrap();

    assert_eq!(encoded, "a: \u{FEFF}x");
    assert_eq!(toon.decode(&encoded).unwrap(), nested);
}

#[test]
fn whole_numbers_decode_exactly_whatever_their_spelling() {
    let toon = Toon::default();

    for spelling in [
        "9007199254740993",
        "9007199254740993.0",
        "90071992547409930e-1",
        "9.007199254740993e15",
    ] {
        assert_eq!(
            toon.decode_as::<i64>(spelling).unwrap(),
            9_007_199_254_740_993,
            "{spelling}"
        );
    }

    assert_eq!(
        toon.decode_as::<i64>("-9223372036854775808.000").unwrap(),
        i64::MIN
    );
    assert_eq!(
        toon.decode_as::<u64>("1844674407370955161.5e1").unwrap(),
        u64::MAX
    );
    assert_eq!(toon.decode("-0.0e5").unwrap(), json!(0));
    assert_eq!(toon.decode("1.5").unwrap(), json!(1.5));
    assert_eq!(
        toon.decode("1e19").unwrap(),
        json!(10_000_000_000_000_000_000_u64)
    );
    assert_eq!(toon.decode("1e20").unwrap(), json!(1e20));
}

#[test]
fn a_number_beyond_f64_keeps_its_token_as_a_string() {
    assert_eq!(Toon::default().decode("1e400").unwrap(), json!("1e400"));
    assert_eq!(
        lenient().decode("a: -1e400").unwrap(),
        json!({ "a": "-1e400" })
    );
}

#[test]
fn rounding_past_f64_max_encodes_null() {
    let toon = Toon::new(ToonConfig {
        number_precision: Some(-308),
        ..ToonConfig::default()
    });

    assert_eq!(toon.encode(&f64::MAX).unwrap(), "null");
    assert_eq!(toon.encode(&-f64::MAX).unwrap(), "null");
}

#[test]
fn content_after_a_root_array_errors_in_both_modes() {
    for toon in [Toon::default(), lenient()] {
        assert!(matches!(
            toon.decode("[2]: 1,2\njunk"),
            Err(Error::TrailingContent(2))
        ));
        assert!(matches!(
            toon.decode("[]\njunk"),
            Err(Error::TrailingContent(2))
        ));
    }
}

#[test]
fn field_names_are_literal_tokens_or_unescaped_quoted_names() {
    let toon = Toon::default();

    assert_eq!(
        toon.decode("x[1]{2key,x:y}:\n  1,2").unwrap(),
        json!({ "x": [{ "2key": 1, "x:y": 2 }] })
    );
    assert_eq!(
        toon.decode("x[1]{ a , n{x} , b }:\n  1,2,3").unwrap(),
        json!({ "x": [{ "a": 1, "n": { "x": 2 }, "b": 3 }] })
    );
    assert_eq!(
        toon.decode("x[1]{a, \"b-c\", \"d:\\\"e\"}:\n  1,2,3")
            .unwrap(),
        json!({ "x": [{ "a": 1, "b-c": 2, "d:\"e": 3 }] })
    );
    assert!(matches!(
        toon.decode("x[1]{a,n{b},a}:\n  1,2,3"),
        Err(Error::DuplicateKey(key)) if key == "a"
    ));
    assert!(matches!(
        toon.decode("x[1|]{a,b}:\n  1,2"),
        Err(Error::MalformedHeader)
    ));
}

#[test]
fn an_indent_of_zero_errors() {
    let toon = Toon::new(ToonConfig {
        indent: 0,
        ..ToonConfig::default()
    });

    assert!(matches!(
        toon.encode(&json!({ "a": { "b": 1 } })),
        Err(Error::InvalidConfig(_))
    ));
    assert!(matches!(toon.decode("a: 1"), Err(Error::InvalidConfig(_))));
}

#[test]
fn a_quoted_span_inside_an_unquoted_field_name_stays_in_the_name() {
    let value = laravel_toon::decode("x[1]{a\"b\"}:\n  1").unwrap();

    assert_eq!(value, json!({ "x": [{ "a\"b\"": 1 }] }));

    let value = laravel_toon::decode("x[1|]{a\"b,c|d\"|e}:\n  1|2").unwrap();

    assert_eq!(value, json!({ "x": [{ "a\"b,c|d\"": 1, "e": 2 }] }));
}
