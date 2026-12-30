//! Small helpers for binary files.

use crate::error::ParseError;

/// The `N` bytes at a place in the data, or an error if it ends before.
pub(crate) fn take<const N: usize>(data: &[u8], at: usize) -> Result<[u8; N], ParseError> {
    let bytes = at.checked_add(N).and_then(|end| data.get(at..end));
    bytes
        .and_then(|bytes| bytes.try_into().ok())
        .ok_or(ParseError::Eof)
}

/// The error for a file that breaks the rules of its format.
pub(crate) fn damaged(what: impl Into<String>) -> ParseError {
    ParseError::Io(what.into())
}
