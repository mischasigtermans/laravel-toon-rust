use std::collections::HashMap;

/// How the encoder writes TOON and how strictly the decoder reads it.
///
/// ```
/// use laravel_toon::{Omit, ToonConfig};
///
/// let config = ToonConfig {
///     omit: vec![Omit::Null, Omit::Empty],
///     omit_keys: vec!["created_at".into(), "updated_at".into()],
///     ..ToonConfig::default()
/// };
/// ```
#[derive(Clone, Debug)]
pub struct ToonConfig {
    /// Arrays of uniform objects with fewer items use list form. Above 1 the output no longer
    /// conforms to the spec.
    pub min_rows_for_table: usize,

    /// Spaces per indentation level. Must be at least 1.
    pub indent: usize,

    /// The delimiter between values in inline arrays and table rows.
    pub delimiter: Delimiter,

    /// Decoding errors on length and width mismatches, malformed headers, duplicate keys,
    /// indentation errors and blank lines inside arrays. Set to `false`, it accepts wrong lengths,
    /// duplicate keys, uneven indentation and blank lines; malformed headers and row widths still
    /// error.
    pub strict: bool,

    /// Values to leave out of objects. Table cells keep them.
    pub omit: Vec<Omit>,

    /// Keys to leave out of every object, whatever their value.
    pub omit_keys: Vec<String>,

    /// Shorter names for keys. An alias the object already has as a key is skipped.
    pub key_aliases: HashMap<String, String>,

    /// A [strftime](jiff::fmt::strtime) format, such as `"%Y-%m-%d"`, for strings that start
    /// with an ISO 8601 date.
    pub date_format: Option<String>,

    /// The most characters a string keeps; a longer one is cut and ends in `...`.
    pub truncate_strings: Option<usize>,

    /// The most decimal places a float keeps.
    pub number_precision: Option<i32>,
}

impl Default for ToonConfig {
    fn default() -> Self {
        Self {
            min_rows_for_table: 1,
            indent: 2,
            delimiter: Delimiter::Comma,
            strict: true,
            omit: Vec::new(),
            omit_keys: Vec::new(),
            key_aliases: HashMap::new(),
            date_format: None,
            truncate_strings: None,
            number_precision: None,
        }
    }
}

impl ToonConfig {
    pub(crate) fn validate(&self) -> Result<(), crate::Error> {
        if self.indent == 0 {
            return Err(crate::Error::InvalidConfig("indent must be at least 1"));
        }

        Ok(())
    }
}

/// The delimiter between values in inline arrays and table rows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Delimiter {
    /// `,`, the default.
    #[default]
    Comma,
    /// A tab.
    Tab,
    /// `|`.
    Pipe,
}

/// A kind of value to leave out of objects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Omit {
    /// `null` values.
    Null,
    /// Empty strings.
    Empty,
    /// `false` values.
    False,
    /// All three.
    All,
}
