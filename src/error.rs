/// Why a value couldn't be encoded or a document couldn't be decoded.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// An array header declares a different number of items than follow it.
    #[error("Array length mismatch: declared {declared} items, got {actual}")]
    ArrayLengthMismatch {
        /// The number of items the header declares.
        declared: usize,
        /// The number of items that follow it.
        actual: usize,
    },

    /// A row of a tabular array has a different number of values than its header has fields.
    #[error("Row width mismatch: expected {expected} columns, got {actual}")]
    RowWidthMismatch {
        /// The number of fields in the header.
        expected: usize,
        /// The number of values in the row.
        actual: usize,
    },

    /// A blank line inside an array, which strict decoding rejects.
    #[error("Blank line inside array block")]
    BlankLineInArrayBlock,

    /// A backslash in a quoted string followed by a character TOON doesn't escape.
    #[error("Invalid escape sequence: \\{0}")]
    InvalidEscapeSequence(String),

    /// A tab in a line's indentation, which strict decoding rejects.
    #[error("Tab character in indentation")]
    TabInIndentation,

    /// Indentation that isn't a multiple of the configured indent.
    #[error("Indentation {indent} is not a multiple of {expected}")]
    InvalidIndentation {
        /// The line's indentation, in spaces.
        indent: usize,
        /// The configured indent it should be a multiple of.
        expected: usize,
    },

    /// A quoted string without its closing quote.
    #[error("Unterminated string")]
    UnterminatedString,

    /// A required piece of syntax, such as a colon, that isn't there.
    #[error("Missing {0}")]
    MissingSyntax(&'static str),

    /// An array header that doesn't parse.
    #[error("Malformed array header")]
    MalformedHeader,

    /// An array header without a key, outside the root or a list item.
    #[error("Keyless header outside its valid position")]
    MisplacedHeader,

    /// The same key twice in one object.
    #[error("Duplicate key '{0}'")]
    DuplicateKey(String),

    /// A line indented more than one level deeper than the line before it.
    #[error("Line {0} is indented deeper than its enclosing scope")]
    IndentationJump(usize),

    /// More content after the root value.
    #[error("Unexpected content on line {0} after the root value")]
    TrailingContent(usize),

    /// Nesting deeper than the limit, which guards the stack against hostile input.
    #[error("Nesting deeper than {0} levels")]
    TooDeep(usize),

    /// Characters after a quoted string's closing quote.
    #[error("Unexpected characters after closing quote")]
    ContentAfterQuote,

    /// A [`ToonConfig`](crate::ToonConfig) option with a value it can't take, such as an indent
    /// of 0.
    #[error("Invalid config: {0}")]
    InvalidConfig(&'static str),

    /// The value couldn't be serialized, or the decoded value doesn't fit the requested type.
    #[error(transparent)]
    Serde(#[from] serde_json::Error),
}
