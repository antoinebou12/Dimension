//! Values as text.

use super::JsonValue;
use std::fmt::{self, Display, Formatter, Write};

/// In one line. `{:#}` puts each entry on a line of its own, except for the numbers of a list.
impl Display for JsonValue {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write(self, f, f.alternate().then_some(0))
    }
}

/// `depth` is that of the line, if there are lines.
fn write(value: &JsonValue, f: &mut Formatter<'_>, depth: Option<usize>) -> fmt::Result {
    match value {
        JsonValue::Null => f.write_str("null"),
        JsonValue::Bool(b) => write!(f, "{b}"),
        JsonValue::Number(n) if !n.is_finite() => f.write_str("null"),
        JsonValue::Number(n) if n.fract() == 0.0 && n.abs() < 1e15 => write!(f, "{}", *n as i64),
        JsonValue::Number(n) => write!(f, "{n:?}"),
        JsonValue::String(text) => write_text(text, f),
        JsonValue::Array(values) => {
            let lines = depth.filter(|_| !values.iter().all(JsonValue::is_number));
            f.write_char('[')?;
            for (k, value) in values.iter().enumerate() {
                match k {
                    0 => {}
                    _ if depth.is_some() && lines.is_none() => f.write_str(", ")?,
                    _ => f.write_char(',')?,
                }
                break_line(f, lines.map(|d| d + 1))?;
                write(value, f, lines.map(|d| d + 1))?;
            }
            break_line(f, lines)?;
            f.write_char(']')
        }
        JsonValue::Object(map) => {
            let lines = depth.filter(|_| !map.is_empty());
            f.write_char('{')?;
            for (k, (key, value)) in map.iter().enumerate() {
                if k > 0 {
                    f.write_char(',')?;
                }
                break_line(f, lines.map(|d| d + 1))?;
                write_text(key, f)?;
                f.write_str(if lines.is_some() { ": " } else { ":" })?;
                write(value, f, lines.map(|d| d + 1))?;
            }
            break_line(f, lines)?;
            f.write_char('}')
        }
    }
}

fn break_line(f: &mut Formatter<'_>, depth: Option<usize>) -> fmt::Result {
    match depth {
        Some(depth) => write!(f, "\n{:1$}", "", 2 * depth),
        None => Ok(()),
    }
}

fn write_text(text: &str, f: &mut Formatter<'_>) -> fmt::Result {
    f.write_char('"')?;
    let mut rest = text;
    while let Some(at) = rest.find(|c: char| c < ' ' || c == '"' || c == '\\') {
        f.write_str(&rest[..at])?;
        match rest.as_bytes()[at] {
            b'"' => f.write_str("\\\"")?,
            b'\\' => f.write_str("\\\\")?,
            b'\n' => f.write_str("\\n")?,
            b'\r' => f.write_str("\\r")?,
            b'\t' => f.write_str("\\t")?,
            code => write!(f, "\\u{code:04x}")?,
        }
        rest = &rest[at + 1..];
    }
    f.write_str(rest)?;
    f.write_char('"')
}
