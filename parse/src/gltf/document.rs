//! A glTF file: a JSON text and the buffers with the numbers.

use super::base64;
use crate::bytes::{damaged, take};
use crate::error::ParseError;
use crate::json::{self, JsonValue};
use std::borrow::Cow;

/// Extensions that pack the meshes in another way. All others change only how a mesh looks.
const PACKED: [&str; 3] = [
    "KHR_draco_mesh_compression",
    "EXT_meshopt_compression",
    "KHR_meshopt_compression",
];

pub(crate) struct Document<'a> {
    pub(crate) json: JsonValue,
    pub(super) buffers: Vec<Cow<'a, [u8]>>,
    /// Bytes in the file. A file cannot have much more vertices than bytes.
    pub(super) file_size: usize,
}

impl<'a> Document<'a> {
    /// Reads a `.gltf` or a `.glb` file. All buffers must be inside of it.
    pub(crate) fn read(file: &'a [u8]) -> Result<Self, ParseError> {
        let (text, binary) = if file.starts_with(b"glTF") {
            split_binary(file)?
        } else {
            (file, None)
        };
        let json = json::parse(text)?;
        check_version(&json)?;
        let mut buffers = Vec::new();
        for buffer in list(&json, "buffers") {
            let data = match (buffer.get("uri").and_then(JsonValue::as_str), binary) {
                (Some(uri), _) => Cow::Owned(read_uri(uri)?),
                (None, Some(binary)) => Cow::Borrowed(binary),
                (None, None) => return Err(damaged("gltf: a buffer has no data")),
            };
            // Up to three bytes at the end may be missing, because they only fill up.
            let expected = number(buffer, "byteLength")?.unwrap_or(0);
            if data.len().next_multiple_of(4) < expected {
                return Err(damaged("gltf: a buffer is too short"));
            }
            buffers.push(data);
        }
        Ok(Self {
            json,
            buffers,
            file_size: file.len(),
        })
    }
}

/// Splits a `.glb` file into the JSON text and the first buffer.
fn split_binary(file: &[u8]) -> Result<(&[u8], Option<&[u8]>), ParseError> {
    let version = u32::from_le_bytes(take(file, 4)?);
    if version != 2 {
        let what = format!("gltf: version {version}");
        return Err(ParseError::Unsupported(what));
    }
    let length = u32::from_le_bytes(take(file, 8)?) as usize;
    let mut rest = file.get(12..length).ok_or(ParseError::Eof)?;
    let (mut text, mut binary) = (None, None);
    while !rest.is_empty() {
        let length = u32::from_le_bytes(take(rest, 0)?) as usize;
        let kind: [u8; 4] = take(rest, 4)?;
        let chunk = rest[8..].get(..length).ok_or(ParseError::Eof)?;
        match &kind {
            b"JSON" if text.is_none() => text = Some(chunk),
            b"BIN\0" if binary.is_none() => binary = Some(chunk),
            // The standard asks to skip what is unknown.
            _ => {}
        }
        rest = &rest[8 + length..];
    }
    Ok((
        text.ok_or_else(|| damaged("gltf: the JSON part is missing"))?,
        binary,
    ))
}

fn check_version(json: &JsonValue) -> Result<(), ParseError> {
    let version = json.get("asset").and_then(|asset| asset.get("version"));
    let version = version.and_then(JsonValue::as_str);
    let version = version.ok_or_else(|| damaged("gltf: the version is missing"))?;
    if version.split('.').next() != Some("2") {
        let start: String = version.chars().take(20).collect();
        return Err(ParseError::Unsupported(format!("gltf: version {start}")));
    }
    let mut required = list(json, "extensionsRequired").iter();
    match required.find_map(|name| PACKED.iter().find(|&&packed| name.as_str() == Some(packed))) {
        Some(name) => Err(ParseError::Unsupported(format!("gltf: {name}"))),
        None => Ok(()),
    }
}

/// Decodes an address like `data:application/octet-stream;base64,AAAA`.
fn read_uri(uri: &str) -> Result<Vec<u8>, ParseError> {
    let data = uri.strip_prefix("data:");
    match data.and_then(|data| data.split_once(";base64,")) {
        Some((_, digits)) => base64::decode(digits),
        None => {
            let start: String = uri.chars().take(60).collect();
            let what = format!("gltf: the buffer is outside of the file, in '{start}'");
            Err(ParseError::Unsupported(what))
        }
    }
}

/// The values of an array, or nothing if there is none.
pub(super) fn list<'j>(object: &'j JsonValue, key: &str) -> &'j [JsonValue] {
    let values = object.get(key).and_then(JsonValue::as_array);
    values.unwrap_or_default()
}

/// A whole number that may be missing, but not wrong.
pub(super) fn number(object: &JsonValue, key: &str) -> Result<Option<usize>, ParseError> {
    match object.get(key) {
        None => Ok(None),
        Some(value) => match value.as_index() {
            Some(number) => Ok(Some(number)),
            None => Err(damaged(format!("gltf: wrong value for {key}"))),
        },
    }
}

/// A whole number that must be there.
pub(super) fn needed(object: &JsonValue, key: &str) -> Result<usize, ParseError> {
    number(object, key)?.ok_or_else(|| damaged(format!("gltf: {key} is missing")))
}
