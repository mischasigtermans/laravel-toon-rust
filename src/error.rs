/// Why a value couldn't be encoded or a document couldn't be decoded.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    #[error("Array length mismatch: declared {declared} items, got {actual}")]
    ArrayLengthMismatch { declared: usize, actual: usize },

    #[error("Row width mismatch: expected {expected} columns, got {actual}")]
    RowWidthMismatch { expected: usize, actual: usize },

    #[error("Blank line inside array block")]
    BlankLineInArrayBlock,

    #[error("Invalid escape sequence: \\{0}")]
    InvalidEscapeSequence(String),

    #[error("Tab character in indentation")]
    TabInIndentation,

    #[error("Indentation {indent} is not a multiple of {expected}")]
    InvalidIndentation { indent: usize, expected: usize },

    #[error("Unterminated string")]
    UnterminatedString,

    #[error("Missing {0}")]
    MissingSyntax(&'static str),

    #[error("Malformed array header")]
    MalformedHeader,

    #[error("Keyless header outside its valid position")]
    MisplacedHeader,

    #[error("Duplicate key '{0}'")]
    DuplicateKey(String),

    #[error("Line {0} is indented deeper than its enclosing scope")]
    IndentationJump(usize),

    #[error("Unexpected content on line {0} after the root value")]
    TrailingContent(usize),

    #[error("Nesting deeper than {0} levels")]
    TooDeep(usize),

    #[error("Unexpected characters after closing quote")]
    ContentAfterQuote,

    /// The value couldn't be serialized, or the decoded value doesn't fit the requested type.
    #[error(transparent)]
    Serde(#[from] serde_json::Error),
}
