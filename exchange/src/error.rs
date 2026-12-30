use std::fmt;

/// Why a file cannot be written or read. The text is for people.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExchangeError {
    /// The scene contradicts itself, for example with an index that points nowhere.
    Stage(String),
    /// The file to read is damaged or has another format.
    File(String),
    /// More bytes than the format can count.
    TooLarge(&'static str),
}

impl fmt::Display for ExchangeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Stage(what) => write!(f, "the scene cannot be exported: {what}"),
            Self::File(what) => write!(f, "the file cannot be read: {what}"),
            Self::TooLarge(format) => write!(f, "the scene is too large for {format}"),
        }
    }
}

impl std::error::Error for ExchangeError {}

/// The error for a file that makes no sense.
pub(crate) fn file<T>(what: impl Into<String>) -> Result<T, ExchangeError> {
    Err(ExchangeError::File(what.into()))
}
