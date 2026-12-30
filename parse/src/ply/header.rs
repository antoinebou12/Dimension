//! The header of a PLY file. It is text, also when the numbers after it are not.

use crate::bytes::damaged;
use crate::error::ParseError;

/// How the numbers after the header are written.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Encoding {
    Text,
    LittleEndian,
    BigEndian,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Number {
    I8,
    U8,
    I16,
    U16,
    I32,
    U32,
    F32,
    F64,
}

/// One column of an element.
pub(super) struct Property {
    pub(super) name: String,
    pub(super) kind: Number,
    /// Set for a list: the kind of number that says how long it is.
    pub(super) length: Option<Number>,
}

/// A table in the file, for example all vertices.
pub(super) struct Element {
    pub(super) name: String,
    pub(super) count: usize,
    pub(super) properties: Vec<Property>,
}

/// Returns the encoding, the tables and the place where the numbers start.
pub(super) fn read(file: &[u8]) -> Result<(Encoding, Vec<Element>, usize), ParseError> {
    if !file.starts_with(b"ply") {
        return Err(damaged("ply: this is not a PLY file"));
    }
    let mut encoding = None;
    let mut elements: Vec<Element> = Vec::new();
    let mut at = 0;
    for (i, line) in file.split_inclusive(|&b| b == b'\n').enumerate() {
        at += line.len();
        let line = String::from_utf8_lossy(line);
        let words: Vec<&str> = line.split_whitespace().collect();
        match words[..] {
            [] | ["comment" | "obj_info", ..] => {}
            ["ply"] if i == 0 => {}
            ["format", name, ..] => {
                encoding = Some(match name {
                    "ascii" => Encoding::Text,
                    "binary_little_endian" => Encoding::LittleEndian,
                    "binary_big_endian" => Encoding::BigEndian,
                    _ => return Err(wrong(&line)),
                });
            }
            ["element", name, count, ..] => elements.push(Element {
                name: name.to_string(),
                count: count.parse().map_err(|_| wrong(&line))?,
                properties: Vec::new(),
            }),
            ["property", ref rest @ ..] => {
                let property = read_property(rest).ok_or_else(|| wrong(&line))?;
                let element = elements.last_mut().ok_or_else(|| wrong(&line))?;
                element.properties.push(property);
            }
            ["end_header", ..] => {
                let encoding = encoding.ok_or_else(|| damaged("ply: the format is missing"))?;
                return Ok((encoding, elements, at));
            }
            _ => return Err(wrong(&line)),
        }
    }
    Err(ParseError::Eof)
}

fn wrong(line: &str) -> ParseError {
    let start: String = line.trim().chars().take(60).collect();
    damaged(format!("ply: unknown header line '{start}'"))
}

fn read_property(words: &[&str]) -> Option<Property> {
    let (length, kind, name) = match *words {
        ["list", length, kind, name, ..] => (Some(read_kind(length)?), kind, name),
        [kind, name, ..] => (None, kind, name),
        _ => return None,
    };
    if matches!(length, Some(Number::F32 | Number::F64)) {
        return None;
    }
    Some(Property {
        name: name.to_string(),
        kind: read_kind(kind)?,
        length,
    })
}

fn read_kind(name: &str) -> Option<Number> {
    Some(match name {
        "char" | "int8" => Number::I8,
        "uchar" | "uint8" => Number::U8,
        "short" | "int16" => Number::I16,
        "ushort" | "uint16" => Number::U16,
        "int" | "int32" => Number::I32,
        "uint" | "uint32" => Number::U32,
        "float" | "float32" => Number::F32,
        "double" | "float64" => Number::F64,
        _ => return None,
    })
}
