use std::collections::HashSet;

use jiff::fmt::strtime::BrokenDownTime;
use jiff::fmt::temporal::{Pieces, PiecesOffset};
use serde_json::{Map, Value};
use std::fmt::Write as _;

use crate::config::{Delimiter, Omit, ToonConfig};

/// The shared field tree of uniform objects: each field with its nested group, if it has one.
struct Shape(Vec<(String, Option<Shape>)>);

pub(crate) struct Encoder<'a> {
    config: &'a ToonConfig,
    delimiter: char,
    omit_keys: HashSet<&'a str>,
    omit_null: bool,
    omit_empty: bool,
    omit_false: bool,
}

impl<'a> Encoder<'a> {
    pub(crate) fn new(config: &'a ToonConfig) -> Self {
        let omits = |kind| {
            config
                .omit
                .iter()
                .any(|omit| *omit == kind || *omit == Omit::All)
        };

        Self {
            config,
            delimiter: config.delimiter.as_char(),
            omit_keys: config.omit_keys.iter().map(String::as_str).collect(),
            omit_null: omits(Omit::Null),
            omit_empty: omits(Omit::Empty),
            omit_false: omits(Omit::False),
        }
    }

    pub(crate) fn encode(&self, value: &Value) -> String {
        let value = self.normalize(value);

        let lines = match &value {
            Value::Array(items) if items.is_empty() => return "[]".into(),
            Value::Array(items) => self.array_lines("", items, 0, false),
            Value::Object(object) => match self.keyed_shape(object) {
                Some(shape) => self.keyed_lines("", object, &shape, 0),
                None => self.object_lines(object, 0),
            },
            primitive => return self.encode_primitive(primitive),
        };

        lines.join("\n")
    }

    /// Drops the omitted keys and renames the aliased ones at every depth. An alias the object
    /// already has, or has taken, is skipped, so the output never holds the same key twice.
    fn normalize(&self, value: &Value) -> Value {
        match value {
            Value::Array(items) => {
                Value::Array(items.iter().map(|item| self.normalize(item)).collect())
            }
            Value::Object(object) => {
                let mut normalized = Map::new();

                for (key, value) in object
                    .iter()
                    .filter(|(key, _)| !self.omit_keys.contains(key.as_str()))
                {
                    let key = match self.config.key_aliases.get(key) {
                        Some(alias)
                            if !object.contains_key(alias) && !normalized.contains_key(alias) =>
                        {
                            alias
                        }
                        _ => key,
                    };
                    normalized.insert(key.clone(), self.normalize(value));
                }

                Value::Object(normalized)
            }
            primitive => primitive.clone(),
        }
    }

    fn object_lines(&self, object: &Map<String, Value>, depth: usize) -> Vec<String> {
        object
            .iter()
            .filter(|(_, value)| !self.should_omit(value))
            .flat_map(|(key, value)| self.field_lines(key, value, depth))
            .collect()
    }

    fn field_lines(&self, key: &str, value: &Value, depth: usize) -> Vec<String> {
        let indent = self.indent(depth);
        let key = encode_key(key);

        match value {
            Value::Object(object) if object.is_empty() => vec![format!("{indent}{key}:")],
            Value::Object(object) => {
                if let Some(shape) = self.keyed_shape(object) {
                    return self.keyed_lines(&key, object, &shape, depth);
                }

                let mut lines = vec![format!("{indent}{key}:")];
                lines.extend(self.object_lines(object, depth + 1));
                lines
            }
            Value::Array(items) if items.is_empty() => vec![format!("{indent}{key}: []")],
            Value::Array(items) => self.array_lines(&key, items, depth, false),
            primitive => vec![format!(
                "{indent}{key}: {}",
                self.encode_primitive(primitive)
            )],
        }
    }

    /// Lines for a non-empty array whose header is `key[N]`, or keyless when the key is empty.
    fn array_lines(
        &self,
        key: &str,
        items: &[Value],
        depth: usize,
        in_list_item: bool,
    ) -> Vec<String> {
        let head = format!(
            "{}{}{key}[{}{}",
            self.indent(depth),
            if in_list_item { "- " } else { "" },
            items.len(),
            self.delimiter_symbol(),
        );

        if items.iter().all(is_primitive) {
            return vec![format!("{head}]: {}", self.join_cells(items.iter()))];
        }

        if !in_list_item && items.len() >= self.config.min_rows_for_table {
            let rows: Vec<&Value> = items.iter().collect();

            if let Some(shape) = tabular_shape(&rows) {
                let row_indent = self.indent(depth + 1);
                let mut lines = vec![format!("{head}]{{{}}}:", self.encode_fields(&shape))];

                for item in items {
                    lines.push(format!(
                        "{row_indent}{}",
                        self.join_cells(leaf_values(item, &shape).into_iter())
                    ));
                }

                return lines;
            }
        }

        let mut lines = vec![format!("{head}]:")];

        for item in items {
            lines.extend(self.list_item_lines(item, depth + 1));
        }

        lines
    }

    fn list_item_lines(&self, item: &Value, depth: usize) -> Vec<String> {
        let indent = self.indent(depth);

        match item {
            Value::Array(items) if items.is_empty() => {
                vec![format!("{indent}- [0{}]:", self.delimiter_symbol())]
            }
            Value::Array(items) => self.array_lines("", items, depth, true),
            Value::Object(object) => {
                // Fields render one level deeper; the first field then moves onto the hyphen line.
                let mut lines = self.object_lines(object, depth + 1);

                match lines.first_mut() {
                    Some(first) => *first = format!("{indent}- {}", first.trim_start_matches(' ')),
                    None => lines.push(format!("{indent}-")),
                }

                lines
            }
            primitive => vec![format!("{indent}- {}", self.encode_primitive(primitive))],
        }
    }

    fn keyed_lines(
        &self,
        key: &str,
        object: &Map<String, Value>,
        shape: &Shape,
        depth: usize,
    ) -> Vec<String> {
        let row_indent = self.indent(depth + 1);
        let mut lines = vec![format!(
            "{}{key}[{}:{}]{{{}}}:",
            self.indent(depth),
            object.len(),
            self.delimiter_symbol(),
            self.encode_fields(shape),
        )];

        for (name, value) in object {
            lines.push(format!(
                "{row_indent}{}: {}",
                encode_key(name),
                self.join_cells(leaf_values(value, shape).into_iter()),
            ));
        }

        lines
    }

    fn keyed_shape(&self, object: &Map<String, Value>) -> Option<Shape> {
        if object.len() < self.config.min_rows_for_table.max(2) {
            return None;
        }

        tabular_shape(&object.values().collect::<Vec<_>>())
    }

    fn encode_fields(&self, shape: &Shape) -> String {
        shape
            .0
            .iter()
            .map(|(name, group)| match group {
                Some(group) => {
                    format!("{}{{{}}}", encode_key(name), self.encode_fields(group))
                }
                None => encode_key(name),
            })
            .collect::<Vec<_>>()
            .join(&self.delimiter.to_string())
    }

    fn join_cells<'v>(&self, values: impl Iterator<Item = &'v Value>) -> String {
        values
            .map(|value| self.encode_primitive(value))
            .collect::<Vec<_>>()
            .join(&self.delimiter.to_string())
    }

    fn encode_primitive(&self, value: &Value) -> String {
        match value {
            Value::Null => "null".into(),
            Value::Bool(bool) => bool.to_string(),
            Value::Number(number) => {
                if let Some(int) = number.as_i64() {
                    int.to_string()
                } else if let Some(int) = number.as_u64() {
                    int.to_string()
                } else {
                    self.encode_float(number.as_f64().unwrap_or(f64::NAN))
                }
            }
            Value::String(string) => self.encode_string(string),
            Value::Array(_) | Value::Object(_) => {
                unreachable!("only primitives are encoded as cells")
            }
        }
    }

    fn encode_float(&self, mut value: f64) -> String {
        if !value.is_finite() {
            return "null".into();
        }

        if let Some(precision) = self.config.number_precision {
            value = round(value, precision);

            // Rounding up past f64::MAX gives infinity.
            if !value.is_finite() {
                return "null".into();
            }
        }

        if value == 0.0 {
            return "0".into();
        }

        let abs = value.abs();

        if value.fract() == 0.0 && abs < 1e21 {
            return format!("{value:.0}");
        }

        // The shortest round-trip digits, laid out without an exponent in the canonical range.
        let (digits, point) = shortest_digits(abs);
        let digits = digits.as_str();
        let sign = if value < 0.0 { "-" } else { "" };

        if (1e-6..1e21).contains(&abs) {
            if point <= 0 {
                return format!(
                    "{sign}0.{}{digits}",
                    "0".repeat(usize::try_from(point.unsigned_abs()).expect("an exponent fits"))
                );
            }

            let point = usize::try_from(point).expect("the point is positive here");

            if point >= digits.len() {
                return format!("{sign}{digits}{}", "0".repeat(point - digits.len()));
            }

            return format!("{sign}{}.{}", &digits[..point], &digits[point..]);
        }

        let mantissa = if digits.len() > 1 {
            format!("{}.{}", &digits[..1], &digits[1..])
        } else {
            digits.to_string()
        };
        let exponent = point - 1;

        format!(
            "{sign}{mantissa}e{}{}",
            if exponent < 0 { '-' } else { '+' },
            exponent.abs()
        )
    }

    fn encode_string(&self, string: &str) -> String {
        let mut string = self
            .format_date(string)
            .unwrap_or_else(|| string.to_string());

        if let Some(limit) = self.config.truncate_strings
            && string.chars().count() > limit
        {
            string = string.chars().take(limit).chain("...".chars()).collect();
        }

        if self.needs_quoting(&string) {
            quote(&string)
        } else {
            string
        }
    }

    /// Reformats a string that starts with an ISO 8601 date, when a date format is set.
    fn format_date(&self, string: &str) -> Option<String> {
        let format = self.config.date_format.as_deref()?;

        if !looks_like_iso_date(string) {
            return None;
        }

        let pieces = Pieces::parse(string).ok()?;
        let datetime = pieces.date().to_datetime(pieces.time().unwrap_or_default());
        let mut time = BrokenDownTime::from(datetime);

        match pieces.offset() {
            Some(PiecesOffset::Zulu) => time.set_offset(Some(jiff::tz::Offset::UTC)),
            Some(PiecesOffset::Numeric(offset)) => time.set_offset(Some(offset.offset())),
            _ => {}
        }

        time.to_string(format).ok()
    }

    fn needs_quoting(&self, string: &str) -> bool {
        if string.is_empty() || matches!(string, "true" | "false" | "null") {
            return true;
        }

        if string != string.trim_matches([' ', '\t'])
            // A decoder strips a leading U+FEFF from a document as a byte-order mark.
            || string.starts_with(['-', '#', '\u{FEFF}'])
            || looks_numeric(string)
        {
            return true;
        }

        string.chars().any(|char| {
            matches!(char, ':' | '"' | '\\' | '[' | ']' | '{' | '}')
                || char < ' '
                || char == self.delimiter
        })
    }

    fn should_omit(&self, value: &Value) -> bool {
        match value {
            Value::Null => self.omit_null,
            Value::String(string) if string.is_empty() => self.omit_empty,
            Value::Bool(false) => self.omit_false,
            _ => false,
        }
    }

    fn delimiter_symbol(&self) -> &'static str {
        match self.config.delimiter {
            Delimiter::Comma => "",
            Delimiter::Tab => "\t",
            Delimiter::Pipe => "|",
        }
    }

    fn indent(&self, depth: usize) -> String {
        " ".repeat(self.config.indent * depth)
    }
}

/// The shared field tree of non-empty objects with the same keys, whose nested values are
/// primitives or uniform objects themselves, or `None` when the objects aren't uniform.
fn tabular_shape(objects: &[&Value]) -> Option<Shape> {
    fn sorted_keys(object: &Map<String, Value>) -> Vec<&String> {
        let mut keys: Vec<&String> = object.keys().collect();
        keys.sort();
        keys
    }

    let first = objects
        .first()?
        .as_object()
        .filter(|object| !object.is_empty())?;

    let keys = sorted_keys(first);

    for object in objects {
        let object = object.as_object()?;

        if sorted_keys(object) != keys {
            return None;
        }
    }

    let fields = first
        .keys()
        .map(|key| {
            let column: Vec<&Value> = objects.iter().map(|object| &object[key]).collect();

            if column.iter().all(|value| is_primitive(value)) {
                Some((key.clone(), None))
            } else {
                Some((key.clone(), Some(tabular_shape(&column)?)))
            }
        })
        .collect::<Option<_>>()?;

    Some(Shape(fields))
}

fn leaf_values<'v>(object: &'v Value, shape: &Shape) -> Vec<&'v Value> {
    shape
        .0
        .iter()
        .flat_map(|(name, group)| match group {
            Some(group) => leaf_values(&object[name], group),
            None => vec![&object[name]],
        })
        .collect()
}

/// The shortest digits that round-trip a positive finite `value`, without leading or trailing
/// zeros, and where the decimal point goes: `0.0125` is `("125", -1)` and `1500.0` is `("15", 4)`.
///
/// The digits come from Ryū, which picks the closest of two equally short forms, as PHP does.
fn shortest_digits(value: f64) -> (String, i64) {
    let mut buffer = ryu::Buffer::new();
    let repr = buffer.format_finite(value);
    let (mantissa, exponent) = repr.split_once('e').unwrap_or((repr, "0"));
    let (int, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let all = format!("{int}{fraction}");
    let digits = all.trim_start_matches('0');
    // Ryū writes at most 17 digits and an exponent within ±324, so every length fits an i64.
    let leading = i64::try_from(all.len() - digits.len()).expect("a short length");
    let exponent: i64 = exponent.parse().expect("Ryū writes an integer exponent");

    (
        digits.trim_end_matches('0').to_string(),
        i64::try_from(int.len()).expect("a short length") + exponent - leading,
    )
}

/// Rounds the shortest decimal form of `value` half away from zero, so `1.005` rounds to `1.01`
/// and `1e20` stays exact. This matches PHP's `round()` up to 15 significant digits; past them,
/// PHP's rounding adds error and this returns the value unchanged.
fn round(value: f64, precision: i32) -> f64 {
    let (digits, point) = shortest_digits(value.abs());
    let keep = point + i64::from(precision);

    if keep >= i64::try_from(digits.len()).expect("a short length") {
        return value;
    }

    if keep < 0 {
        return 0.0;
    }

    let keep = usize::try_from(keep).expect("keep is positive here");
    let mut kept: u128 = if keep == 0 {
        0
    } else {
        digits[..keep].parse().expect("digits")
    };

    if digits.as_bytes()[keep] >= b'5' {
        kept += 1;
    }

    let shift = point - i64::try_from(keep).expect("a short length");
    let rounded: f64 = format!("{kept}e{shift}").parse().expect("a decimal number");

    rounded.copysign(value)
}

fn is_primitive(value: &Value) -> bool {
    !matches!(value, Value::Array(_) | Value::Object(_))
}

/// Whether the string matches `^[+-]?\d+(\.\d+)?(e[+-]?\d+)?$`, case-insensitively.
fn looks_numeric(string: &str) -> bool {
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|byte| byte.is_ascii_digit());
    let string = string.strip_prefix(['+', '-']).unwrap_or(string);
    let (number, exponent) = match string.split_once(['e', 'E']) {
        Some((number, exponent)) => (
            number,
            Some(exponent.strip_prefix(['+', '-']).unwrap_or(exponent)),
        ),
        None => (string, None),
    };
    let (int, fraction) = match number.split_once('.') {
        Some((int, fraction)) => (int, Some(fraction)),
        None => (number, None),
    };

    digits(int) && fraction.is_none_or(digits) && exponent.is_none_or(digits)
}

/// Whether the string starts with `YYYY-MM-DD`.
fn looks_like_iso_date(string: &str) -> bool {
    let bytes = string.as_bytes();

    bytes.len() >= 10
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && [0, 1, 2, 3, 5, 6, 8, 9]
            .iter()
            .all(|&i| bytes[i].is_ascii_digit())
}

fn encode_key(key: &str) -> String {
    let mut chars = key.chars();
    let bare = chars
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
        && chars.all(|char| char.is_ascii_alphanumeric() || char == '_' || char == '.');

    if bare { key.to_string() } else { quote(key) }
}

pub(crate) fn quote(string: &str) -> String {
    let mut quoted = String::with_capacity(string.len() + 2);
    quoted.push('"');

    for char in string.chars() {
        match char {
            '\\' => quoted.push_str("\\\\"),
            '"' => quoted.push_str("\\\""),
            '\n' => quoted.push_str("\\n"),
            '\r' => quoted.push_str("\\r"),
            '\t' => quoted.push_str("\\t"),
            char if char < ' ' => {
                let _ = write!(quoted, "\\u{:04x}", u32::from(char));
            }
            char => quoted.push(char),
        }
    }

    quoted.push('"');
    quoted
}
