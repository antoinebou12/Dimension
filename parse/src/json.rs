//! JSON: reading, writing, and turning Rust types into it and back.
//!
//! [`parse`] and [`parse_str`] return a [`JsonValue`], and [`from_str`] a type that is [`FromJson`].
//! [`json!`] makes a value that looks like JSON in the code. The feature `derive` adds
//! `#[derive(ToJson, FromJson)]`, whose attributes are explained in the crate `parse-derive`.

mod convert;
mod literal;
mod value;
mod write;

pub use crate::json_value as json;
pub use convert::{
    entries, from_slice, from_str, need, take, unknown, FromJson, JsonError, ToJson,
};
#[cfg(feature = "derive")]
pub use parse_derive::{FromJson, ToJson};
pub use value::{Map, Value};

use crate::error::ParseError;
use crate::parser::Parser;
use std::collections::BTreeMap;

/// Arrays and objects inside of each other. Each level needs some of the stack.
const MOST_LEVELS: usize = 128;

/// JSON value.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum JsonValue {
    /// Null.
    #[default]
    Null,
    /// Boolean.
    Bool(bool),
    /// Number (f64).
    Number(f64),
    /// String.
    String(String),
    /// Array.
    Array(Vec<JsonValue>),
    /// Object.
    Object(BTreeMap<String, JsonValue>),
}

impl JsonValue {
    /// The value of a key, if this is an object that has it.
    pub fn get(&self, key: &str) -> Option<&JsonValue> {
        match self {
            JsonValue::Object(map) => map.get(key),
            _ => None,
        }
    }

    /// The text, if this is a string.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            JsonValue::String(s) => Some(s),
            _ => None,
        }
    }

    /// The values, if this is an array.
    pub fn as_array(&self) -> Option<&[JsonValue]> {
        match self {
            JsonValue::Array(values) => Some(values),
            _ => None,
        }
    }

    /// The number, if this is a whole number from 0 up to 2^53, where an `f64` is still exact.
    pub fn as_index(&self) -> Option<usize> {
        match *self {
            JsonValue::Number(n)
                if n.fract() == 0.0 && (0.0..=9_007_199_254_740_992.0).contains(&n) =>
            {
                usize::try_from(n as u64).ok()
            }
            _ => None,
        }
    }
}

/// Parses JSON from bytes.
///
/// # Errors
///
/// Returns `ParseError` on invalid JSON, and if arrays and objects are more than 128 levels deep.
pub fn parse(data: &[u8]) -> Result<JsonValue, ParseError> {
    let s = std::str::from_utf8(data).map_err(|e| ParseError::Io(e.to_string()))?;
    parse_str(s)
}

/// Parses JSON from string.
pub fn parse_str(s: &str) -> Result<JsonValue, ParseError> {
    let mut p = Parser::new(s.as_bytes(), None);
    skip_whitespace(&mut p);
    let v = parse_value(&mut p, 0)?;
    skip_whitespace(&mut p);
    if !p.is_eof() {
        return Err(p.syntax_err("trailing data after JSON value"));
    }
    Ok(v)
}

fn skip_whitespace(p: &mut Parser<'_>) {
    while p.one_of(b" \t\n\r") {
        p.advance();
    }
}

fn parse_value(p: &mut Parser<'_>, level: usize) -> Result<JsonValue, ParseError> {
    skip_whitespace(p);
    if p.is_eof() {
        return Err(ParseError::Eof);
    }
    let c = p.peek();
    if level > MOST_LEVELS {
        return Err(p.syntax_err("too many levels"));
    }
    match c {
        b'n' => parse_null(p),
        b't' | b'f' => parse_bool(p),
        b'"' => parse_string(p),
        b'[' => parse_array(p, level + 1),
        b'{' => parse_object(p, level + 1),
        b'-' | b'0'..=b'9' => parse_number(p),
        _ => Err(p.syntax_err(format!("unexpected '{}'", c as char))),
    }
}

fn parse_null(p: &mut Parser<'_>) -> Result<JsonValue, ParseError> {
    p.require_string_caseless("null")?;
    Ok(JsonValue::Null)
}

fn parse_bool(p: &mut Parser<'_>) -> Result<JsonValue, ParseError> {
    if p.expect_string_caseless("true")? {
        return Ok(JsonValue::Bool(true));
    }
    if p.expect_string_caseless("false")? {
        return Ok(JsonValue::Bool(false));
    }
    Err(p.syntax_err("expected true or false"))
}

fn parse_string(p: &mut Parser<'_>) -> Result<JsonValue, ParseError> {
    if p.peek() != b'"' {
        return Err(p.syntax_err("expected '\"'"));
    }
    p.advance();
    let mut s = String::new();
    loop {
        if p.is_eof() {
            return Err(ParseError::Eof);
        }
        let c = p.peek();
        if c == b'"' {
            p.advance();
            return Ok(JsonValue::String(s));
        }
        if c == b'\\' {
            p.advance();
            if p.is_eof() {
                return Err(ParseError::Eof);
            }
            let esc = p.peek();
            p.advance();
            match esc {
                b'"' => s.push('"'),
                b'\\' => s.push('\\'),
                b'/' => s.push('/'),
                b'b' => s.push('\x08'),
                b'f' => s.push('\x0c'),
                b'n' => s.push('\n'),
                b'r' => s.push('\r'),
                b't' => s.push('\t'),
                b'u' => s.push(parse_unicode(p)?),
                _ => return Err(p.syntax_err("invalid escape")),
            }
        } else if c < 0x20 {
            return Err(p.syntax_err("control character in string"));
        } else {
            // Everything up to the next special byte. This cannot cut a character in two.
            let rest = p.remaining();
            let is_special = |&b: &u8| b == b'"' || b == b'\\' || b < 0x20;
            let length = rest.iter().position(is_special).unwrap_or(rest.len());
            let part = std::str::from_utf8(&rest[..length]);
            s.push_str(part.map_err(|_| p.syntax_err("invalid UTF-8"))?);
            p.advance_n(length);
        }
    }
}

/// Parses the four digits after `\u`. Characters above 65535 come as a pair of them.
fn parse_unicode(p: &mut Parser<'_>) -> Result<char, ParseError> {
    let first = parse_hex(p)?;
    let is_pair = (0xd800..0xdc00).contains(&first) && p.remaining().starts_with(b"\\u");
    if !is_pair {
        return Ok(char::from_u32(first).unwrap_or(char::REPLACEMENT_CHARACTER));
    }
    p.advance_n(2);
    let code = match parse_hex(p)? {
        second @ 0xdc00..=0xdfff => 0x10000 + ((first - 0xd800) << 10) + (second - 0xdc00),
        _ => return Ok(char::REPLACEMENT_CHARACTER),
    };
    Ok(char::from_u32(code).unwrap_or(char::REPLACEMENT_CHARACTER))
}

fn parse_hex(p: &mut Parser<'_>) -> Result<u32, ParseError> {
    let mut value = 0;
    for _ in 0..4 {
        if p.is_eof() {
            return Err(ParseError::Eof);
        }
        value = value * 16 + u32::from(hex_digit(p.peek())?);
        p.advance();
    }
    Ok(value)
}

fn hex_digit(b: u8) -> Result<u8, ParseError> {
    match b {
        b'0'..=b'9' => Ok(b - b'0'),
        b'a'..=b'f' => Ok(b - b'a' + 10),
        b'A'..=b'F' => Ok(b - b'A' + 10),
        _ => Err(ParseError::Syntax {
            filename: None,
            row: 0,
            col: 0,
            msg: "invalid hex digit".to_string(),
        }),
    }
}

fn parse_number(p: &mut Parser<'_>) -> Result<JsonValue, ParseError> {
    let start = p.offset;
    if p.peek() == b'-' {
        p.advance();
    }
    if p.peek() == b'0' && p.peek_forward(1) != b'.' && !matches!(p.peek_forward(1), b'e' | b'E') {
        p.advance();
    } else {
        parse_digits(p)?;
    }
    if p.peek() == b'.' {
        p.advance();
        parse_digits(p)?;
    }
    if p.peek() == b'e' || p.peek() == b'E' {
        p.advance();
        if p.peek() == b'+' || p.peek() == b'-' {
            p.advance();
        }
        parse_digits(p)?;
    }
    let num_str =
        std::str::from_utf8(&p.data[start..p.offset]).map_err(|_| p.syntax_err("invalid UTF-8"))?;
    let n: f64 = num_str
        .parse()
        .map_err(|_| p.syntax_err("invalid number"))?;
    Ok(JsonValue::Number(n))
}

fn parse_digits(p: &mut Parser<'_>) -> Result<(), ParseError> {
    if !p.peek().is_ascii_digit() {
        return Err(p.syntax_err("expected digits"));
    }
    while p.peek().is_ascii_digit() {
        p.advance();
    }
    Ok(())
}

fn parse_array(p: &mut Parser<'_>, level: usize) -> Result<JsonValue, ParseError> {
    if p.peek() != b'[' {
        return Err(p.syntax_err("expected '['"));
    }
    p.advance();
    skip_whitespace(p);
    let mut arr = Vec::new();
    if p.peek() == b']' {
        p.advance();
        return Ok(JsonValue::Array(arr));
    }
    loop {
        arr.push(parse_value(p, level)?);
        skip_whitespace(p);
        if p.peek() == b']' {
            p.advance();
            return Ok(JsonValue::Array(arr));
        }
        if p.peek() != b',' {
            return Err(p.syntax_err("expected ',' or ']'"));
        }
        p.advance();
        skip_whitespace(p);
    }
}

fn parse_object(p: &mut Parser<'_>, level: usize) -> Result<JsonValue, ParseError> {
    if p.peek() != b'{' {
        return Err(p.syntax_err("expected '{'"));
    }
    p.advance();
    skip_whitespace(p);
    let mut obj = BTreeMap::new();
    if p.peek() == b'}' {
        p.advance();
        return Ok(JsonValue::Object(obj));
    }
    loop {
        let key = match parse_value(p, level)? {
            JsonValue::String(s) => s,
            _ => return Err(p.syntax_err("object key must be string")),
        };
        skip_whitespace(p);
        if p.peek() != b':' {
            return Err(p.syntax_err("expected ':'"));
        }
        p.advance();
        skip_whitespace(p);
        let val = parse_value(p, level)?;
        obj.insert(key, val);
        skip_whitespace(p);
        if p.peek() == b'}' {
            p.advance();
            return Ok(JsonValue::Object(obj));
        }
        if p.peek() != b',' {
            return Err(p.syntax_err("expected ',' or '}'"));
        }
        p.advance();
        skip_whitespace(p);
    }
}
