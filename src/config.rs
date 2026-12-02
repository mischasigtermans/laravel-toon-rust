use std::collections::HashMap;

/// How the encoder writes TOON and how strictly the decoder reads it.
///
/// The service provider sets the defaults. Replace them in `with_config`:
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
    /// Arrays of uniform objects with fewer items than this use list form instead of a table.
    /// The TOON spec requires tabular form for every uniform array, so values above 1 produce
    /// non-conforming output.
    pub min_rows_for_table: usize,

    /// Spaces per indentation level. The spec default is 2. Encoding and decoding error with
    /// [`Error::InvalidConfig`](crate::Error::InvalidConfig) when it's 0.
    pub indent: usize,

    /// The delimiter between values in inline arrays and table rows.
    pub delimiter: Delimiter,

    /// When decoding, error on length and width mismatches, malformed headers, duplicate keys,
    /// indentation errors, and blank lines inside array blocks.
    pub strict: bool,

    /// Values to leave out of objects. Table cells keep them, so columns stay aligned.
    pub omit: Vec<Omit>,

    /// Keys to leave out of every object, whatever their value.
    pub omit_keys: Vec<String>,

    /// Shorter names for keys, applied to object keys and table headers.
    pub key_aliases: HashMap<String, String>,

    /// A [strftime](jiff::fmt::strtime) format for strings that hold an ISO 8601 date, such as
    /// `"%Y-%m-%d"`. `None` leaves them as they are.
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
    /// Errors on options the encoder and decoder can't work with.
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
    /// A tab, which saves quoting when values hold commas.
    Tab,
    /// `|`, which saves quoting when values hold commas.
    Pipe,
}

impl Delimiter {
    pub(crate) fn as_char(self) -> char {
        match self {
            Self::Comma => ',',
            Self::Tab => '\t',
            Self::Pipe => '|',
        }
    }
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
